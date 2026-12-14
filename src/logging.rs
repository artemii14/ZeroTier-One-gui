//! Кольцевой буфер журнала.
//!
//! Демон ZeroTier и сетевой слой пишут через крейт [`log`], а GUI показывает те же
//! записи на вкладке «Журнал» и в диагностическом отчёте. Буфер ограничен по объёму,
//! поэтому память не растёт даже при длительной работе.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// Сколько последних записей хранится в памяти.
pub const CAPACITY: usize = 600;

/// Уровень записи (совпадает с [`log::Level`], но без зависимости GUI от `log`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

impl Level {
    fn from_log(level: log::Level) -> Self {
        match level {
            log::Level::Error => Self::Error,
            log::Level::Warn => Self::Warn,
            log::Level::Info => Self::Info,
            log::Level::Debug => Self::Debug,
            log::Level::Trace => Self::Trace,
        }
    }

    /// Короткая метка для колонки уровня.
    pub fn tag(self) -> &'static str {
        match self {
            Self::Error => "ERR",
            Self::Warn => "WRN",
            Self::Info => "INF",
            Self::Debug => "DBG",
            Self::Trace => "TRC",
        }
    }
}

/// Одна запись журнала.
#[derive(Debug, Clone)]
pub struct Entry {
    pub level: Level,
    pub target: String,
    pub message: String,
    /// Время в формате `ЧЧ:ММ:СС` (UTC — без внешних зависимостей).
    pub time: String,
}

/// Разделяемый журнал: дешёвый клон, внутри `Arc<Mutex<VecDeque<_>>>`.
#[derive(Clone)]
pub struct LogBuffer {
    inner: Arc<Mutex<VecDeque<Entry>>>,
}

impl LogBuffer {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(VecDeque::with_capacity(CAPACITY))),
        }
    }

    fn guard(&self) -> std::sync::MutexGuard<'_, VecDeque<Entry>> {
        // Отравленный мьютекс не должен ронять GUI — забираем данные как есть.
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn push(&self, entry: Entry) {
        let mut guard = self.guard();
        if guard.len() >= CAPACITY {
            guard.pop_front();
        }
        guard.push_back(entry);
    }

    /// Копия всех записей (от старых к новым).
    pub fn snapshot(&self) -> Vec<Entry> {
        self.guard().iter().cloned().collect()
    }

    pub fn clear(&self) {
        self.guard().clear();
    }

    pub fn len(&self) -> usize {
        self.guard().len()
    }

    pub fn is_empty(&self) -> bool {
        self.guard().is_empty()
    }
}

impl Default for LogBuffer {
    fn default() -> Self {
        Self::new()
    }
}

struct GuiLogger {
    buffer: LogBuffer,
    echo: bool,
}

impl log::Log for GuiLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let entry = Entry {
            level: Level::from_log(record.level()),
            target: record.target().to_owned(),
            message: record.args().to_string(),
            time: clock_utc(),
        };
        if self.echo {
            eprintln!("[{}] {} — {}", entry.time, entry.level.tag(), entry.message);
        }
        self.buffer.push(entry);
    }

    fn flush(&self) {}
}

static GLOBAL: OnceLock<LogBuffer> = OnceLock::new();

/// Глобальный журнал (создаётся при первом обращении).
pub fn buffer() -> LogBuffer {
    GLOBAL.get_or_init(LogBuffer::new).clone()
}

/// Устанавливает логгер. Повторные вызовы безопасны.
pub fn init(echo_to_stderr: bool) {
    let buffer = buffer();
    if log::set_boxed_logger(Box::new(GuiLogger {
        buffer,
        echo: echo_to_stderr,
    }))
    .is_ok()
    {
        log::set_max_level(log::LevelFilter::Debug);
    }
}

fn clock_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!(
        "{:02}:{:02}:{:02}",
        (secs / 3600) % 24,
        (secs / 60) % 60,
        secs % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(n: usize) -> Entry {
        Entry {
            level: Level::Info,
            target: "test".to_owned(),
            message: format!("строка {n}"),
            time: "00:00:00".to_owned(),
        }
    }

    #[test]
    fn buffer_keeps_only_capacity() {
        let buffer = LogBuffer::new();
        for i in 0..(CAPACITY + 25) {
            buffer.push(entry(i));
        }
        assert_eq!(buffer.len(), CAPACITY);
        let snapshot = buffer.snapshot();
        assert_eq!(snapshot.len(), CAPACITY);
        assert_eq!(
            snapshot.last().map(|e| e.message.as_str()),
            Some("строка 624")
        );
    }

    #[test]
    fn clear_empties_buffer() {
        let buffer = LogBuffer::new();
        buffer.push(entry(0));
        buffer.clear();
        assert!(buffer.is_empty());
    }

    #[test]
    fn clock_has_fixed_width() {
        assert_eq!(clock_utc().len(), 8);
    }
}

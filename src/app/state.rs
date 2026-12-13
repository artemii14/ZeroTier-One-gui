//! Состояние приложения и редьюсер событий.
//!
//! Здесь нет ни одной зависимости от GUI: это чистые данные и правила их
//! изменения. Благодаря этому состояние тестируется обычными unit-тестами,
//! а слой отрисовки остаётся «глупым» и без побочных эффектов.

use std::collections::{BTreeSet, VecDeque};
use std::time::{Duration, Instant};

use crate::app::actions::{Command, Event};
use crate::logging::{Level, LogBuffer};
use crate::zt::backend::{BackendInfo, BackendKind, ConnectOptions};
use crate::zt::client::DEFAULT_BASE_URL;
use crate::zt::error::ZtError;
use crate::zt::model::{Network, NodeStatus};

/// Минимальный интервал автообновления, секунды.
pub const POLL_MIN: u32 = 1;
/// Максимальный интервал автообновления, секунды.
pub const POLL_MAX: u32 = 60;
/// Сколько живёт всплывающее уведомление.
pub const TOAST_TTL: Duration = Duration::from_secs(5);

/// Пользовательские настройки.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Базовый адрес локального API.
    pub base_url: String,
    /// Токен, введённый вручную (приоритетнее файлов).
    pub token_override: String,
    /// Период автообновления в секундах.
    pub poll_secs: u32,
    /// Включено ли автообновление.
    pub auto_refresh: bool,
    /// Тёмная тема.
    pub dark: bool,
    /// Демо-режим (имитация API).
    pub demo_mode: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_owned(),
            token_override: String::new(),
            poll_secs: 3,
            auto_refresh: true,
            dark: true,
            demo_mode: false,
        }
    }
}

impl Settings {
    /// Приводит значения к допустимым (обрезает пробелы, ограничивает период).
    pub fn sanitized(&self) -> Self {
        let mut next = self.clone();
        next.base_url = next.base_url.trim().trim_end_matches('/').to_owned();
        if next.base_url.is_empty() {
            next.base_url = DEFAULT_BASE_URL.to_owned();
        }
        next.token_override = next.token_override.trim().to_owned();
        next.poll_secs = next.poll_secs.clamp(POLL_MIN, POLL_MAX);
        next
    }

    /// Параметры для слоя [`crate::zt::backend`].
    pub fn connect_options(&self) -> ConnectOptions {
        let token = self.token_override.trim();
        ConnectOptions {
            base_url: self.base_url.clone(),
            token_override: if token.is_empty() {
                None
            } else {
                Some(token.to_owned())
            },
            demo_mode: self.demo_mode,
        }
    }

    /// Показывать ли токен как заданный (сам токен в UI не выводится).
    pub fn has_manual_token(&self) -> bool {
        !self.token_override.trim().is_empty()
    }
}

/// Проверяет и нормализует Network ID.
///
/// Допускаются пробелы, дефисы и двоеточия как разделители (их легко получить
/// при копировании из документов), регистр не важен.
pub fn normalize_network_id(raw: &str) -> Result<String, String> {
    let cleaned: String = raw
        .chars()
        .filter(|ch| !" \t\n\r-:_".contains(*ch))
        .collect();

    if cleaned.is_empty() {
        return Err("Введите Network ID — 16 шестнадцатеричных символов.".to_owned());
    }
    if cleaned.len() != 16 {
        return Err(format!(
            "Network ID должен состоять из 16 символов, а введено {}.",
            cleaned.len()
        ));
    }
    if let Some(bad) = cleaned.chars().find(|ch| !ch.is_ascii_hexdigit()) {
        return Err(format!(
            "Недопустимый символ «{bad}»: разрешены только 0-9 и a-f."
        ));
    }
    Ok(cleaned.to_ascii_lowercase())
}

/// Асинхронно загружаемый ресурс: хранит последние удачные данные и текущую ошибку.
#[derive(Debug)]
pub struct Resource<T> {
    pub data: Option<T>,
    pub error: Option<ZtError>,
    pub loading: bool,
    pub updated: Option<Instant>,
}

impl<T> Default for Resource<T> {
    fn default() -> Self {
        Self {
            data: None,
            error: None,
            loading: false,
            updated: None,
        }
    }
}

impl<T> Resource<T> {
    /// Применяет результат запроса: удачные данные не затираются ошибкой.
    pub fn set(&mut self, result: Result<T, ZtError>) {
        self.loading = false;
        match result {
            Ok(value) => {
                self.data = Some(value);
                self.error = None;
                self.updated = Some(Instant::now());
            }
            Err(err) => {
                log::warn!(target: "app", "{err}");
                self.error = Some(err);
            }
        }
    }

    pub fn has_data(&self) -> bool {
        self.data.is_some()
    }
}

/// Разделы приложения.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Networks,
    Guide,
    Log,
    Settings,
}

impl Tab {
    pub const ALL: [Self; 4] = [Self::Networks, Self::Guide, Self::Log, Self::Settings];

    pub fn title(self) -> &'static str {
        match self {
            Self::Networks => "Сети",
            Self::Guide => "Гайд",
            Self::Log => "Журнал",
            Self::Settings => "Настройки",
        }
    }
}

/// Эмоциональная окраска уведомления.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Info,
    Success,
    Warn,
    Error,
}

/// Всплывающее уведомление.
#[derive(Debug, Clone)]
pub struct Toast {
    pub text: String,
    pub tone: Tone,
    pub born: Instant,
}

/// Фильтр журнала.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFilter {
    All,
    Info,
    Problems,
}

impl LogFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Все",
            Self::Info => "Инфо и выше",
            Self::Problems => "Только проблемы",
        }
    }

    pub fn accepts(self, level: Level) -> bool {
        match self {
            Self::All => true,
            Self::Info => matches!(level, Level::Error | Level::Warn | Level::Info),
            Self::Problems => matches!(level, Level::Error | Level::Warn),
        }
    }
}

/// Прогресс интерактивного гайда (живёт в памяти процесса).
#[derive(Debug, Clone, Default)]
pub struct GuideState {
    pub done: Vec<bool>,
    pub open_modal: bool,
    /// Шаг, который нужно подсветить при открытии гайда.
    pub highlight: Option<usize>,
}

impl GuideState {
    pub fn new(steps: usize) -> Self {
        Self {
            done: vec![false; steps],
            open_modal: false,
            highlight: None,
        }
    }

    pub fn completed(&self) -> usize {
        self.done.iter().filter(|done| **done).count()
    }

    pub fn progress(&self) -> f32 {
        if self.done.is_empty() {
            return 0.0;
        }
        self.completed() as f32 / self.done.len() as f32
    }

    pub fn reset(&mut self) {
        self.done.iter_mut().for_each(|done| *done = false);
    }
}

/// Всё состояние интерфейса.
pub struct AppState {
    pub settings: Settings,
    /// Черновик настроек: применяется кнопкой «Применить».
    pub draft: Settings,
    pub tab: Tab,
    pub backend: Option<BackendInfo>,
    pub status: Resource<NodeStatus>,
    pub networks: Resource<Vec<Network>>,
    /// Сети, по которым прямо сейчас выполняется действие.
    pub pending: BTreeSet<String>,
    pub join_input: String,
    pub join_error: Option<String>,
    pub toast: Option<Toast>,
    pub guide: GuideState,
    pub log: LogBuffer,
    pub log_filter: LogFilter,
    pub log_follow: bool,
    pub last_cycle: Option<Instant>,
    pub fatal: Option<String>,
    outbox: VecDeque<Command>,
}

impl AppState {
    pub fn new(log: LogBuffer, guide_steps: usize) -> Self {
        let settings = Settings::default();
        Self {
            draft: settings.clone(),
            settings,
            tab: Tab::Networks,
            backend: None,
            status: Resource::default(),
            networks: Resource::default(),
            pending: BTreeSet::new(),
            join_input: String::new(),
            join_error: None,
            toast: None,
            guide: GuideState::new(guide_steps),
            log,
            log_filter: LogFilter::All,
            log_follow: true,
            last_cycle: None,
            fatal: None,
            outbox: VecDeque::new(),
        }
    }

    // --- команды ----------------------------------------------------------

    fn request(&mut self, command: Command) {
        self.outbox.push_back(command);
    }

    /// Забирает накопленные команды для отправки в сервис.
    pub fn take_commands(&mut self) -> Vec<Command> {
        self.outbox.drain(..).collect()
    }

    pub fn refresh(&mut self) {
        self.status.loading = true;
        self.networks.loading = true;
        self.request(Command::Refresh);
    }

    /// Валидирует поле ввода и отправляет команду подключения.
    pub fn join_current(&mut self) {
        match normalize_network_id(&self.join_input) {
            Ok(nwid) => {
                self.join_error = None;
                self.join_input = nwid.clone();
                self.pending.insert(nwid.clone());
                self.request(Command::Join(nwid));
            }
            Err(message) => {
                self.join_error = Some(message);
            }
        }
    }

    /// Переключатель на карточке сети.
    pub fn toggle_network(&mut self, nwid: &str, enabled: bool) {
        if self.pending.contains(nwid) {
            return;
        }
        self.pending.insert(nwid.to_owned());
        self.request(Command::SetEnabled {
            nwid: nwid.to_owned(),
            enabled,
        });
    }

    pub fn apply_draft(&mut self) {
        let mut next = self.draft.sanitized();
        match crate::zt::client::normalize_base_url(&next.base_url) {
            Ok(url) => {
                next.base_url = url;
                self.draft = next.clone();
                self.settings = next.clone();
                self.status.loading = true;
                self.networks.loading = true;
                self.request(Command::ApplySettings(Box::new(next)));
                self.toast("Настройки применены, переподключаюсь…", Tone::Info);
            }
            Err(err) => self.toast(format!("Некорректный адрес API: {err}"), Tone::Error),
        }
    }

    pub fn reset_draft(&mut self) {
        self.draft = self.settings.clone();
    }

    pub fn settings_dirty(&self) -> bool {
        self.draft.sanitized() != self.settings
    }

    /// Включает демо-режим и сразу применяет настройки.
    pub fn enable_demo(&mut self) {
        self.draft.demo_mode = true;
        self.apply_draft();
    }

    /// Переключает тему. Применяется мгновенно, без перезапуска сервиса.
    pub fn set_dark(&mut self, dark: bool) {
        self.settings.dark = dark;
        self.draft.dark = dark;
    }

    // --- уведомления и состояние ------------------------------------------

    pub fn toast(&mut self, text: impl Into<String>, tone: Tone) {
        self.toast = Some(Toast {
            text: text.into(),
            tone,
            born: Instant::now(),
        });
    }

    /// Вызывается раз в кадр: убирает устаревшие уведомления.
    pub fn tick(&mut self) {
        // Отдельный флаг вместо правки внутри `if let`: так заимствование
        // `&self.toast` заканчивается до присваивания и не мешает borrow checker.
        let expired = self
            .toast
            .as_ref()
            .map(|toast| toast.born.elapsed() > TOAST_TTL)
            .unwrap_or(false);
        if expired {
            self.toast = None;
        }
    }

    pub fn is_busy(&self) -> bool {
        self.status.loading || self.networks.loading || !self.pending.is_empty()
    }

    pub fn backend_kind(&self) -> Option<BackendKind> {
        self.backend.as_ref().map(|info| info.kind)
    }

    pub fn open_guide(&mut self, step: Option<usize>) {
        self.guide.open_modal = true;
        self.guide.highlight = step;
    }

    // --- редьюсер ---------------------------------------------------------

    /// Применяет событие сервиса. Возвращает `true`, если что-то изменилось.
    pub fn apply(&mut self, event: Event) -> bool {
        match event {
            Event::Backend(info) => {
                let kind = info.kind;
                log::info!(target: "app", "источник данных: {} ({})", kind.label_ru(), info.detail);
                if kind == BackendKind::Unavailable {
                    if self.status.data.is_none() {
                        self.status.error = Some(ZtError::Unavailable(info.detail.clone()));
                        self.status.loading = false;
                    }
                    if self.networks.data.is_none() {
                        self.networks.error = Some(ZtError::Unavailable(info.detail.clone()));
                        self.networks.loading = false;
                    }
                }
                self.backend = Some(info);
                true
            }
            Event::Status(result) => {
                self.status.set(result);
                true
            }
            Event::Networks(result) => {
                self.networks.set(result);
                true
            }
            Event::Joined { nwid, result } => {
                self.pending.remove(&nwid);
                match result {
                    Ok(()) => {
                        // Поле ввода очищаем, только если это был ручной ввод того же ID
                        // (иначе переключатель карточки стирал бы набранный текст).
                        let manual = normalize_network_id(&self.join_input)
                            .map(|id| id == nwid)
                            .unwrap_or(false);
                        if manual {
                            self.join_input.clear();
                        }
                        self.join_error = None;
                        self.toast(
                            format!("Запрос на подключение к {nwid} отправлен"),
                            Tone::Success,
                        );
                    }
                    Err(err) => {
                        log::warn!(target: "app", "подключение {nwid}: {err}");
                        self.join_error = Some(err.to_string());
                        self.toast(format!("Не удалось подключиться: {err}"), Tone::Error);
                    }
                }
                true
            }
            Event::Left { nwid, result } => {
                self.pending.remove(&nwid);
                match result {
                    Ok(()) => self.toast(format!("Сеть {nwid} отключена"), Tone::Info),
                    Err(err) => {
                        log::warn!(target: "app", "отключение {nwid}: {err}");
                        self.toast(format!("Не удалось отключиться: {err}"), Tone::Error);
                    }
                }
                true
            }
            Event::CycleDone => {
                self.last_cycle = Some(Instant::now());
                self.status.loading = false;
                self.networks.loading = false;
                true
            }
            Event::Fatal(message) => {
                log::error!(target: "app", "{message}");
                self.fatal = Some(message);
                false
            }
        }
    }

    /// Все записи журнала, прошедшие фильтр.
    pub fn filtered_log(&self) -> Vec<crate::logging::Entry> {
        self.log
            .snapshot()
            .into_iter()
            .filter(|entry| self.log_filter.accepts(entry.level))
            .collect()
    }

    /// Текст диагностического отчёта для буфера обмена (без секретов).
    pub fn diagnostics(&self) -> String {
        let mut out = String::new();
        out.push_str("ZeroTier GUI — диагностика\n");
        out.push_str(&format!("Версия клиента: {}\n", env!("CARGO_PKG_VERSION")));
        out.push_str(&format!(
            "Платформа: {}\n",
            crate::platform::platform_name()
        ));
        out.push_str(&format!("Адрес API: {}\n", self.settings.base_url));
        out.push_str(&format!(
            "Токен введён вручную: {}\n",
            if self.settings.has_manual_token() {
                "да"
            } else {
                "нет (ищется в файлах)"
            }
        ));
        match &self.backend {
            Some(info) => out.push_str(&format!(
                "Источник данных: {} — {}\n",
                info.kind.label_ru(),
                info.detail
            )),
            None => out.push_str("Источник данных: ещё не определён\n"),
        }
        match &self.status.data {
            Some(status) => out.push_str(&format!(
                "Узел: {} (online: {}, версия: {})\n",
                status.address,
                status.online,
                status.version_or_dash()
            )),
            None => out.push_str("Узел: нет данных\n"),
        }
        if let Some(error) = &self.status.error {
            out.push_str(&format!("Ошибка статуса: {error}\n"));
        }
        if let Some(error) = &self.networks.error {
            out.push_str(&format!("Ошибка списка сетей: {error}\n"));
        }
        if let Some(networks) = &self.networks.data {
            out.push_str(&format!("Сетей: {}\n", networks.len()));
            for network in networks {
                out.push_str(&format!(
                    "  {} «{}» — {} [{}]\n",
                    network.nwid(),
                    network.display_name(),
                    network.status_kind().label_ru(),
                    network.assigned_addresses.join(", ")
                ));
            }
        }
        out.push_str("\nПоследние записи журнала:\n");
        let entries = self.log.snapshot();
        let start = entries.len().saturating_sub(20);
        for entry in &entries[start..] {
            out.push_str(&format!(
                "{} [{}] {}: {}\n",
                entry.time,
                entry.level.tag(),
                entry.target,
                entry.message
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zt::backend::BackendInfo;

    fn state() -> AppState {
        AppState::new(LogBuffer::new(), 4)
    }

    #[test]
    fn network_id_accepts_common_formats() {
        assert_eq!(
            normalize_network_id("8056c2e21c000001").expect("id"),
            "8056c2e21c000001"
        );
        assert_eq!(
            normalize_network_id("  8056C2E2-1C00-0001 ").expect("id"),
            "8056c2e21c000001"
        );
        assert_eq!(
            normalize_network_id("8056:c2e2:1c00:0001").expect("id"),
            "8056c2e21c000001"
        );
    }

    #[test]
    fn network_id_rejects_bad_input() {
        assert!(normalize_network_id("").is_err());
        assert!(normalize_network_id("8056c2e21c00000").is_err());
        assert!(normalize_network_id("8056c2e21c0000011").is_err());
        assert!(normalize_network_id("8056c2e21c00000z").is_err());
    }

    #[test]
    fn join_current_validates_and_queues() {
        let mut st = state();
        st.join_input = "not-a-network".to_owned();
        st.join_current();
        assert!(st.join_error.is_some());
        assert!(st.take_commands().is_empty());

        st.join_input = "8056C2E21C000001".to_owned();
        st.join_current();
        assert!(st.join_error.is_none());
        assert_eq!(st.pending.len(), 1);
        let commands = st.take_commands();
        assert!(matches!(&commands[0], Command::Join(id) if id == "8056c2e21c000001"));
    }

    #[test]
    fn toggle_is_debounced_while_pending() {
        let mut st = state();
        st.toggle_network("8056c2e21c000001", false);
        st.toggle_network("8056c2e21c000001", true);
        assert_eq!(st.take_commands().len(), 1);
    }

    #[test]
    fn settings_are_sanitized() {
        let settings = Settings {
            base_url: "  http://127.0.0.1:9993/ ".to_owned(),
            token_override: "  secret-token  ".to_owned(),
            poll_secs: 0,
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(settings.base_url, "http://127.0.0.1:9993");
        assert_eq!(settings.token_override, "secret-token");
        assert_eq!(settings.poll_secs, POLL_MIN);

        let high = Settings {
            poll_secs: 999,
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(high.poll_secs, POLL_MAX);
    }

    #[test]
    fn apply_settings_validates_url() {
        let mut st = state();
        st.draft.base_url = "127.0.0.1:9993".to_owned();
        st.apply_draft();
        assert_eq!(st.settings.base_url, DEFAULT_BASE_URL);
        assert!(matches!(
            st.toast.as_ref().map(|t| t.tone),
            Some(Tone::Error)
        ));

        st.draft.base_url = "http://127.0.0.1:9993/".to_owned();
        st.apply_draft();
        assert_eq!(st.settings.base_url, DEFAULT_BASE_URL);
        let commands = st.take_commands();
        assert!(matches!(commands[0], Command::ApplySettings(_)));
    }

    #[test]
    fn backend_event_switches_source() {
        let mut st = state();
        st.apply(Event::Backend(BackendInfo {
            kind: BackendKind::Demo,
            detail: "демо".to_owned(),
            token_source: None,
        }));
        assert_eq!(st.backend_kind(), Some(BackendKind::Demo));
    }

    #[test]
    fn failed_refresh_keeps_previous_data() {
        let mut st = state();
        st.apply(Event::Networks(Ok(vec![Network {
            id: "8056c2e21c000001".to_owned(),
            name: "earth".to_owned(),
            ..Network::default()
        }])));
        assert!(st.networks.has_data());

        st.apply(Event::Networks(Err(ZtError::Unreachable {
            url: DEFAULT_BASE_URL.to_owned(),
            detail: "timeout".to_owned(),
        })));
        assert!(st.networks.has_data());
        assert!(st.networks.error.is_some());
    }

    #[test]
    fn cycle_done_clears_loading() {
        let mut st = state();
        st.refresh();
        assert!(st.is_busy());
        st.apply(Event::CycleDone);
        assert!(!st.is_busy());
        assert!(st.last_cycle.is_some());
    }

    #[test]
    fn guide_progress_is_computed() {
        let mut st = state();
        st.guide.done[0] = true;
        st.guide.done[2] = true;
        assert_eq!(st.guide.completed(), 2);
        assert!((st.guide.progress() - 0.5).abs() < f32::EPSILON);
        st.guide.reset();
        assert_eq!(st.guide.completed(), 0);
    }

    #[test]
    fn diagnostics_has_no_token() {
        let mut st = state();
        st.settings.token_override = "super-secret-token".to_owned();
        let report = st.diagnostics();
        assert!(!report.contains("super-secret-token"));
        assert!(report.contains("Токен введён вручную: да"));
    }
}

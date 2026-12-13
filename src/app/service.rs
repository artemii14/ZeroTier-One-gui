//! Фоновый сервис: отдельный поток + tokio-рантайм + каналы.
//!
//! Почему отдельный поток, а не «tokio в главном потоке»: winit/eframe владеет
//! циклом событий ОС и должен опрашиваться с высокой частотой. Вынос сети в
//! отдельный поток даёт простую гарантию, что никакой HTTP-запрос (до 8 секунд
//! таймаута) не задержит ни одного кадра.
//!
//! Обмен строго асинхронный и неблокирующий:
//! * UI → сервис: `UnboundedSender<Command>`;
//! * сервис → UI: `std::sync::mpsc::Sender<Event>` (UI читает `try_iter` раз в кадр);
//! * после каждого события вызывается `wake` — это `Context::request_repaint`,
//!   поэтому интерфейс перерисовывается сразу, а не по таймеру.

use std::sync::mpsc::{Receiver, Sender, TryIter};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use tokio::time::{sleep_until, Instant as TokioInstant};

use crate::app::actions::{Command, Event};
use crate::app::state::{normalize_network_id, Settings};
use crate::zt::backend::{connect, Backend, BackendInfo, BackendKind};
use crate::zt::error::ZtError;

/// Функция «разбудить интерфейс» (в GUI это `Context::request_repaint`).
pub type WakeFn = Arc<dyn Fn() + Send + Sync>;

/// Период опроса при выключенном автообновлении: практически «никогда».
const IDLE_INTERVAL: Duration = Duration::from_secs(3600);

/// Хэндл сервиса, которым пользуется UI.
pub struct ServiceHandle {
    tx: Option<UnboundedSender<Command>>,
    rx: Receiver<Event>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl ServiceHandle {
    /// Запускает поток сервиса. Возвращает ошибку, только если поток не создался.
    pub fn spawn(settings: Settings, wake: WakeFn) -> Result<Self, String> {
        let (tx, rx_commands) = mpsc::unbounded_channel();
        let (tx_events, rx_events) = std::sync::mpsc::channel();

        let thread = std::thread::Builder::new()
            .name("zt-service".to_owned())
            .spawn(move || run_thread(settings, rx_commands, tx_events, wake))
            .map_err(|err| format!("не удалось запустить поток сервиса: {err}"))?;

        Ok(Self {
            tx: Some(tx),
            rx: rx_events,
            thread: Some(thread),
        })
    }

    /// Отправляет команду. Не блокирует и не паникует при остановленном сервисе.
    pub fn send(&self, command: Command) {
        if let Some(tx) = &self.tx {
            if tx.send(command).is_err() {
                log::warn!(target: "service", "сервис уже остановлен, команда потеряна");
            }
        }
    }

    /// Неблокирующее чтение накопленных событий.
    pub fn drain(&self) -> TryIter<'_, Event> {
        self.rx.try_iter()
    }
}

impl Drop for ServiceHandle {
    fn drop(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(Command::Shutdown);
            drop(tx);
        }
        if let Some(thread) = self.thread.take() {
            if thread.join().is_err() {
                log::warn!(target: "service", "поток сервиса завершился с паникой");
            }
        }
    }
}

fn run_thread(
    settings: Settings,
    commands: UnboundedReceiver<Command>,
    events: Sender<Event>,
    wake: WakeFn,
) {
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        // Двух воркеров достаточно: одновременно выполняется не больше двух
        // запросов (статус + список сетей), а память рантайма минимальна.
        .worker_threads(2)
        .thread_name("zt-net")
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(err) => {
            let _ = events.send(Event::Fatal(format!(
                "не удалось создать tokio-рантайм: {err}"
            )));
            wake();
            return;
        }
    };

    runtime.block_on(supervisor(settings.sanitized(), commands, events, wake));
}

/// Главный цикл: принять команду (или дождаться таймера) → обеспечить бэкенд →
/// прочитать статус и сети → запланировать следующий тик.
async fn supervisor(
    mut settings: Settings,
    mut commands: UnboundedReceiver<Command>,
    events: Sender<Event>,
    wake: WakeFn,
) {
    let mut backend: Option<Backend> = None;
    let mut published: Option<BackendInfo> = None;
    let mut next_tick = TokioInstant::now() + Duration::from_millis(80);

    loop {
        let command = tokio::select! {
            command = commands.recv() => match command {
                Some(command) => Some(command),
                None => break, // UI закрылся
            },
            _ = sleep_until(next_tick) => None,
        };

        if let Some(command) = command {
            match command {
                Command::Shutdown => break,
                Command::Refresh => {}
                Command::ApplySettings(next) => {
                    settings = next.sanitized();
                    backend = None;
                    published = None;
                    log::info!(
                        target: "service",
                        "настройки применены: {} · опрос {} с · демо {}",
                        settings.base_url,
                        settings.poll_secs,
                        settings.demo_mode
                    );
                }
                Command::Join(raw) => {
                    match normalize_network_id(&raw) {
                        Ok(nwid) => {
                            ensure_backend(
                                &mut backend,
                                &settings,
                                &events,
                                &wake,
                                &mut published,
                            )
                            .await;
                            let result = call_join(&backend, &nwid).await;
                            if let Err(err) = &result {
                                log::warn!(target: "service", "join {nwid}: {err}");
                            }
                            emit(&events, &wake, Event::Joined { nwid, result });
                        }
                        Err(message) => emit(
                            &events,
                            &wake,
                            Event::Joined {
                                nwid: raw,
                                result: Err(ZtError::InvalidNetworkId(message)),
                            },
                        ),
                    }
                }
                Command::SetEnabled { nwid, enabled } => {
                    match normalize_network_id(&nwid) {
                        Ok(nwid) => {
                            ensure_backend(
                                &mut backend,
                                &settings,
                                &events,
                                &wake,
                                &mut published,
                            )
                            .await;
                            let result = call_set_enabled(&backend, &nwid, enabled).await;
                            if let Err(err) = &result {
                                log::warn!(target: "service", "set {nwid}={enabled}: {err}");
                            }
                            if enabled {
                                emit(&events, &wake, Event::Joined { nwid, result });
                            } else {
                                emit(&events, &wake, Event::Left { nwid, result });
                            }
                        }
                        Err(message) => emit(
                            &events,
                            &wake,
                            Event::Left {
                                nwid,
                                result: Err(ZtError::InvalidNetworkId(message)),
                            },
                        ),
                    }
                }
            }
        }

        ensure_backend(&mut backend, &settings, &events, &wake, &mut published).await;

        if let Some(current) = backend.as_ref() {
            if current.is_available() {
                let status = current.status().await;
                if let Err(err) = &status {
                    log::warn!(target: "zt", "статус: {err}");
                }
                emit(&events, &wake, Event::Status(status));

                let networks = current.networks().await;
                if let Err(err) = &networks {
                    log::warn!(target: "zt", "список сетей: {err}");
                }
                emit(&events, &wake, Event::Networks(networks));
            }
        }

        emit(&events, &wake, Event::CycleDone);

        let interval = if settings.auto_refresh {
            Duration::from_secs(settings.poll_secs.max(1) as u64)
        } else {
            IDLE_INTERVAL
        };
        next_tick = TokioInstant::now() + interval;
    }

    log::debug!(target: "service", "поток сервиса остановлен");
}

/// Создаёт бэкенд, если его нет или он недоступен. Дублирующиеся события
/// «источник данных» не отправляются — иначе журнал засорялся бы при каждом тике.
async fn ensure_backend(
    backend: &mut Option<Backend>,
    settings: &Settings,
    events: &Sender<Event>,
    wake: &WakeFn,
    published: &mut Option<BackendInfo>,
) {
    let available = backend.as_ref().map(Backend::is_available).unwrap_or(false);
    if available {
        return;
    }

    let fresh = connect(&settings.connect_options()).await;
    let info = fresh.info().clone();

    if published.as_ref() != Some(&info) {
        match info.kind {
            BackendKind::Api => log::info!(target: "service", "подключено: {}", info.detail),
            BackendKind::Demo => log::info!(target: "service", "включён демо-режим"),
            BackendKind::Unavailable => {
                log::warn!(target: "service", "сервис недоступен: {}", info.detail)
            }
        }
        emit(events, wake, Event::Backend(info.clone()));
        *published = Some(info);
    }

    *backend = Some(fresh);
}

async fn call_join(backend: &Option<Backend>, nwid: &str) -> Result<(), ZtError> {
    match backend.as_ref() {
        Some(current) if current.is_available() => current.join(nwid).await,
        Some(current) => Err(ZtError::Unavailable(current.info().detail.clone())),
        None => Err(ZtError::Backend("сервис не инициализирован".to_owned())),
    }
}

async fn call_set_enabled(
    backend: &Option<Backend>,
    nwid: &str,
    enabled: bool,
) -> Result<(), ZtError> {
    match backend.as_ref() {
        Some(current) if current.is_available() => {
            if enabled {
                current.join(nwid).await
            } else {
                current.leave(nwid).await
            }
        }
        Some(current) => Err(ZtError::Unavailable(current.info().detail.clone())),
        None => Err(ZtError::Backend("сервис не инициализирован".to_owned())),
    }
}

fn emit(events: &Sender<Event>, wake: &WakeFn, event: Event) {
    if events.send(event).is_ok() {
        wake();
    }
}

//! Выбор источника данных и единый фасад над ним.
//!
//! Вариантов ровно три, и они взаимоисключающие:
//! * [`Backend::Api`] — реальный демон ZeroTier One;
//! * [`Backend::Demo`] — встроенная имитация (демо-режим);
//! * [`Backend::Unavailable`] — демона нет, токена нет или он не принят.

use crate::platform;
use crate::zt::client::ApiClient;
use crate::zt::error::ZtError;
use crate::zt::mock::MockBackend;
use crate::zt::model::{Network, NodeStatus};

/// Тип активного источника данных.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    /// Реальный локальный демон ZeroTier One.
    Api,
    /// Имитация для демонстрации интерфейса.
    Demo,
    /// Данных нет: сервис недоступен.
    Unavailable,
}

impl BackendKind {
    pub fn label_ru(self) -> &'static str {
        match self {
            Self::Api => "Локальный демон",
            Self::Demo => "Демо-режим",
            Self::Unavailable => "Нет связи",
        }
    }

    /// Живые данные (можно менять сети).
    pub fn is_live(self) -> bool {
        matches!(self, Self::Api)
    }
}

/// Описание активного бэкенда для интерфейса и отчёта.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendInfo {
    pub kind: BackendKind,
    /// Адрес API, путь к токену или причина недоступности.
    pub detail: String,
    /// Откуда взят токен (не сам токен!).
    pub token_source: Option<String>,
}

/// Параметры подключения, которые приходят из настроек.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectOptions {
    pub base_url: String,
    pub token_override: Option<String>,
    pub demo_mode: bool,
}

/// Активный бэкенд.
pub enum Backend {
    Api {
        client: ApiClient,
        info: BackendInfo,
    },
    Demo {
        mock: MockBackend,
        info: BackendInfo,
    },
    Unavailable {
        reason: String,
        info: BackendInfo,
    },
}

impl Backend {
    pub fn info(&self) -> &BackendInfo {
        match self {
            Self::Api { info, .. } | Self::Demo { info, .. } | Self::Unavailable { info, .. } => {
                info
            }
        }
    }

    pub fn kind(&self) -> BackendKind {
        self.info().kind
    }

    /// Доступны ли реальные вызовы (демо тоже доступно — это имитация).
    pub fn is_available(&self) -> bool {
        !matches!(self, Self::Unavailable { .. })
    }

    pub async fn status(&self) -> Result<NodeStatus, ZtError> {
        match self {
            Self::Api { client, .. } => client.status().await,
            Self::Demo { mock, .. } => mock.status().await,
            Self::Unavailable { reason, .. } => Err(ZtError::Unavailable(reason.clone())),
        }
    }

    pub async fn networks(&self) -> Result<Vec<Network>, ZtError> {
        match self {
            Self::Api { client, .. } => client.networks().await,
            Self::Demo { mock, .. } => mock.networks().await,
            Self::Unavailable { reason, .. } => Err(ZtError::Unavailable(reason.clone())),
        }
    }

    pub async fn join(&self, nwid: &str) -> Result<(), ZtError> {
        match self {
            Self::Api { client, .. } => client.join(nwid).await,
            Self::Demo { mock, .. } => mock.join(nwid).await,
            Self::Unavailable { reason, .. } => Err(ZtError::Unavailable(reason.clone())),
        }
    }

    pub async fn leave(&self, nwid: &str) -> Result<(), ZtError> {
        match self {
            Self::Api { client, .. } => client.leave(nwid).await,
            Self::Demo { mock, .. } => mock.leave(nwid).await,
            Self::Unavailable { reason, .. } => Err(ZtError::Unavailable(reason.clone())),
        }
    }
}

/// Создаёт бэкенд по настройкам: демо → токен → проверка доступности.
pub async fn connect(options: &ConnectOptions) -> Backend {
    if options.demo_mode {
        log::debug!(target: "zt", "включён демо-режим");
        return Backend::Demo {
            mock: MockBackend::new(),
            info: BackendInfo {
                kind: BackendKind::Demo,
                detail: "имитация API, реальные сети не затрагиваются".to_owned(),
                token_source: None,
            },
        };
    }

    let (token, source) = match resolve_token(options) {
        Ok(pair) => pair,
        Err(reason) => return unavailable(reason),
    };

    let client = match ApiClient::new(&options.base_url, &token) {
        Ok(client) => client,
        Err(err) => return unavailable(err.to_string()),
    };

    match client.probe().await {
        Ok(()) => {
            let detail = format!("{} · токен: {source}", client.base_url());
            log::debug!(target: "zt", "демон доступен: {detail}");
            Backend::Api {
                info: BackendInfo {
                    kind: BackendKind::Api,
                    detail,
                    token_source: Some(source),
                },
                client,
            }
        }
        Err(err) => unavailable(format!("{err}")),
    }
}

fn unavailable(reason: String) -> Backend {
    Backend::Unavailable {
        info: BackendInfo {
            kind: BackendKind::Unavailable,
            detail: reason.clone(),
            token_source: None,
        },
        reason,
    }
}

/// Ручной токен имеет приоритет над файлами.
fn resolve_token(options: &ConnectOptions) -> Result<(String, String), String> {
    if let Some(raw) = options.token_override.as_deref() {
        let token = raw.trim();
        if !token.is_empty() {
            return Ok((token.to_owned(), "токен введён вручную".to_owned()));
        }
    }

    match platform::discover_token() {
        Some(info) => Ok((info.token, info.source)),
        None => Err(format!(
            "токен не найден. Проверены: {}",
            platform::token_candidate_summary()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zt::client::DEFAULT_BASE_URL;

    #[tokio::test]
    async fn demo_backend_is_available() {
        let backend = connect(&ConnectOptions {
            base_url: DEFAULT_BASE_URL.to_owned(),
            token_override: None,
            demo_mode: true,
        })
        .await;
        assert_eq!(backend.kind(), BackendKind::Demo);
        assert!(backend.is_available());
        assert!(backend.status().await.is_ok());
    }

    #[tokio::test]
    async fn unreachable_port_gives_unavailable_backend() {
        // Порт 1 на localhost почти всегда закрыт → мгновенный отказ соединения.
        let backend = connect(&ConnectOptions {
            base_url: "http://127.0.0.1:1".to_owned(),
            token_override: Some("abcdefghijklmnopqrstuvwx".to_owned()),
            demo_mode: false,
        })
        .await;
        assert_eq!(backend.kind(), BackendKind::Unavailable);
        assert!(!backend.is_available());
        assert!(backend.status().await.is_err());
    }

    #[tokio::test]
    async fn invalid_url_is_reported() {
        let backend = connect(&ConnectOptions {
            base_url: "127.0.0.1:9993".to_owned(),
            token_override: Some("abcdefghijklmnopqrstuvwx".to_owned()),
            demo_mode: false,
        })
        .await;
        assert_eq!(backend.kind(), BackendKind::Unavailable);
    }
}

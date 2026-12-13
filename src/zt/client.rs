//! Асинхронный клиент локального API ZeroTier One.
//!
//! Демон слушает `http://127.0.0.1:9993` и требует заголовок
//! `X-ZT1-Auth: <содержимое authtoken.secret>`. Клиент намеренно не знает про
//! tokio-рантайм: им владеет слой [`crate::app::service`].

use std::time::Duration;

use reqwest::Method;

use crate::zt::error::ZtError;
use crate::zt::model::{Network, NodeStatus};

/// Адрес локального API по умолчанию.
pub const DEFAULT_BASE_URL: &str = "http://127.0.0.1:9993";

/// Клиент локального API.
pub struct ApiClient {
    http: reqwest::Client,
    base_url: String,
    token: String,
}

impl ApiClient {
    /// Создаёт клиент. Сетевые соединения не открываются до первого запроса.
    pub fn new(base_url: &str, token: &str) -> Result<Self, ZtError> {
        let base_url = normalize_base_url(base_url)?;
        let token = token.trim();
        if token.is_empty() {
            return Err(ZtError::NoToken("пустая строка токена".to_owned()));
        }

        let http = reqwest::Client::builder()
            // Локальный демон отвечает мгновенно: короткие таймауты важнее ретраев,
            // иначе интерфейс будет долго показывать «нет связи».
            .timeout(Duration::from_secs(8))
            .connect_timeout(Duration::from_secs(3))
            .user_agent(concat!("ZeroTier-GUI/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|err| ZtError::Transport(err.to_string()))?;

        Ok(Self {
            http,
            base_url,
            token: token.to_owned(),
        })
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    fn request(&self, method: Method, path: &str) -> reqwest::RequestBuilder {
        self.http
            .request(method, self.url(path))
            .header("X-ZT1-Auth", self.token.as_str())
            .header(reqwest::header::ACCEPT, "application/json")
    }

    async fn text(
        &self,
        response: Result<reqwest::Response, reqwest::Error>,
        url: &str,
    ) -> Result<String, ZtError> {
        let response = response.map_err(|err| ZtError::from_reqwest(url, err))?;
        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|err| ZtError::from_reqwest(url, err))?;
        if !status.is_success() {
            return Err(ZtError::BadStatus {
                status: status.as_u16(),
                body: truncate(&body, 300),
            });
        }
        Ok(body)
    }

    /// Быстрая проверка доступности демона и корректности токена.
    pub async fn probe(&self) -> Result<(), ZtError> {
        let url = self.url("/status");
        self.text(self.request(Method::GET, "/status").send().await, &url)
            .await
            .map(|_| ())
    }

    /// `GET /status` — состояние узла.
    pub async fn status(&self) -> Result<NodeStatus, ZtError> {
        let url = self.url("/status");
        let body = self
            .text(self.request(Method::GET, "/status").send().await, &url)
            .await?;
        serde_json::from_str(&body)
            .map_err(|err| ZtError::Json(format!("{err}; ответ: {}", truncate(&body, 160))))
    }

    /// `GET /network` — подключённые сети.
    ///
    /// Новые демоны возвращают массив, очень старые — объект с ключами-Network ID.
    /// Понимаем оба формата, чтобы клиент не ломался на 1.6.x.
    pub async fn networks(&self) -> Result<Vec<Network>, ZtError> {
        let url = self.url("/network");
        let body = self
            .text(self.request(Method::GET, "/network").send().await, &url)
            .await?;
        let value: serde_json::Value = serde_json::from_str(&body)
            .map_err(|err| ZtError::Json(format!("{err}; ответ: {}", truncate(&body, 160))))?;

        match value {
            serde_json::Value::Array(items) => {
                serde_json::from_value::<Vec<Network>>(serde_json::Value::Array(items))
                    .map_err(|err| ZtError::Json(err.to_string()))
            }
            serde_json::Value::Object(map) => {
                let mut networks = Vec::with_capacity(map.len());
                for (_key, item) in map {
                    match serde_json::from_value::<Network>(item) {
                        Ok(network) => networks.push(network),
                        Err(err) => {
                            log::debug!(target: "zt", "сеть пропущена при разборе: {err}")
                        }
                    }
                }
                Ok(networks)
            }
            serde_json::Value::Null => Ok(Vec::new()),
            other => Err(ZtError::Json(format!(
                "неожиданный ответ /network: {}",
                truncate(&other.to_string(), 120)
            ))),
        }
    }

    /// `POST /network/{nwid}` — присоединиться к сети (тело `{}`).
    pub async fn join(&self, nwid: &str) -> Result<(), ZtError> {
        let path = format!("/network/{nwid}");
        let url = self.url(&path);
        let response = self
            .request(Method::POST, &path)
            .json(&serde_json::json!({}))
            .send()
            .await;
        self.text(response, &url).await.map(|_| ())
    }

    /// `DELETE /network/{nwid}` — покинуть сеть. Повторный вызов не считается ошибкой.
    pub async fn leave(&self, nwid: &str) -> Result<(), ZtError> {
        let path = format!("/network/{nwid}");
        let url = self.url(&path);
        let response = self.request(Method::DELETE, &path).send().await;
        match self.text(response, &url).await {
            Ok(_) => Ok(()),
            Err(err) if err.is_absent() => {
                log::debug!(target: "zt", "сеть {nwid} уже отключена");
                Ok(())
            }
            Err(err) => Err(err),
        }
    }
}

/// Приводит адрес API к каноническому виду и проверяет его.
///
/// Пустая строка означает «по умолчанию»: `http://127.0.0.1:9993`.
pub fn normalize_base_url(raw: &str) -> Result<String, ZtError> {
    let trimmed = raw.trim();
    let trimmed = trimmed.strip_suffix('/').unwrap_or(trimmed);
    if trimmed.is_empty() {
        return Ok(DEFAULT_BASE_URL.to_owned());
    }
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err(ZtError::Backend(format!(
            "адрес API должен начинаться с http:// или https://: «{trimmed}»"
        )));
    }
    if trimmed.contains(char::is_whitespace) {
        return Err(ZtError::Backend(
            "в адресе API не должно быть пробелов".to_owned(),
        ));
    }
    let Some((_scheme, host)) = trimmed.split_once("://") else {
        return Err(ZtError::Backend(format!(
            "не удалось разобрать адрес «{trimmed}»"
        )));
    };
    if host.is_empty() || host.starts_with('/') {
        return Err(ZtError::Backend(format!(
            "в адресе «{trimmed}» отсутствует хост"
        )));
    }
    Ok(trimmed.to_owned())
}

fn truncate(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    let mut result: String = trimmed.chars().take(max_chars).collect();
    if trimmed.chars().count() > max_chars {
        result.push('…');
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_url_means_default() {
        assert_eq!(
            normalize_base_url("   ").expect("default"),
            DEFAULT_BASE_URL.to_owned()
        );
    }

    #[test]
    fn strips_trailing_slash() {
        assert_eq!(
            normalize_base_url("http://127.0.0.1:9993/").expect("url"),
            "http://127.0.0.1:9993"
        );
    }

    #[test]
    fn rejects_missing_scheme() {
        assert!(normalize_base_url("127.0.0.1:9993").is_err());
        assert!(normalize_base_url("ftp://127.0.0.1:9993").is_err());
    }

    #[test]
    fn rejects_spaces_and_empty_host() {
        assert!(normalize_base_url("http://127.0.0.1 :9993").is_err());
        assert!(normalize_base_url("http:///status").is_err());
    }

    #[test]
    fn client_rejects_empty_token() {
        assert!(ApiClient::new(DEFAULT_BASE_URL, "   ").is_err());
    }

    #[test]
    fn client_keeps_normalized_url() {
        let client = ApiClient::new("http://127.0.0.1:9993/", "abcdefghijklmnop").expect("client");
        assert_eq!(client.base_url(), DEFAULT_BASE_URL);
    }

    #[test]
    fn truncation_is_char_safe() {
        assert_eq!(truncate("привет", 3), "при…");
        assert_eq!(truncate("ok", 10), "ok");
    }
}

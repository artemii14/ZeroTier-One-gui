//! Единый тип ошибки и «человеческие» подсказки к нему.
//!
//! Внутри хранятся только строки: это позволяет свободно пересылать ошибку между
//! потоком сети и потоком GUI (нужны `Send + 'static`) и держать журнал читаемым.

/// Ошибка обращения к ZeroTier.
#[derive(Debug, thiserror::Error)]
pub enum ZtError {
    /// Демон не отвечает, таймаут или обрыв соединения.
    #[error("нет связи с локальным сервисом {url} ({detail})")]
    Unreachable { url: String, detail: String },

    /// HTTP-код 4xx/5xx. Тело ответа обрезано, чтобы не раздувать журнал.
    #[error("сервис вернул код {status}: {body}")]
    BadStatus { status: u16, body: String },

    /// Ответ пришёл, но это не ожидаемый JSON.
    #[error("некорректный ответ API: {0}")]
    Json(String),

    /// Ошибка транспорта, не связанная с доступностью.
    #[error("транспортная ошибка: {0}")]
    Transport(String),

    /// Network ID не 16-ричный или неверной длины.
    #[error("{0}")]
    InvalidNetworkId(String),

    /// Токен не найден или пуст.
    #[error("токен доступа не найден: {0}")]
    NoToken(String),

    /// Бэкенд в принципе недоступен (например, на Android без libzt).
    #[error("{0}")]
    Unavailable(String),

    /// Нарушение бизнес-правил (сеть уже подключена и т.п.).
    #[error("{0}")]
    Backend(String),
}

impl ZtError {
    /// Короткая инструкция, что делать пользователю.
    pub fn hint(&self) -> &'static str {
        match self {
            Self::Unreachable { .. } => {
                "Проверьте, что служба ZeroTier One запущена и слушает 127.0.0.1:9993. \
                 На Linux: `sudo systemctl status zerotier-one`."
            }
            Self::BadStatus { status: 401, .. } => {
                "Токен не принят. Скопируйте authtoken.secret заново (нужны права root) \
                 или вставьте токен вручную в настройках."
            }
            Self::BadStatus { status: 403, .. } => {
                "Сервис отклонил запрос. Проверьте права на сокет/файл токена."
            }
            Self::BadStatus { status: 404, .. } => {
                "Сеть не найдена. Убедитесь, что Network ID скопирован из ZeroTier Central."
            }
            Self::BadStatus { .. } => "Подробности — на вкладке «Журнал».",
            Self::Json(_) => {
                "Версия локального API отличается от ожидаемой. Проверьте `zerotier-one -v`."
            }
            Self::Transport(_) => "Повторите попытку; при повторении проверьте сеть и журнал.",
            Self::InvalidNetworkId(_) => {
                "Network ID состоит из 16 шестнадцатеричных символов, например 8056c2e21c000001."
            }
            Self::NoToken(_) => {
                "Прочитайте /var/lib/zerotier-one/authtoken.secret (sudo) или задайте \
                 переменную окружения ZT_API_TOKEN."
            }
            Self::Unavailable(_) => "Сервис недоступен: см. подсказку на главном экране.",
            Self::Backend(_) => "Действие отклонено клиентом. Проверьте введённые данные.",
        }
    }

    /// HTTP-код, если он был.
    pub fn status_code(&self) -> Option<u16> {
        match self {
            Self::BadStatus { status, .. } => Some(*status),
            _ => None,
        }
    }

    /// Ошибка «сети нет» — при отключении её можно игнорировать.
    pub fn is_absent(&self) -> bool {
        self.status_code() == Some(404)
    }

    /// Преобразование ошибки `reqwest` с сохранением адреса для диагностики.
    pub(crate) fn from_reqwest(url: &str, err: reqwest::Error) -> Self {
        if err.is_connect() || err.is_timeout() || err.is_request() {
            Self::Unreachable {
                url: url.to_owned(),
                detail: err.to_string(),
            }
        } else {
            Self::Transport(err.to_string())
        }
    }
}

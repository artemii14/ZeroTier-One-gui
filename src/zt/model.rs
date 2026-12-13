//! Модели локального API ZeroTier One (JSON, camelCase).
//!
//! Все поля имеют `#[serde(default)]`: клиент должен переживать как старые
//! (1.6.x), так и новые (1.14.x) версии демона, где часть полей отсутствует.

use serde::{Deserialize, Deserializer};

/// `GET /status`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NodeStatus {
    /// 10-символьный адрес узла (он же Node ID в ZeroTier Central).
    pub address: String,
    /// Узел видит сеть планетарных корней.
    pub online: bool,
    /// Версия демона, например `1.14.0`.
    pub version: String,
    pub version_major: u32,
    pub version_minor: u32,
    pub version_rev: u32,
    /// Работает ли TCP-fallback (UDP 9993 заблокирован).
    pub tcp_fallback_active: bool,
    pub planet_world_id: u64,
    pub public_identity: String,
}

impl NodeStatus {
    pub fn version_or_dash(&self) -> &str {
        if self.version.trim().is_empty() {
            "—"
        } else {
            self.version.trim()
        }
    }
}

/// `GET /network` — одна подключённая сеть.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Network {
    /// Основной идентификатор (16 hex).
    pub id: String,
    /// Дубликат идентификатора в старых версиях API.
    pub nwid: String,
    pub name: String,
    /// Строковый статус: `OK`, `ACCESS_DENIED`, `REQUESTING_CONFIGURATION`, …
    #[serde(deserialize_with = "deserialize_status")]
    pub status: String,
    /// `PUBLIC` или `PRIVATE`.
    #[serde(rename = "type")]
    pub kind: String,
    pub mac: String,
    pub mtu: u32,
    pub assigned_addresses: Vec<String>,
    pub allow_managed: bool,
    pub allow_global: bool,
    pub allow_default: bool,
    pub allow_dns: bool,
    pub port_device_name: String,
    pub netconf_revision: i64,
    pub routes: Vec<Route>,
    pub dns: Option<Dns>,
}

/// Маршрут, выданный контроллером.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Route {
    pub target: String,
    pub via: Option<String>,
    pub flags: u32,
    pub metric: u32,
}

/// DNS-настройки сети.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Dns {
    pub domain: String,
    pub servers: Vec<String>,
}

impl Network {
    /// Идентификатор сети (в старых ответах API он лежит в `nwid`).
    pub fn nwid(&self) -> &str {
        let id = self.id.trim();
        if id.is_empty() {
            self.nwid.trim()
        } else {
            id
        }
    }

    pub fn display_name(&self) -> &str {
        let name = self.name.trim();
        if name.is_empty() {
            "Без названия"
        } else {
            name
        }
    }

    pub fn kind_label(&self) -> &str {
        match self.kind.trim().to_ascii_uppercase().as_str() {
            "PUBLIC" => "PUBLIC",
            "PRIVATE" => "PRIVATE",
            _ => "NETWORK",
        }
    }

    pub fn status_kind(&self) -> NetworkStatus {
        NetworkStatus::parse(&self.status)
    }

    /// Непустые поля «Allow …» для карточки деталей.
    pub fn allow_flags(&self) -> Vec<(&'static str, bool)> {
        vec![
            ("Managed", self.allow_managed),
            ("Global", self.allow_global),
            ("Default", self.allow_default),
            ("DNS", self.allow_dns),
        ]
    }
}

/// Нормализованный статус сети.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkStatus {
    /// Настроена и работает.
    Ok,
    /// Запросили конфигурацию у контроллера, ждём ответ.
    Requesting,
    /// Устройство не авторизовано в Network Members.
    AccessDenied,
    /// Контроллер требует авторизацию (новые версии).
    AuthRequired,
    /// Сеть не найдена на контроллере.
    NotFound,
    /// Ошибка порта/интерфейса.
    PortError,
    /// Клиент слишком старый для этой сети.
    ClientTooOld,
    /// Сеть отключена локально.
    Offline,
    /// Неизвестное значение — показываем как есть.
    Unknown,
}

impl NetworkStatus {
    /// Понимает и строковые, и числовые значения (libzt-коды).
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_uppercase().as_str() {
            "OK" | "1" => Self::Ok,
            "REQUESTING_CONFIGURATION" | "0" => Self::Requesting,
            "ACCESS_DENIED" | "2" => Self::AccessDenied,
            "NOT_FOUND" | "3" => Self::NotFound,
            "PORT_ERROR" | "4" => Self::PortError,
            "AUTHENTICATION_REQUIRED" | "5" => Self::AuthRequired,
            "CLIENT_TOO_OLD" | "6" => Self::ClientTooOld,
            "OFFLINE" => Self::Offline,
            _ => Self::Unknown,
        }
    }

    pub fn label_ru(self) -> &'static str {
        match self {
            Self::Ok => "Подключена",
            Self::Requesting => "Получение конфигурации",
            Self::AccessDenied => "Доступ запрещён",
            Self::AuthRequired => "Требуется авторизация",
            Self::NotFound => "Сеть не найдена",
            Self::PortError => "Ошибка интерфейса",
            Self::ClientTooOld => "Клиент устарел",
            Self::Offline => "Отключена",
            Self::Unknown => "Статус неизвестен",
        }
    }

    pub fn is_ok(self) -> bool {
        matches!(self, Self::Ok)
    }

    /// Сеть подключена, но контроллер ещё не пустил устройство.
    pub fn awaiting_authorization(self) -> bool {
        matches!(
            self,
            Self::AccessDenied | Self::AuthRequired | Self::Requesting
        )
    }
}

/// `status` может приходить строкой или числом — принимаем оба варианта.
fn deserialize_status<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Text(String),
        Number(i64),
    }

    Ok(match Raw::deserialize(deserializer)? {
        Raw::Text(text) => text,
        Raw::Number(code) => code.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS_JSON: &str = r#"{
        "address": "89e92ceee5",
        "online": true,
        "planetWorldId": 149604618,
        "planetWorldTimestamp": 1596131359437,
        "publicIdentity": "89e92ceee5:0:abcdef",
        "tcpFallbackActive": false,
        "version": "1.14.0",
        "versionBuild": 0,
        "versionMajor": 1,
        "versionMinor": 14,
        "versionRev": 0
    }"#;

    const NETWORK_JSON: &str = r#"{
        "allowDNS": false,
        "allowDefault": false,
        "allowGlobal": true,
        "allowManaged": true,
        "assignedAddresses": ["10.147.20.42/24", "fc00::1/64"],
        "broadcastEnabled": false,
        "bridge": false,
        "dhcp": false,
        "dns": { "domain": "", "servers": [] },
        "id": "8056c2e21c000001",
        "mac": "8a:19:2f:24:aa:bb",
        "mtu": 2800,
        "multicastSubscriptions": [],
        "name": "earth",
        "netconfRevision": 12,
        "nwid": "8056c2e21c000001",
        "portDeviceName": "ztabcdef",
        "routes": [ { "flags": 0, "metric": 0, "target": "10.147.20.0/24", "via": null } ],
        "status": "OK",
        "type": "PUBLIC",
        "clientVersion": "1.14.0"
    }"#;

    #[test]
    fn parses_status() {
        let status: NodeStatus = serde_json::from_str(STATUS_JSON).expect("status");
        assert_eq!(status.address, "89e92ceee5");
        assert!(status.online);
        assert_eq!(status.version_or_dash(), "1.14.0");
        assert_eq!(status.version_minor, 14);
        assert!(!status.tcp_fallback_active);
    }

    #[test]
    fn parses_network() {
        let network: Network = serde_json::from_str(NETWORK_JSON).expect("network");
        assert_eq!(network.nwid(), "8056c2e21c000001");
        assert_eq!(network.display_name(), "earth");
        assert_eq!(network.status_kind(), NetworkStatus::Ok);
        assert_eq!(network.kind_label(), "PUBLIC");
        assert_eq!(network.assigned_addresses.len(), 2);
        assert_eq!(network.mtu, 2800);
        assert_eq!(network.routes.len(), 1);
        assert_eq!(network.routes[0].target, "10.147.20.0/24");
        assert!(network.routes[0].via.is_none());
        assert!(network.allow_managed);
    }

    #[test]
    fn tolerates_missing_and_numeric_fields() {
        let json = r#"{ "id": "a09acf0233a1b2c3", "status": 2 }"#;
        let network: Network = serde_json::from_str(json).expect("network");
        assert_eq!(network.status_kind(), NetworkStatus::AccessDenied);
        assert!(network.name.is_empty());
        assert!(network.routes.is_empty());
        assert!(!network.allow_managed);
    }

    #[test]
    fn statuses_round_trip() {
        assert_eq!(NetworkStatus::parse("ok"), NetworkStatus::Ok);
        assert_eq!(
            NetworkStatus::parse("REQUESTING_CONFIGURATION"),
            NetworkStatus::Requesting
        );
        assert_eq!(
            NetworkStatus::parse("AUTHENTICATION_REQUIRED"),
            NetworkStatus::AuthRequired
        );
        assert_eq!(NetworkStatus::parse("5"), NetworkStatus::AuthRequired);
        assert_eq!(NetworkStatus::parse("странное"), NetworkStatus::Unknown);
        assert!(NetworkStatus::AccessDenied.awaiting_authorization());
        assert!(!NetworkStatus::Ok.awaiting_authorization());
    }

    #[test]
    fn fallback_to_nwid_when_id_missing() {
        let network: Network =
            serde_json::from_str(r#"{ "nwid": "8056c2e21c000001" }"#).expect("network");
        assert_eq!(network.nwid(), "8056c2e21c000001");
        assert_eq!(network.display_name(), "Без названия");
    }
}

//! Демо-бэкенд.
//!
//! Позволяет запустить приложение и пройти по интерфейсу без установленного
//! демона ZeroTier (полезно для разработки UI и для показа на Android).
//! Данные живут в памяти процесса, сетевых запросов нет.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use crate::zt::error::ZtError;
use crate::zt::model::{Dns, Network, NodeStatus, Route};

const DEMO_ADDRESS: &str = "89e92ceee5";

#[derive(Debug, Default)]
struct State {
    networks: Vec<Network>,
}

/// Имитация локального API.
#[derive(Clone, Default)]
pub struct MockBackend {
    state: Arc<Mutex<State>>,
}

impl MockBackend {
    /// Создаёт демо-набор: публичная сеть `earth` и приватная сеть без авторизации.
    pub fn new() -> Self {
        let earth = Network {
            id: "8056c2e21c000001".to_owned(),
            nwid: "8056c2e21c000001".to_owned(),
            name: "earth".to_owned(),
            status: "OK".to_owned(),
            kind: "PUBLIC".to_owned(),
            mac: "8a:19:2f:24:aa:bb".to_owned(),
            mtu: 2800,
            assigned_addresses: vec!["10.147.20.42/24".to_owned()],
            allow_managed: true,
            allow_global: true,
            allow_dns: true,
            port_device_name: "ztabcdef".to_owned(),
            netconf_revision: 12,
            routes: vec![Route {
                target: "10.147.20.0/24".to_owned(),
                via: None,
                flags: 0,
                metric: 0,
            }],
            dns: Some(Dns {
                domain: String::new(),
                servers: Vec::new(),
            }),
            ..Network::default()
        };

        let lab = Network {
            id: "a09acf0233a1b2c3".to_owned(),
            nwid: "a09acf0233a1b2c3".to_owned(),
            name: "home-lab".to_owned(),
            status: "ACCESS_DENIED".to_owned(),
            kind: "PRIVATE".to_owned(),
            mac: "8a:19:2f:24:cc:dd".to_owned(),
            mtu: 2800,
            allow_managed: true,
            port_device_name: "ztghijkl".to_owned(),
            netconf_revision: 4,
            ..Network::default()
        };

        Self {
            state: Arc::new(Mutex::new(State {
                networks: vec![earth, lab],
            })),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Небольшая задержка «как у сети», чтобы индикаторы загрузки были видны.
    async fn latency() {
        tokio::time::sleep(Duration::from_millis(140)).await;
    }

    pub async fn status(&self) -> Result<NodeStatus, ZtError> {
        Self::latency().await;
        Ok(NodeStatus {
            address: DEMO_ADDRESS.to_owned(),
            online: true,
            version: "1.14.0 (демо)".to_owned(),
            version_major: 1,
            version_minor: 14,
            planet_world_id: 149_604_618,
            ..NodeStatus::default()
        })
    }

    pub async fn networks(&self) -> Result<Vec<Network>, ZtError> {
        Self::latency().await;
        Ok(self.lock().networks.clone())
    }

    pub async fn join(&self, nwid: &str) -> Result<(), ZtError> {
        Self::latency().await;
        {
            let mut state = self.lock();
            if state.networks.iter().any(|net| net.nwid() == nwid) {
                return Err(ZtError::Backend(format!("сеть {nwid} уже подключена")));
            }
            state.networks.push(Network {
                id: nwid.to_owned(),
                nwid: nwid.to_owned(),
                name: format!("demo-{nwid}"),
                // Свежеподключённая сеть ждёт авторизации в ZeroTier Central —
                // ровно как в жизни, это хороший сценарий для гайда.
                status: "AUTHENTICATION_REQUIRED".to_owned(),
                kind: "PRIVATE".to_owned(),
                mtu: 2800,
                allow_managed: true,
                ..Network::default()
            });
        }
        Ok(())
    }

    pub async fn leave(&self, nwid: &str) -> Result<(), ZtError> {
        Self::latency().await;
        let mut state = self.lock();
        state.networks.retain(|net| net.nwid() != nwid);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zt::model::NetworkStatus;

    #[tokio::test]
    async fn demo_dataset_is_consistent() {
        let mock = MockBackend::new();
        let status = mock.status().await.expect("status");
        assert_eq!(status.address, DEMO_ADDRESS);

        let networks = mock.networks().await.expect("networks");
        assert_eq!(networks.len(), 2);
        assert_eq!(networks[0].status_kind(), NetworkStatus::Ok);
        assert_eq!(networks[1].status_kind(), NetworkStatus::AccessDenied);
    }

    #[tokio::test]
    async fn join_and_leave_round_trip() {
        let mock = MockBackend::new();
        mock.join("ffeeddccbbaa0099").await.expect("join");

        let networks = mock.networks().await.expect("networks");
        assert_eq!(networks.len(), 3);
        let joined = networks
            .iter()
            .find(|net| net.nwid() == "ffeeddccbbaa0099")
            .expect("joined network");
        assert_eq!(joined.status_kind(), NetworkStatus::AuthRequired);

        mock.leave("ffeeddccbbaa0099").await.expect("leave");
        assert_eq!(mock.networks().await.expect("networks").len(), 2);
    }

    #[tokio::test]
    async fn joining_twice_is_an_error() {
        let mock = MockBackend::new();
        let err = mock.join("8056c2e21c000001").await.expect_err("ошибка");
        assert!(matches!(err, ZtError::Backend(_)));
    }

    #[tokio::test]
    async fn leaving_unknown_network_is_idempotent() {
        let mock = MockBackend::new();
        mock.leave("0000000000000000").await.expect("ok");
    }
}

//! Слой интеграции с ZeroTier One.
//!
//! - [`model`] — структуры JSON локального API;
//! - [`client`] — тонкий асинхронный HTTP-клиент (`X-ZT1-Auth`, 127.0.0.1:9993);
//! - [`backend`] — выбор источника данных: реальный демон, демо-режим, «недоступно»;
//! - [`mock`] — детерминированная имитация для UI-разработки и скриншотов;
//! - [`error`] — единый тип ошибки с подсказками для пользователя.

pub mod backend;
pub mod client;
pub mod error;
pub mod mock;
pub mod model;

pub use error::ZtError;
pub use model::{Network, NetworkStatus, NodeStatus};

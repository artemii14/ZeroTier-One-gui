//! Слой приложения: состояние, команды, события и фоновый сервис.
//!
//! Взаимодействие одностороннее и без блокировок:
//!
//! ```text
//! UI  --Command-->  канал  -->  поток сервиса (tokio + reqwest)
//! UI  <--Event----  канал  <--
//! ```
//!
//! * [`actions`] — типы `Command` и `Event`;
//! * [`state`] — `AppState` (чистые данные + редьюсер), `Settings`, валидация;
//! * [`service`] — поток с рантаймом tokio, владеющий HTTP-клиентом.

pub mod actions;
pub mod service;
pub mod state;

pub use actions::{Command, Event};
pub use state::{AppState, Settings};

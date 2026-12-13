//! Типы сообщений между интерфейсом и фоновым сервисом.

use crate::app::state::Settings;
use crate::zt::backend::BackendInfo;
use crate::zt::error::ZtError;
use crate::zt::model::{Network, NodeStatus};

/// Команда из UI в сервис. Отправка никогда не блокирует поток отрисовки.
#[derive(Debug, Clone)]
pub enum Command {
    /// Перечитать статус и список сетей.
    Refresh,
    /// Подключиться к сети по сырой строке из поля ввода (валидация — в сервисе).
    Join(String),
    /// Включить (`POST /network/{id}`) или отключить (`DELETE /network/{id}`) сеть.
    SetEnabled { nwid: String, enabled: bool },
    /// Применить новые настройки: адрес API, токен, частота опроса, демо-режим.
    ApplySettings(Box<Settings>),
    /// Корректно остановить поток сервиса.
    Shutdown,
}

/// Событие из сервиса в UI.
#[derive(Debug)]
pub enum Event {
    /// Активный бэкенд изменился (или изменилось его описание).
    Backend(BackendInfo),
    /// Результат `GET /status`.
    Status(Result<NodeStatus, ZtError>),
    /// Результат `GET /network`.
    Networks(Result<Vec<Network>, ZtError>),
    /// Завершилась операция подключения.
    Joined {
        nwid: String,
        result: Result<(), ZtError>,
    },
    /// Завершилась операция отключения.
    Left {
        nwid: String,
        result: Result<(), ZtError>,
    },
    /// Цикл обновления закончен — можно снимать индикаторы загрузки.
    CycleDone,
    /// Фатальная ошибка инициализации сервиса (поток/рантайм).
    Fatal(String),
}

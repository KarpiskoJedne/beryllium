//! Engine-internal commands (version-agnostic).

#![warn(rust_2018_idioms)]

/// Internal command dispatched to gameplay systems.
#[derive(Debug, Clone)]
pub enum InternalCommand {
    SendEvent {
        event: crate::events::InternalEvent,
    },
    Broadcast {
        event: crate::events::InternalEvent,
        exclude: Option<beryllium_core::EntityId>,
    },
}

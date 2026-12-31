//! Authentication: offline, Mojang/Yggdrasil session verification, forwarding.

#![warn(rust_2018_idioms)]

mod authenticator;
mod mojang;
mod offline;

pub use authenticator::{Auth, AuthError, AuthMode, AuthResult, Authenticator};
pub use mojang::MojangAuth;
pub use offline::{OfflineAuth, offline_uuid};

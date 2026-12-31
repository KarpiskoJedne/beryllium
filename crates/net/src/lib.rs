//! async I/O (tokio / epoll / io_uring), packet batching, session management.
//!
//! Only Minecraft 26.4.1 (protocol 779) is supported via valence_protocol.
//! Multi-version support (ViaVersion / ViaBackwards) has been removed.

#![warn(rust_2018_idioms)]

pub mod batch;
pub mod connection;
pub mod dispatcher;
pub mod encryption;
pub mod listener;
pub mod session;

pub use connection::{Connection, ReadStatus};
pub use dispatcher::{Broadcast, DispatchResult, dispatch, uuid_string_to_bytes};
pub use encryption::Cfb8;
pub use listener::TcpListener;
pub use session::{Session, SessionState};

#[cfg(test)]
mod tests {
    #[test]
    fn net_compiles() {
        assert_eq!(1 + 1, 2);
    }
}

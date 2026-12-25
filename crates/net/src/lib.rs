//! async I/O (tokio / epoll / io_uring), packet batching, session management.

#![warn(rust_2018_idioms)]

pub mod batch;
pub mod connection;
pub mod dispatcher;
pub mod encryption;
pub mod listener;
pub mod proxy;
pub mod session;

pub use connection::{Connection, ReadStatus};
pub use dispatcher::{Broadcast, DispatchResult, dispatch};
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

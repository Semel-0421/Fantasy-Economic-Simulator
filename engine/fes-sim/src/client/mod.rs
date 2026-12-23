//! Shared desktop and web session contracts.
pub mod journal;
pub mod orders;
pub mod protocol;
pub mod session;

#[cfg(feature = "scenario")]
pub use session::transport;

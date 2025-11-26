//! # Act
//! 
//! `act` is a task scheduler service that runs as a systemd service per user session
//! and executes tasks on behalf of the user. Tasks are defined in files located in
//! `~/.config/act/` using a custom DSL.

pub mod config;
pub mod error;
pub mod executor;
pub mod parser;
pub mod scheduler;
pub mod state;
pub mod systemd;

/// Re-export common types and functions
pub use error::Error;
pub use config::Config;

/// Result type for act operations
pub type Result<T> = std::result::Result<T, Error>;

/// Version information
pub const VERSION: &str = env!("CARGO_PKG_VERSION");


//! Error types for the act service

use thiserror::Error;

/// Main error type for the act service
#[derive(Debug, Error)]
pub enum Error {
    /// Error during configuration loading or parsing
    #[error("Configuration error: {0}")]
    Config(String),

    /// Error during task parsing
    #[error("Task parsing error: {0}")]
    Parse(String),

    /// Error during task execution
    #[error("Task execution error: {0}")]
    Execution(String),

    /// Error during scheduler operation
    #[error("Scheduler error: {0}")]
    Scheduler(String),

    /// Error during state management
    #[error("State management error: {0}")]
    State(String),

    /// Error during systemd integration
    #[error("Systemd integration error: {0}")]
    Systemd(String),

    /// IO error
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// Generic error
    #[error("{0}")]
    Other(String),
}

/// Helper function to convert any error to an Error::Other
pub fn other<E: std::fmt::Display>(err: E) -> Error {
    Error::Other(err.to_string())
}

/// Helper function to convert any error to an Error::Config
pub fn config_err<E: std::fmt::Display>(err: E) -> Error {
    Error::Config(err.to_string())
}

/// Helper function to convert any error to an Error::Parse
pub fn parse_err<E: std::fmt::Display>(err: E) -> Error {
    Error::Parse(err.to_string())
}

/// Helper function to convert any error to an Error::Execution
pub fn execution_err<E: std::fmt::Display>(err: E) -> Error {
    Error::Execution(err.to_string())
}

/// Helper function to convert any error to an Error::Scheduler
pub fn scheduler_err<E: std::fmt::Display>(err: E) -> Error {
    Error::Scheduler(err.to_string())
}

/// Helper function to convert any error to an Error::State
pub fn state_err<E: std::fmt::Display>(err: E) -> Error {
    Error::State(err.to_string())
}

/// Helper function to convert any error to an Error::Systemd
pub fn systemd_err<E: std::fmt::Display>(err: E) -> Error {
    Error::Systemd(err.to_string())
}


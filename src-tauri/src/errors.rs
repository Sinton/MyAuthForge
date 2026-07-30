use serde::Serialize;
use std::error::Error;
use std::fmt::{Display, Formatter};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCategory {
    Validation,
    NotFound,
    Conflict,
    Network,
    Io,
    Task,
    Cancelled,
    Internal,
}

#[derive(Debug, Clone, Serialize, TS)]
pub struct CommandError {
    pub code: String,
    pub category: ErrorCategory,
    pub message: String,
    pub retryable: bool,
}

pub type CommandResult<T> = std::result::Result<T, CommandError>;

#[derive(Debug)]
pub struct DomainError {
    code: &'static str,
    category: ErrorCategory,
    message: String,
    retryable: bool,
    source: Option<Box<dyn Error + Send + Sync>>,
}

impl DomainError {
    pub(crate) fn validation(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(code, ErrorCategory::Validation, message, false)
    }

    pub(crate) fn not_found(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(code, ErrorCategory::NotFound, message, false)
    }

    pub(crate) fn conflict(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(code, ErrorCategory::Conflict, message, false)
    }

    pub(crate) fn network(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(code, ErrorCategory::Network, message, true)
    }

    pub(crate) fn io(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(code, ErrorCategory::Io, message, false)
    }

    pub(crate) fn task(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(code, ErrorCategory::Task, message, true)
    }

    pub(crate) fn cancelled() -> Self {
        Self::new(
            "task_cancelled",
            ErrorCategory::Cancelled,
            "任务已取消",
            true,
        )
    }

    pub(crate) fn internal(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(code, ErrorCategory::Internal, message, false)
    }

    pub(crate) fn with_source<E>(mut self, source: E) -> Self
    where
        E: Error + Send + Sync + 'static,
    {
        self.source = Some(Box::new(source));
        self
    }

    fn new(
        code: &'static str,
        category: ErrorCategory,
        message: impl Into<String>,
        retryable: bool,
    ) -> Self {
        Self {
            code,
            category,
            message: message.into(),
            retryable,
            source: None,
        }
    }
}

impl CommandError {
    pub(crate) fn validation(code: &str, message: String) -> Self {
        Self {
            code: code.into(),
            category: ErrorCategory::Validation,
            message,
            retryable: false,
        }
    }

    pub(crate) fn conflict(code: &str, message: String) -> Self {
        Self {
            code: code.into(),
            category: ErrorCategory::Conflict,
            message,
            retryable: false,
        }
    }

    pub(crate) fn not_found(code: &str, message: String) -> Self {
        Self {
            code: code.into(),
            category: ErrorCategory::NotFound,
            message,
            retryable: false,
        }
    }

    pub(crate) fn cancelled() -> Self {
        Self {
            code: "task_cancelled".into(),
            category: ErrorCategory::Cancelled,
            message: "任务已取消".into(),
            retryable: true,
        }
    }

    fn from_anyhow(error: anyhow::Error) -> Self {
        let message = format!("{error:#}");
        if let Some(source) = error.downcast_ref::<DomainError>() {
            return Self {
                code: source.code.into(),
                category: source.category,
                message,
                retryable: source.retryable,
            };
        }
        if let Some(source) = error.downcast_ref::<reqwest::Error>() {
            return Self {
                code: if source.is_timeout() {
                    "network_timeout".into()
                } else {
                    "network_request_failed".into()
                },
                category: ErrorCategory::Network,
                message,
                retryable: true,
            };
        }
        if let Some(source) = error.downcast_ref::<std::io::Error>() {
            return Self {
                code: if source.kind() == std::io::ErrorKind::NotFound {
                    "path_not_found".into()
                } else {
                    "filesystem_operation_failed".into()
                },
                category: if source.kind() == std::io::ErrorKind::NotFound {
                    ErrorCategory::NotFound
                } else {
                    ErrorCategory::Io
                },
                message,
                retryable: matches!(
                    source.kind(),
                    std::io::ErrorKind::Interrupted
                        | std::io::ErrorKind::WouldBlock
                        | std::io::ErrorKind::TimedOut
                ),
            };
        }

        Self {
            code: "operation_failed".into(),
            category: ErrorCategory::Internal,
            message,
            retryable: false,
        }
    }
}

impl From<anyhow::Error> for CommandError {
    fn from(error: anyhow::Error) -> Self {
        Self::from_anyhow(error)
    }
}

impl Display for CommandError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for CommandError {}

impl Display for DomainError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl Error for DomainError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source
            .as_deref()
            .map(|source| source as &(dyn Error + 'static))
    }
}

impl From<DomainError> for CommandError {
    fn from(error: DomainError) -> Self {
        Self {
            code: error.code.into(),
            category: error.category,
            message: error.message,
            retryable: error.retryable,
        }
    }
}

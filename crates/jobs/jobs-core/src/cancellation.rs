//! Cooperative cancellation reported as a job error.

use runtime_core::CancellationToken as RuntimeCancellationToken;

use crate::error::{JobError, Result};

/// Compatibility wrapper for the runtime's cooperative cancellation token.
#[derive(Debug, Clone, Default)]
pub struct CancellationToken {
    inner: RuntimeCancellationToken,
}

impl CancellationToken {
    /// Creates a new token.
    pub fn new() -> Self {
        Self::default()
    }

    /// Requests cancellation.
    pub fn cancel(&self) {
        self.inner.cancel();
    }

    /// Returns whether cancellation has been requested.
    pub fn is_cancelled(&self) -> bool {
        self.inner.is_cancelled()
    }

    /// Returns `JobError::Cancelled` when cancellation has been requested.
    pub fn check_cancelled(&self) -> Result<()> {
        if self.is_cancelled() {
            Err(JobError::Cancelled)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancellation_token_maps_cancelled_state_to_job_error() {
        let token = CancellationToken::new();
        assert_eq!(token.check_cancelled(), Ok(()));

        token.cancel();

        assert_eq!(token.check_cancelled(), Err(JobError::Cancelled));
    }

    #[test]
    fn cancellation_token_clone_observes_runtime_state() {
        let token = CancellationToken::new();
        let cloned = token.clone();

        std::thread::spawn(move || cloned.cancel())
            .join()
            .expect("cancellation thread should finish");

        assert!(token.is_cancelled());
    }
}

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

/// A shareable token for cooperative cancellation.
///
/// Cancellation is sticky: after any clone requests cancellation, all clones
/// continue to observe the cancelled state.
#[derive(Debug, Clone, Default)]
pub struct CancellationToken {
    cancelled: Arc<AtomicBool>,
}

impl CancellationToken {
    /// Creates an uncancelled token.
    pub fn new() -> Self {
        Self::default()
    }

    /// Requests cancellation.
    ///
    /// Repeated requests are idempotent.
    pub fn cancel(&self) {
        // SeqCst keeps cancellation observation straightforward across threads:
        // every load and store participates in one global order.
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Returns whether cancellation has been requested by any clone.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn cancellation_token_starts_uncancelled_and_stays_cancelled() {
        assert_send_sync::<CancellationToken>();

        let token = CancellationToken::new();
        assert!(!token.is_cancelled());

        token.cancel();
        token.cancel();

        assert!(token.is_cancelled());
    }

    #[test]
    fn cancellation_token_shares_state_across_threads() {
        let token = CancellationToken::new();
        let worker_token = token.clone();

        std::thread::spawn(move || worker_token.cancel())
            .join()
            .expect("cancellation thread should finish");

        assert!(token.is_cancelled());
    }
}

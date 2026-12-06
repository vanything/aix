use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone)]
pub struct CancelToken {
    inner: CancellationToken,
}

impl Default for CancelToken {
    fn default() -> Self {
        Self {
            inner: CancellationToken::new(),
        }
    }
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.inner.cancel();
    }

    pub fn is_cancelled(&self) -> bool {
        self.inner.is_cancelled()
    }

    pub async fn cancelled(&self) {
        self.inner.cancelled().await;
    }
}

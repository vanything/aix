use std::pin::Pin;

use async_trait::async_trait;
use futures_core::Stream;

use crate::error::ProviderError;

use super::request::ChatRequest;
use super::stream::StreamEvent;

pub type EventStream = Pin<Box<dyn Stream<Item = Result<StreamEvent, ProviderError>> + Send>>;

#[async_trait]
pub trait Provider: Send + Sync {
    fn name(&self) -> &'static str;
    async fn stream(&self, request: ChatRequest) -> Result<EventStream, ProviderError>;
}

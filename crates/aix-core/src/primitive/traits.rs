use async_trait::async_trait;

use super::capability::Capability;
use super::error::PrimitiveError;
use super::request::PrimitiveRequest;
use super::response::PrimitiveOutput;

#[async_trait]
pub trait Primitive: Send + Sync {
    fn capability(&self) -> Capability;
    async fn invoke(&self, request: PrimitiveRequest) -> Result<PrimitiveOutput, PrimitiveError>;
}

use crate::{AppConfig, StreamState, StreamStats};
use async_trait::async_trait;

/// Abstraction over the streaming pipeline (FFmpeg now, native wgpu later).
#[async_trait]
pub trait StreamBackend: Send + Sync {
    async fn start(&self, config: &AppConfig) -> anyhow::Result<()>;
    async fn stop(&self) -> anyhow::Result<()>;
    fn status(&self) -> StreamState;
    fn stats(&self) -> StreamStats;
}

pub mod catalog;
pub mod commands;
pub mod config;
pub mod demo;
#[cfg(feature = "ebpf")]
mod ebpf;
pub mod http;
pub mod keys;
pub mod socks;
pub mod store;
pub mod traffic;

use std::sync::{Arc, Mutex};

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Serialize database operations on blocking workers. Sessions share the
/// accounting ledger but do not touch SQLite on each packet.
#[derive(Clone)]
pub struct Node(Arc<Mutex<store::Store>>);
impl Node {
    pub fn new(store: store::Store) -> Self {
        Self(Arc::new(Mutex::new(store)))
    }
    pub async fn run<R: Send + 'static>(
        &self,
        f: impl FnOnce(&store::Store) -> anyhow::Result<R> + Send + 'static,
    ) -> anyhow::Result<R> {
        let db = self.0.clone();
        tokio::task::spawn_blocking(move || {
            let store = db
                .lock()
                .map_err(|_| anyhow::anyhow!("store unavailable"))?;
            f(&store)
        })
        .await?
    }
}

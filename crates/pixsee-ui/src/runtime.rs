//! Shared multi-threaded Tokio runtime for background decoding, preloading, and I/O.

use std::sync::OnceLock;
use tokio::runtime::Runtime;

static RUNTIME: OnceLock<Runtime> = OnceLock::new();

pub fn tokio_rt() -> &'static Runtime {
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .thread_name("pixsee-io")
            .enable_all()
            .build()
            .expect("Failed to create PixSee Tokio runtime")
    })
}

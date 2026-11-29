//! Platform-independent ClipVault core: models, storage, config, and IPC protocol.

pub mod blob;
pub mod config;
pub mod error;
pub mod formats;
pub mod hash;
pub mod ipc;
pub mod ipc_client;
pub mod model;
pub mod privacy;
pub mod retention;
pub mod self_copy;
pub mod storage;

pub use blob::{BlobStore, DEFAULT_BLOB_THRESHOLD};
pub use config::{AppPaths, Config, LimitsConfig, RetentionConfig, StorageConfig, WatcherConfig};
pub use error::{CoreError, CoreResult};
pub use formats::{default_threshold, infer_kind, load_format_bytes, offload_large_formats};
pub use hash::{content_hash, hash_bytes};
pub use ipc::{
    decode_message, encode_message, Command, ItemSummary, Request, Response, ResponseBody,
    ResponseResult, PROTOCOL_VERSION,
};
pub use ipc_client::{call as ipc_call, endpoint_name as ipc_endpoint_name};
pub use model::{ClipboardItem, FormatPayload, ItemKind, NewClipboardItem};
pub use privacy::{PrivacyConfig, PrivacyDropReason, PrivacyFilters};
pub use retention::{evaluate_pressure, exceeds_item_limit, RetentionPressure, RetentionSnapshot};
pub use self_copy::SelfCopyGuard;
pub use storage::{CaptureOutcome, RetentionReport, Store, SCHEMA_VERSION};

/// Crate version inherited from the workspace package version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Returns the ClipVault core library version string.
pub fn version() -> &'static str {
    VERSION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_nonempty() {
        assert!(!version().is_empty());
    }
}

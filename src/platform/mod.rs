//! Which backend an app gets by default.

#[cfg(any(target_os = "ios", target_os = "macos"))]
pub(crate) mod apple;
pub(crate) mod unsupported;

use std::sync::Arc;

use crate::{backend::Backend, error::StoreKitError};

pub(crate) fn default_backend() -> Arc<dyn Backend> {
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    {
        Arc::new(apple::AppleBackend)
    }
    #[cfg(not(any(target_os = "ios", target_os = "macos")))]
    {
        Arc::new(unsupported::UnsupportedBackend)
    }
}

pub(crate) fn start_update_events() -> Result<(), StoreKitError> {
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    {
        apple::start_update_events()
    }
    #[cfg(not(any(target_os = "ios", target_os = "macos")))]
    {
        Ok(())
    }
}

#[cfg(target_os = "ios")]
pub(crate) async fn begin_refund_request(transaction_id: &str) -> Result<String, StoreKitError> {
    apple::begin_refund_request(transaction_id).await
}

#[cfg(not(target_os = "ios"))]
pub(crate) async fn begin_refund_request(transaction_id: &str) -> Result<String, StoreKitError> {
    let _ = transaction_id;
    Err(StoreKitError::new(crate::ErrorKind::Unsupported)
        .with_message("refund requests require iOS"))
}

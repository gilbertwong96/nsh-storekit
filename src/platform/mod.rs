//! Which backend an app gets by default.

pub(crate) mod unsupported;

use std::sync::Arc;

use crate::backend::Backend;

pub(crate) fn default_backend() -> Arc<dyn Backend> {
    Arc::new(unsupported::UnsupportedBackend)
}

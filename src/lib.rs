//! StoreKit 2 for Native Shell apps.

use nsh_core::prelude::*;

mod backend;
mod error;
mod events;
mod fake;
mod model;
mod native;
mod options;
mod platform;
mod storekit;

pub use backend::{Backend, BackendFuture, UpdateObserver};
pub use error::{ErrorKind, StoreKitError, from_swift_error_envelope};
pub use events::UpdateSubscription;
pub use fake::{FakeBackend, HeldPurchase};
pub use model::*;
pub use options::*;
pub use platform::unsupported::UnsupportedBackend;
pub use storekit::StoreKit;

/// The native module the TSX wrapper imports.
#[native_module("nsh-storekit/native")]
fn native(registry: &mut Registry) {
    native::start();
    registry.module::<native::NativeStoreKit>();
}

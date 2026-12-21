//! StoreKit 2 for Native Shell apps.

mod backend;
mod error;
mod events;
mod fake;
mod model;
mod options;
mod platform;
mod storekit;

pub use backend::{Backend, UpdateObserver};
pub use error::{ErrorKind, StoreKitError, from_swift_error_envelope};
pub use events::UpdateSubscription;
pub use fake::{FakeBackend, HeldPurchase};
pub use model::*;
pub use options::*;
pub use platform::unsupported::UnsupportedBackend;
pub use storekit::StoreKit;

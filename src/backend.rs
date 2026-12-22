//! What a store implementation answers for the facade.

use std::{future::Future, pin::Pin, sync::Arc};

use crate::{
    error::StoreKitError,
    model::{
        AppTransaction, Product, PurchaseResult, Storefront, SubscriptionStatus, Transaction,
        TransactionUpdate, Verification,
    },
    options::PurchaseOptions,
};

pub(crate) type BackendFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, StoreKitError>> + Send + 'a>>;

pub type UpdateObserver = Arc<dyn Fn(TransactionUpdate) + Send + Sync>;

/// The store the facade talks to: the Swift StoreKit 2 backend on Apple
/// targets, an unavailable stub elsewhere, or a fake for tests.
pub trait Backend: Send + Sync {
    fn available(&self) -> bool;
    fn can_make_payments(&self) -> bool;
    fn device_verification_id(&self) -> Option<String>;
    fn products<'a>(&'a self, ids: &'a [String]) -> BackendFuture<'a, Vec<Product>>;
    fn purchase<'a>(
        &'a self,
        product_id: &'a str,
        options: &'a PurchaseOptions,
    ) -> BackendFuture<'a, PurchaseResult>;
    fn finish<'a>(&'a self, transaction_id: &'a str) -> BackendFuture<'a, ()>;
    fn current_entitlements(&self) -> BackendFuture<'_, Vec<Verification<Transaction>>>;
    fn all(&self) -> BackendFuture<'_, Vec<Verification<Transaction>>>;
    fn unfinished(&self) -> BackendFuture<'_, Vec<Verification<Transaction>>>;
    fn latest<'a>(
        &'a self,
        product_id: &'a str,
    ) -> BackendFuture<'a, Option<Verification<Transaction>>>;
    fn subscription_status<'a>(
        &'a self,
        group_id: &'a str,
    ) -> BackendFuture<'a, Vec<SubscriptionStatus>>;
    fn sync(&self) -> BackendFuture<'_, ()>;
    fn storefront(&self) -> BackendFuture<'_, Storefront>;
    fn app_transaction<'a>(
        &'a self,
        refresh: bool,
    ) -> BackendFuture<'a, Verification<AppTransaction>>;
    fn on_transaction_update(&self, observer: UpdateObserver) -> Box<dyn FnOnce() + Send>;
}

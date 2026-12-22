//! The backend on targets without StoreKit: nothing is available.

use crate::{
    backend::{Backend, BackendFuture, UpdateObserver},
    error::{ErrorKind, StoreKitError},
    model::{
        AppTransaction, Product, PurchaseResult, Storefront, SubscriptionStatus, Transaction,
        Verification,
    },
    options::PurchaseOptions,
};

pub struct UnsupportedBackend;

fn unavailable<T>() -> BackendFuture<'static, T> {
    Box::pin(async { Err(StoreKitError::new(ErrorKind::NotAvailable)) })
}

impl Backend for UnsupportedBackend {
    fn available(&self) -> bool {
        false
    }

    fn can_make_payments(&self) -> bool {
        false
    }

    fn device_verification_id(&self) -> Option<String> {
        None
    }

    fn products<'a>(&'a self, _ids: &'a [String]) -> BackendFuture<'a, Vec<Product>> {
        unavailable()
    }

    fn purchase<'a>(
        &'a self,
        _product_id: &'a str,
        _options: &'a PurchaseOptions,
    ) -> BackendFuture<'a, PurchaseResult> {
        unavailable()
    }

    fn finish<'a>(&'a self, _transaction_id: &'a str) -> BackendFuture<'a, ()> {
        unavailable()
    }

    fn current_entitlements(&self) -> BackendFuture<'_, Vec<Verification<Transaction>>> {
        unavailable()
    }

    fn all(&self) -> BackendFuture<'_, Vec<Verification<Transaction>>> {
        unavailable()
    }

    fn unfinished(&self) -> BackendFuture<'_, Vec<Verification<Transaction>>> {
        unavailable()
    }

    fn latest<'a>(
        &'a self,
        _product_id: &'a str,
    ) -> BackendFuture<'a, Option<Verification<Transaction>>> {
        unavailable()
    }

    fn subscription_status<'a>(
        &'a self,
        _group_id: &'a str,
    ) -> BackendFuture<'a, Vec<SubscriptionStatus>> {
        unavailable()
    }

    fn sync(&self) -> BackendFuture<'_, ()> {
        unavailable()
    }

    fn storefront(&self) -> BackendFuture<'_, Storefront> {
        unavailable()
    }

    fn app_transaction<'a>(
        &'a self,
        _refresh: bool,
    ) -> BackendFuture<'a, Verification<AppTransaction>> {
        unavailable()
    }

    fn on_transaction_update(&self, _observer: UpdateObserver) -> Box<dyn FnOnce() + Send> {
        Box::new(|| {})
    }
}

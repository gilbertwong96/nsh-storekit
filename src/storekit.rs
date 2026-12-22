//! The typed facade over a [`Backend`].

use std::{collections::HashMap, sync::Arc};

use crate::{
    backend::{Backend, UpdateObserver},
    error::{ErrorKind, StoreKitError},
    events::UpdateSubscription,
    model::{
        AppTransaction, Product, PurchaseResult, Storefront, SubscriptionStatus, Transaction,
        TransactionUpdate, Verification,
    },
    options::PurchaseOptions,
};

#[derive(Clone)]
pub struct StoreKit {
    backend: Arc<dyn Backend>,
}

impl Default for StoreKit {
    fn default() -> Self {
        Self::new()
    }
}

impl StoreKit {
    pub fn new() -> Self {
        Self::with_backend(crate::platform::default_backend())
    }

    pub fn with_backend(backend: Arc<dyn Backend>) -> Self {
        Self { backend }
    }

    pub fn available(&self) -> bool {
        self.backend.available()
    }

    pub fn can_make_payments(&self) -> bool {
        self.backend.can_make_payments()
    }

    pub fn device_verification_id(&self) -> Option<String> {
        self.backend.device_verification_id()
    }

    pub async fn products(&self, ids: &[String]) -> Result<Vec<Product>, StoreKitError> {
        if ids.is_empty() || ids.iter().any(|id| id.trim().is_empty()) {
            return Err(invalid(
                "products: ids must be a non-empty list of non-empty ids",
            ));
        }
        let found = self.backend.products(ids).await?;
        Ok(normalize_products(ids, found))
    }

    pub async fn purchase(
        &self,
        product_id: &str,
        options: PurchaseOptions,
    ) -> Result<PurchaseResult, StoreKitError> {
        if product_id.trim().is_empty() {
            return Err(invalid("purchase: productId must not be empty"));
        }
        validate_options(&options)?;
        self.backend.purchase(product_id, &options).await
    }

    pub async fn finish(&self, transaction_id: &str) -> Result<(), StoreKitError> {
        if transaction_id.is_empty() || !transaction_id.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(invalid(
                "finish: transactionId must be a non-empty decimal transaction id",
            ));
        }
        self.backend.finish(transaction_id).await
    }

    pub async fn current_entitlements(
        &self,
    ) -> Result<Vec<Verification<Transaction>>, StoreKitError> {
        self.backend.current_entitlements().await
    }

    pub async fn all(&self) -> Result<Vec<Verification<Transaction>>, StoreKitError> {
        self.backend.all().await
    }

    pub async fn unfinished(&self) -> Result<Vec<Verification<Transaction>>, StoreKitError> {
        self.backend.unfinished().await
    }

    pub async fn latest(
        &self,
        product_id: &str,
    ) -> Result<Option<Verification<Transaction>>, StoreKitError> {
        if product_id.trim().is_empty() {
            return Err(invalid("latest: productId must not be empty"));
        }
        self.backend.latest(product_id).await
    }

    pub async fn subscription_status(
        &self,
        group_id: &str,
    ) -> Result<Vec<SubscriptionStatus>, StoreKitError> {
        if group_id.trim().is_empty() {
            return Err(invalid("subscriptionStatus: groupId must not be empty"));
        }
        self.backend.subscription_status(group_id).await
    }

    pub async fn sync(&self) -> Result<(), StoreKitError> {
        self.backend.sync().await
    }

    pub async fn storefront(&self) -> Result<Storefront, StoreKitError> {
        self.backend.storefront().await
    }

    pub async fn app_transaction(
        &self,
        refresh: bool,
    ) -> Result<Verification<AppTransaction>, StoreKitError> {
        self.backend.app_transaction(refresh).await
    }

    pub fn on_transaction_update(
        &self,
        observer: impl Fn(&TransactionUpdate) + Send + Sync + 'static,
    ) -> UpdateSubscription {
        let wrapped: UpdateObserver = Arc::new(move |update| observer(&update));
        UpdateSubscription::new(self.backend.on_transaction_update(wrapped))
    }
}

fn invalid(message: &str) -> StoreKitError {
    StoreKitError::new(ErrorKind::InvalidArgument).with_message(message)
}

fn validate_options(options: &PurchaseOptions) -> Result<(), StoreKitError> {
    if options.quantity == Some(0) {
        return Err(invalid("purchase: quantity must be at least 1"));
    }
    if let Some(token) = &options.app_account_token
        && !is_uuid(token)
    {
        return Err(invalid("purchase: appAccountToken must be a UUID"));
    }
    if let Some(offer) = &options.promotional_offer
        && (offer.offer_id.trim().is_empty() || offer.compact_jws.trim().is_empty())
    {
        return Err(invalid(
            "purchase: promotionalOffer needs a non-empty offerId and compactJws",
        ));
    }
    if let Some(offer_id) = &options.win_back_offer_id
        && offer_id.trim().is_empty()
    {
        return Err(invalid("purchase: winBackOfferId must not be empty"));
    }
    Ok(())
}

fn is_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (index, byte) in bytes.iter().enumerate() {
        let dash = matches!(index, 8 | 13 | 18 | 23);
        if dash {
            if *byte != b'-' {
                return false;
            }
        } else if !byte.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

pub(crate) fn normalize_products(requested: &[String], found: Vec<Product>) -> Vec<Product> {
    let mut by_id: HashMap<String, Product> = found
        .into_iter()
        .map(|product| (product.id.clone(), product))
        .collect();
    let mut seen = std::collections::HashSet::new();
    let mut result = Vec::new();
    for id in requested {
        if !seen.insert(id.as_str()) {
            continue;
        }
        if let Some(product) = by_id.remove(id) {
            result.push(product);
        }
    }
    result
}

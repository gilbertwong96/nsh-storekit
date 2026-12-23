//! A scriptable backend for tests and embedding without a store.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use tokio::sync::oneshot;

use crate::{
    backend::{Backend, BackendFuture, UpdateObserver},
    error::{ErrorKind, StoreKitError},
    events::UpdateSinks,
    model::{
        AppTransaction, Product, PurchaseResult, Storefront, SubscriptionStatus, Transaction,
        TransactionUpdate, Verification,
    },
    options::PurchaseOptions,
};

#[derive(Clone)]
pub struct FakeBackend {
    state: Arc<FakeState>,
}

impl Default for FakeBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeBackend {
    pub fn new() -> Self {
        Self {
            state: Arc::new(FakeState {
                available: AtomicBool::new(true),
                can_make_payments: AtomicBool::new(true),
                device_verification_id: Mutex::new(None),
                products: RwLock::new(Vec::new()),
                entitlements: RwLock::new(Vec::new()),
                all: RwLock::new(Vec::new()),
                unfinished: RwLock::new(Vec::new()),
                latest: RwLock::new(HashMap::new()),
                subscription_status: RwLock::new(HashMap::new()),
                storefront: RwLock::new(Storefront {
                    country_code: "US".into(),
                    id: "us".into(),
                    currency_code: Some("USD".into()),
                }),
                app_transaction: RwLock::new(None),
                next_purchase: Mutex::new(None),
                held_receivers: Mutex::new(VecDeque::new()),
                purchase_running: AtomicBool::new(false),
                finished: Mutex::new(HashSet::new()),
                products_calls: AtomicUsize::new(0),
                purchase_calls: AtomicUsize::new(0),
                sinks: UpdateSinks::new(),
            }),
        }
    }

    pub fn set_available(&self, value: bool) {
        self.state.available.store(value, Ordering::SeqCst);
    }

    pub fn set_can_make_payments(&self, value: bool) {
        self.state.can_make_payments.store(value, Ordering::SeqCst);
    }

    pub fn set_device_verification_id(&self, value: Option<String>) {
        *self
            .state
            .device_verification_id
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = value;
    }

    pub fn set_products(&self, products: Vec<Product>) {
        *self
            .state
            .products
            .write()
            .unwrap_or_else(|e| e.into_inner()) = products;
    }

    pub fn set_entitlements(&self, items: Vec<Verification<Transaction>>) {
        *self
            .state
            .entitlements
            .write()
            .unwrap_or_else(|e| e.into_inner()) = items;
    }

    pub fn set_all(&self, items: Vec<Verification<Transaction>>) {
        *self.state.all.write().unwrap_or_else(|e| e.into_inner()) = items;
    }

    pub fn set_unfinished(&self, items: Vec<Verification<Transaction>>) {
        *self
            .state
            .unfinished
            .write()
            .unwrap_or_else(|e| e.into_inner()) = items;
    }

    pub fn set_latest(&self, product_id: &str, item: Option<Verification<Transaction>>) {
        self.state
            .latest
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(product_id.into(), item);
    }

    pub fn set_subscription_status(&self, group_id: &str, items: Vec<SubscriptionStatus>) {
        self.state
            .subscription_status
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(group_id.into(), items);
    }

    pub fn set_storefront(&self, storefront: Storefront) {
        *self
            .state
            .storefront
            .write()
            .unwrap_or_else(|e| e.into_inner()) = storefront;
    }

    pub fn set_app_transaction(&self, value: Verification<AppTransaction>) {
        *self
            .state
            .app_transaction
            .write()
            .unwrap_or_else(|e| e.into_inner()) = Some(value);
    }

    pub fn set_next_purchase(&self, result: Result<PurchaseResult, StoreKitError>) {
        *self
            .state
            .next_purchase
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(result);
    }

    pub fn hold_next_purchase(&self) -> HeldPurchase {
        let (sender, receiver) = oneshot::channel();
        self.state
            .held_receivers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push_back(receiver);
        HeldPurchase {
            state: self.state.clone(),
            sender: Some(sender),
        }
    }

    pub fn emit_transaction_update(&self, update: TransactionUpdate) {
        self.state.sinks.emit(update);
    }

    pub fn products_calls(&self) -> usize {
        self.state.products_calls.load(Ordering::SeqCst)
    }

    pub fn purchase_calls(&self) -> usize {
        self.state.purchase_calls.load(Ordering::SeqCst)
    }
}

pub struct HeldPurchase {
    state: Arc<FakeState>,
    sender: Option<oneshot::Sender<Result<PurchaseResult, StoreKitError>>>,
}

impl HeldPurchase {
    pub fn answer(mut self, result: Result<PurchaseResult, StoreKitError>) {
        if let Some(sender) = self.sender.take() {
            let _ = sender.send(result);
        }
        self.state.purchase_running.store(false, Ordering::SeqCst);
    }
}

impl Drop for HeldPurchase {
    fn drop(&mut self) {
        if let Some(sender) = self.sender.take() {
            let _ = sender.send(Err(StoreKitError::new(ErrorKind::Cancelled)));
        }
        self.state.purchase_running.store(false, Ordering::SeqCst);
    }
}

struct FakeState {
    available: AtomicBool,
    can_make_payments: AtomicBool,
    device_verification_id: Mutex<Option<String>>,
    products: RwLock<Vec<Product>>,
    entitlements: RwLock<Vec<Verification<Transaction>>>,
    all: RwLock<Vec<Verification<Transaction>>>,
    unfinished: RwLock<Vec<Verification<Transaction>>>,
    latest: RwLock<HashMap<String, Option<Verification<Transaction>>>>,
    subscription_status: RwLock<HashMap<String, Vec<SubscriptionStatus>>>,
    storefront: RwLock<Storefront>,
    app_transaction: RwLock<Option<Verification<AppTransaction>>>,
    next_purchase: Mutex<Option<Result<PurchaseResult, StoreKitError>>>,
    held_receivers: Mutex<VecDeque<oneshot::Receiver<Result<PurchaseResult, StoreKitError>>>>,
    purchase_running: AtomicBool,
    finished: Mutex<HashSet<String>>,
    products_calls: AtomicUsize,
    purchase_calls: AtomicUsize,
    sinks: UpdateSinks,
}

fn check_available(state: &FakeState) -> Result<(), StoreKitError> {
    if state.available.load(Ordering::SeqCst) {
        Ok(())
    } else {
        Err(StoreKitError::new(ErrorKind::NotAvailable))
    }
}

fn fake_transaction(id: String, product: &Product) -> Transaction {
    Transaction {
        id: id.clone(),
        original_id: id,
        web_order_line_item_id: None,
        product_id: product.id.clone(),
        subscription_group_id: product
            .subscription
            .as_ref()
            .map(|info| info.subscription_group_id.clone()),
        app_bundle_id: "dev.nsh.storekit.test".into(),
        product_type: product.r#type.clone(),
        purchase_date_ms: 1_700_000_000_000,
        original_purchase_date_ms: 1_700_000_000_000,
        expiration_date_ms: None,
        revocation_date_ms: None,
        revocation_reason: None,
        is_upgraded: false,
        purchased_quantity: 1,
        ownership_type: "purchased".into(),
        transaction_reason: Some("purchase".into()),
        offer: None,
        app_account_token: None,
        storefront: Some("US".into()),
        price: Some(product.price.clone()),
        currency_code: product.currency_code.clone(),
        environment: Some("Sandbox".into()),
        signed_date_ms: None,
    }
}

impl Backend for FakeBackend {
    fn available(&self) -> bool {
        self.state.available.load(Ordering::SeqCst)
    }

    fn can_make_payments(&self) -> bool {
        self.state.can_make_payments.load(Ordering::SeqCst)
    }

    fn device_verification_id(&self) -> Option<String> {
        self.state
            .device_verification_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn products<'a>(&'a self, ids: &'a [String]) -> BackendFuture<'a, Vec<Product>> {
        Box::pin(async move {
            check_available(&self.state)?;
            self.state.products_calls.fetch_add(1, Ordering::SeqCst);
            let products = self
                .state
                .products
                .read()
                .unwrap_or_else(|e| e.into_inner());
            Ok(products
                .iter()
                .filter(|product| ids.iter().any(|id| id == &product.id))
                .cloned()
                .collect())
        })
    }

    fn purchase<'a>(
        &'a self,
        product_id: &'a str,
        _options: &'a PurchaseOptions,
    ) -> BackendFuture<'a, PurchaseResult> {
        Box::pin(async move {
            check_available(&self.state)?;
            if self
                .state
                .purchase_running
                .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                .is_err()
            {
                return Err(StoreKitError::new(ErrorKind::PurchaseInProgress));
            }
            self.state.purchase_calls.fetch_add(1, Ordering::SeqCst);

            if let Some(scripted) = self
                .state
                .next_purchase
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take()
            {
                self.state.purchase_running.store(false, Ordering::SeqCst);
                return scripted;
            }

            let receiver = self
                .state
                .held_receivers
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .pop_front();
            if let Some(receiver) = receiver {
                let result = match receiver.await {
                    Ok(result) => result,
                    Err(_) => Err(StoreKitError::new(ErrorKind::Cancelled)),
                };
                self.state.purchase_running.store(false, Ordering::SeqCst);
                return result;
            }

            let product = self
                .state
                .products
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .find(|product| product.id == product_id)
                .cloned();
            let result = match product {
                Some(product) => {
                    let id = (1000 + self.state.purchase_calls.load(Ordering::SeqCst)).to_string();
                    let verification = Verification {
                        payload: fake_transaction(id.clone(), &product),
                        verified: true,
                        jws: format!("fake-jws-{id}"),
                        signed_date_ms: None,
                        error: None,
                    };
                    self.state
                        .unfinished
                        .write()
                        .unwrap_or_else(|e| e.into_inner())
                        .push(verification.clone());
                    self.state
                        .all
                        .write()
                        .unwrap_or_else(|e| e.into_inner())
                        .push(verification.clone());
                    Ok(PurchaseResult::Purchased(verification))
                }
                None => Err(StoreKitError::new(ErrorKind::ProductNotFound)),
            };
            self.state.purchase_running.store(false, Ordering::SeqCst);
            result
        })
    }

    fn finish<'a>(&'a self, transaction_id: &'a str) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            check_available(&self.state)?;
            if self
                .state
                .finished
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .contains(transaction_id)
            {
                return Ok(());
            }
            let mut unfinished = self
                .state
                .unfinished
                .write()
                .unwrap_or_else(|e| e.into_inner());
            if let Some(index) = unfinished
                .iter()
                .position(|item| item.payload.id == transaction_id)
            {
                unfinished.remove(index);
                drop(unfinished);
                self.state
                    .finished
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(transaction_id.to_owned());
                return Ok(());
            }
            drop(unfinished);
            let known = self
                .state
                .all
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .any(|item| item.payload.id == transaction_id)
                || self
                    .state
                    .entitlements
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .iter()
                    .any(|item| item.payload.id == transaction_id);
            if known {
                self.state
                    .finished
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(transaction_id.to_owned());
                Ok(())
            } else {
                Err(StoreKitError::new(ErrorKind::TransactionNotFound))
            }
        })
    }

    fn current_entitlements(&self) -> BackendFuture<'_, Vec<Verification<Transaction>>> {
        Box::pin(async move {
            check_available(&self.state)?;
            Ok(self
                .state
                .entitlements
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .clone())
        })
    }

    fn all(&self) -> BackendFuture<'_, Vec<Verification<Transaction>>> {
        Box::pin(async move {
            check_available(&self.state)?;
            Ok(self
                .state
                .all
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .clone())
        })
    }

    fn unfinished(&self) -> BackendFuture<'_, Vec<Verification<Transaction>>> {
        Box::pin(async move {
            check_available(&self.state)?;
            Ok(self
                .state
                .unfinished
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .clone())
        })
    }

    fn latest<'a>(
        &'a self,
        product_id: &'a str,
    ) -> BackendFuture<'a, Option<Verification<Transaction>>> {
        Box::pin(async move {
            check_available(&self.state)?;
            Ok(self
                .state
                .latest
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .get(product_id)
                .cloned()
                .flatten())
        })
    }

    fn subscription_status<'a>(
        &'a self,
        group_id: &'a str,
    ) -> BackendFuture<'a, Vec<SubscriptionStatus>> {
        Box::pin(async move {
            check_available(&self.state)?;
            Ok(self
                .state
                .subscription_status
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .get(group_id)
                .cloned()
                .unwrap_or_default())
        })
    }

    fn sync(&self) -> BackendFuture<'_, ()> {
        Box::pin(async move { check_available(&self.state) })
    }

    fn storefront(&self) -> BackendFuture<'_, Storefront> {
        Box::pin(async move {
            check_available(&self.state)?;
            Ok(self
                .state
                .storefront
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .clone())
        })
    }

    fn app_transaction<'a>(
        &'a self,
        _refresh: bool,
    ) -> BackendFuture<'a, Verification<AppTransaction>> {
        Box::pin(async move {
            check_available(&self.state)?;
            self.state
                .app_transaction
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
                .ok_or_else(|| {
                    StoreKitError::new(ErrorKind::Backend)
                        .with_message("no app transaction configured")
                })
        })
    }

    fn on_transaction_update(&self, observer: UpdateObserver) -> Box<dyn FnOnce() + Send> {
        self.state.sinks.add(observer)
    }
}

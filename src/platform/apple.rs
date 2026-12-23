//! The Swift StoreKit 2 backend: C ABI calls through the static Swift library
//! built by `build.rs`.

use std::{
    ffi::{CStr, CString, c_char, c_void},
    sync::{
        LazyLock, Once,
        atomic::{AtomicBool, Ordering},
    },
};

use serde::de::DeserializeOwned;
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

type Callback = extern "C" fn(*mut c_void, i32, *const c_char);
type EventCallback = extern "C" fn(*const c_char);

unsafe extern "C" {
    fn nsh_storekit_available() -> i32;
    fn nsh_storekit_can_make_payments() -> i32;
    fn nsh_storekit_device_verification_id() -> *mut c_char;
    fn nsh_storekit_free_string(pointer: *mut c_char);
    fn nsh_storekit_call(
        method: *const c_char,
        request: *const c_char,
        callback: Callback,
        context: *mut c_void,
    );
    fn nsh_storekit_start_updates(callback: EventCallback);
}

struct CallContext {
    tx: oneshot::Sender<Result<String, StoreKitError>>,
    clear_purchase_gate: bool,
}

static PURCHASE_RUNNING: AtomicBool = AtomicBool::new(false);
static APPLE_SINKS: LazyLock<UpdateSinks> = LazyLock::new(UpdateSinks::new);
static STARTED: Once = Once::new();

/// The Swift StoreKit 2 backend. One process-wide purchase gate and one
/// process-wide update sink serve every facade and JS VM.
pub(crate) struct AppleBackend;

impl Backend for AppleBackend {
    fn available(&self) -> bool {
        unsafe { nsh_storekit_available() != 0 }
    }

    fn can_make_payments(&self) -> bool {
        unsafe { nsh_storekit_can_make_payments() != 0 }
    }

    fn device_verification_id(&self) -> Option<String> {
        let pointer = unsafe { nsh_storekit_device_verification_id() };
        if pointer.is_null() {
            return None;
        }
        let value = unsafe { CStr::from_ptr(pointer) }
            .to_str()
            .ok()
            .map(str::to_owned);
        unsafe { nsh_storekit_free_string(pointer) };
        value
    }

    fn products<'a>(&'a self, ids: &'a [String]) -> BackendFuture<'a, Vec<Product>> {
        Box::pin(async move {
            let request = json(&serde_json::json!({ "ids": ids }))?;
            let json = rpc("products", request, false).await?;
            let response: ProductsResponse = parse(&json)?;
            Ok(response.products)
        })
    }

    fn purchase<'a>(
        &'a self,
        product_id: &'a str,
        options: &'a PurchaseOptions,
    ) -> BackendFuture<'a, PurchaseResult> {
        if PURCHASE_RUNNING
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Box::pin(async { Err(StoreKitError::new(ErrorKind::PurchaseInProgress)) });
        }
        let request = match serde_json::to_string(
            &serde_json::json!({ "productId": product_id, "options": options }),
        ) {
            Ok(request) => request,
            Err(error) => {
                PURCHASE_RUNNING.store(false, Ordering::SeqCst);
                return Box::pin(async move {
                    Err(StoreKitError::new(ErrorKind::Backend)
                        .with_message(format!("purchase request encoding failed: {error}")))
                });
            }
        };
        Box::pin(async move {
            let json = rpc("purchase", request, true).await?;
            parse(&json)
        })
    }

    fn finish<'a>(&'a self, transaction_id: &'a str) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let request = json(&serde_json::json!({ "transactionId": transaction_id }))?;
            rpc("finish", request, false).await?;
            Ok(())
        })
    }

    fn current_entitlements(&self) -> BackendFuture<'_, Vec<Verification<Transaction>>> {
        transactions("currentEntitlements")
    }

    fn all(&self) -> BackendFuture<'_, Vec<Verification<Transaction>>> {
        transactions("all")
    }

    fn unfinished(&self) -> BackendFuture<'_, Vec<Verification<Transaction>>> {
        transactions("unfinished")
    }

    fn latest<'a>(
        &'a self,
        product_id: &'a str,
    ) -> BackendFuture<'a, Option<Verification<Transaction>>> {
        Box::pin(async move {
            let request = json(&serde_json::json!({ "productId": product_id }))?;
            let json = rpc("latest", request, false).await?;
            let response: LatestResponse = parse(&json)?;
            Ok(response.transaction)
        })
    }

    fn subscription_status<'a>(
        &'a self,
        group_id: &'a str,
    ) -> BackendFuture<'a, Vec<SubscriptionStatus>> {
        Box::pin(async move {
            let request = json(&serde_json::json!({ "groupId": group_id }))?;
            let json = rpc("subscriptionStatus", request, false).await?;
            let response: SubscriptionStatusResponse = parse(&json)?;
            Ok(response.statuses)
        })
    }

    fn sync(&self) -> BackendFuture<'_, ()> {
        Box::pin(async move {
            rpc("sync", "{}".to_owned(), false).await?;
            Ok(())
        })
    }

    fn storefront(&self) -> BackendFuture<'_, Storefront> {
        Box::pin(async move {
            let json = rpc("storefront", "{}".to_owned(), false).await?;
            parse(&json)
        })
    }

    fn app_transaction<'a>(
        &'a self,
        refresh: bool,
    ) -> BackendFuture<'a, Verification<AppTransaction>> {
        Box::pin(async move {
            let request = json(&serde_json::json!({ "refresh": refresh }))?;
            let json = rpc("appTransaction", request, false).await?;
            parse(&json)
        })
    }

    fn on_transaction_update(&self, observer: UpdateObserver) -> Box<dyn FnOnce() + Send> {
        APPLE_SINKS.add(observer)
    }
}

/// Starts Swift's `Transaction.updates` listener once. The native module calls
/// this from its `#[native_module]` entry before the app launches.
pub(crate) fn start_update_events() -> Result<(), StoreKitError> {
    STARTED.call_once(|| unsafe { nsh_storekit_start_updates(on_event) });
    Ok(())
}

fn transactions(method: &'static str) -> BackendFuture<'static, Vec<Verification<Transaction>>> {
    Box::pin(async move {
        let json = rpc(method, "{}".to_owned(), false).await?;
        let response: TransactionsResponse = parse(&json)?;
        Ok(response.transactions)
    })
}

#[derive(serde::Deserialize)]
struct ProductsResponse {
    products: Vec<Product>,
}

#[derive(serde::Deserialize)]
struct TransactionsResponse {
    transactions: Vec<Verification<Transaction>>,
}

#[derive(serde::Deserialize)]
struct LatestResponse {
    #[serde(default)]
    transaction: Option<Verification<Transaction>>,
}

#[derive(serde::Deserialize)]
struct SubscriptionStatusResponse {
    statuses: Vec<SubscriptionStatus>,
}

fn json<T: serde::Serialize>(value: &T) -> Result<String, StoreKitError> {
    serde_json::to_string(value).map_err(|error| {
        StoreKitError::new(ErrorKind::Backend)
            .with_message(format!("request encoding failed: {error}"))
    })
}

fn parse<T: DeserializeOwned>(json: &str) -> Result<T, StoreKitError> {
    serde_json::from_str(json).map_err(|error| {
        StoreKitError::new(ErrorKind::Backend)
            .with_message(format!("invalid response from StoreKit bridge: {error}"))
    })
}

async fn rpc(
    method: &str,
    request_json: String,
    clear_purchase_gate: bool,
) -> Result<String, StoreKitError> {
    let release = || {
        if clear_purchase_gate {
            PURCHASE_RUNNING.store(false, Ordering::SeqCst);
        }
    };
    let method = match CString::new(method) {
        Ok(value) => value,
        Err(_) => {
            release();
            return Err(StoreKitError::new(ErrorKind::InvalidArgument)
                .with_message("method contains a NUL byte"));
        }
    };
    let request = match CString::new(request_json) {
        Ok(value) => value,
        Err(_) => {
            release();
            return Err(StoreKitError::new(ErrorKind::InvalidArgument)
                .with_message("request contains a NUL byte"));
        }
    };
    let (tx, rx) = oneshot::channel();
    let context = Box::into_raw(Box::new(CallContext {
        tx,
        clear_purchase_gate,
    }));
    unsafe {
        nsh_storekit_call(method.as_ptr(), request.as_ptr(), on_call, context.cast());
    }
    match rx.await {
        Ok(result) => result,
        Err(_) => Err(StoreKitError::new(ErrorKind::Backend)
            .with_message("the StoreKit bridge closed without a reply")),
    }
}

extern "C" fn on_call(context: *mut c_void, ok: i32, payload: *const c_char) {
    if context.is_null() {
        return;
    }
    // SAFETY: `rpc` passes the pointer `Box::into_raw` made, and Swift calls
    // each callback once. Rebuilding the Box reclaims it on every outcome.
    let CallContext {
        tx,
        clear_purchase_gate,
    } = unsafe { *Box::from_raw(context.cast::<CallContext>()) };
    if clear_purchase_gate {
        PURCHASE_RUNNING.store(false, Ordering::SeqCst);
    }
    let json = if payload.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(payload) }
            .to_string_lossy()
            .into_owned()
    };
    let result = if ok != 0 {
        Ok(json)
    } else {
        Err(crate::error::from_swift_error_envelope(&json))
    };
    let _ = tx.send(result);
}

extern "C" fn on_event(payload: *const c_char) {
    if payload.is_null() {
        return;
    }
    let json = unsafe { CStr::from_ptr(payload) }.to_string_lossy();
    match serde_json::from_str::<TransactionUpdate>(&json) {
        Ok(update) => APPLE_SINKS.emit(update),
        Err(error) => log::warn!("nsh-storekit: dropped an invalid transaction update: {error}"),
    }
}

#[cfg(target_os = "ios")]
pub(crate) async fn begin_refund_request(transaction_id: &str) -> Result<String, StoreKitError> {
    let request = json(&serde_json::json!({ "transactionId": transaction_id }))?;
    let json = rpc("refundRequest", request, false).await?;
    parse::<String>(&json)
}

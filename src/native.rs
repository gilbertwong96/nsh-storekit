//! The JS bridge module `nsh-storekit/native`: JSON RPC over the typed facade
//! and a bounded update hub for `Transaction.updates`.

use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    rc::{Rc, Weak},
    sync::{LazyLock, Mutex, Once, OnceLock},
    task::Poll,
};

use nsh_core::{element::Local, prelude::*};
use serde::Deserialize;
use tokio::sync::mpsc;

use crate::{
    error::{ErrorKind, StoreKitError},
    events::UpdateSubscription,
    model::TransactionUpdate,
    options::PurchaseOptions,
    storekit::StoreKit,
};

const MAX_PENDING: usize = 64;

static STORE: OnceLock<StoreKit> = OnceLock::new();
static STARTED: Once = Once::new();
static UPDATE_SUBSCRIPTION: Mutex<Option<UpdateSubscription>> = Mutex::new(None);
static HUB: LazyLock<UpdateHub> = LazyLock::new(UpdateHub::new);

fn store() -> &'static StoreKit {
    STORE.get_or_init(StoreKit::new)
}

pub(crate) fn start() {
    STARTED.call_once(|| {
        let store = store();
        let subscription = store.on_transaction_update(|update| HUB.deliver(update.clone()));
        *UPDATE_SUBSCRIPTION
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some(subscription);
        if let Err(error) = crate::platform::start_update_events() {
            log::warn!(
                "nsh-storekit: could not start transaction updates: {}",
                error.message()
            );
        }
    });
}

/// StoreKit JSON RPC for the TSX wrapper.
#[module]
pub struct NativeStoreKit;

#[module]
impl NativeStoreKit {
    /// Whether StoreKit is available on this target.
    pub fn available() -> bool {
        store().available()
    }

    /// Whether the device and account may make payments.
    pub fn can_make_payments() -> bool {
        store().can_make_payments()
    }

    /// `AppStore.deviceVerificationID` as a UUID string, when the system gives one.
    pub fn device_verification_id() -> Option<String> {
        store().device_verification_id()
    }

    /// Runs one StoreKit JSON RPC method and resolves with its JSON result.
    pub async fn call(method: String, payload_json: String) -> Result<String, JsError> {
        dispatch(store(), &method, &payload_json)
            .await
            .map_err(StoreKitError::into_js)
    }

    /// Listens for `Transaction.updates`; the callback receives JSON of a `TransactionUpdate`.
    /// Returns a function that stops listening.
    pub fn on_transaction_update(
        listener: Callback<String>,
        sys: System,
        cx: CallCx<'_>,
    ) -> Result<Stop, JsError> {
        let listeners = sys.locals.get::<Listeners>();
        let id = listeners.next.get();
        listeners.next.set(id.wrapping_add(1));
        let first = listeners.list.borrow().is_empty();
        listeners.list.borrow_mut().push((id, listener));
        if first {
            subscribe(&listeners, &cx);
        }
        let weak = Rc::downgrade(&listeners);
        Ok(Stop::new(move || {
            if let Some(listeners) = weak.upgrade() {
                remove_listener(&listeners, id);
            }
        }))
    }
}

#[derive(Deserialize)]
struct IdsRequest {
    ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PurchaseRequest {
    product_id: String,
    #[serde(default)]
    options: Option<PurchaseOptions>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TransactionIdRequest {
    transaction_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProductIdRequest {
    product_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GroupIdRequest {
    group_id: String,
}

#[derive(Deserialize)]
struct AppTransactionRequest {
    #[serde(default)]
    refresh: Option<bool>,
}

fn invalid(method: &str, message: impl AsRef<str>) -> StoreKitError {
    StoreKitError::new(ErrorKind::InvalidArgument)
        .with_message(format!("{method}: {}", message.as_ref()))
}

fn parse_payload<T: serde::de::DeserializeOwned>(
    method: &str,
    payload_json: &str,
) -> Result<T, StoreKitError> {
    let trimmed = payload_json.trim();
    let body = if trimmed.is_empty() { "{}" } else { trimmed };
    serde_json::from_str(body).map_err(|error| invalid(method, format!("invalid payload: {error}")))
}

fn encode<T: serde::Serialize>(method: &str, value: &T) -> Result<String, StoreKitError> {
    serde_json::to_string(value).map_err(|error| {
        StoreKitError::new(ErrorKind::Backend)
            .with_message(format!("{method}: response encoding failed: {error}"))
    })
}

pub(crate) async fn dispatch(
    store: &StoreKit,
    method: &str,
    payload_json: &str,
) -> Result<String, StoreKitError> {
    match method {
        "products" => {
            let request: IdsRequest = parse_payload(method, payload_json)?;
            let products = store.products(&request.ids).await?;
            encode(method, &serde_json::json!({ "products": products }))
        }
        "purchase" => {
            let request: PurchaseRequest = parse_payload(method, payload_json)?;
            let result = store
                .purchase(&request.product_id, request.options.unwrap_or_default())
                .await?;
            encode(method, &result)
        }
        "finish" => {
            let request: TransactionIdRequest = parse_payload(method, payload_json)?;
            store.finish(&request.transaction_id).await?;
            Ok("null".to_owned())
        }
        "currentEntitlements" => {
            let transactions = store.current_entitlements().await?;
            encode(method, &serde_json::json!({ "transactions": transactions }))
        }
        "all" => {
            let transactions = store.all().await?;
            encode(method, &serde_json::json!({ "transactions": transactions }))
        }
        "unfinished" => {
            let transactions = store.unfinished().await?;
            encode(method, &serde_json::json!({ "transactions": transactions }))
        }
        "latest" => {
            let request: ProductIdRequest = parse_payload(method, payload_json)?;
            let transaction = store.latest(&request.product_id).await?;
            encode(method, &serde_json::json!({ "transaction": transaction }))
        }
        "subscriptionStatus" => {
            let request: GroupIdRequest = parse_payload(method, payload_json)?;
            let statuses = store.subscription_status(&request.group_id).await?;
            encode(method, &serde_json::json!({ "statuses": statuses }))
        }
        "sync" => {
            store.sync().await?;
            Ok("null".to_owned())
        }
        "storefront" => {
            let storefront = store.storefront().await?;
            encode(method, &storefront)
        }
        "appTransaction" => {
            let request: AppTransactionRequest = parse_payload(method, payload_json)?;
            let value = store
                .app_transaction(request.refresh.unwrap_or(false))
                .await?;
            encode(method, &value)
        }
        "refundRequest" => {
            let request: TransactionIdRequest = parse_payload(method, payload_json)?;
            let status = crate::platform::begin_refund_request(&request.transaction_id).await?;
            encode(method, &status)
        }
        other => Err(invalid(other, "unknown method")),
    }
}

// --- update hub -------------------------------------------------------------

struct Subscriber {
    id: u64,
    sender: mpsc::UnboundedSender<TransactionUpdate>,
}

struct HubState {
    next: u64,
    subscribers: Vec<Subscriber>,
    pending: VecDeque<TransactionUpdate>,
}

pub(crate) struct UpdateHub {
    state: Mutex<HubState>,
}

impl UpdateHub {
    pub(crate) fn new() -> Self {
        Self {
            state: Mutex::new(HubState {
                next: 1,
                subscribers: Vec::new(),
                pending: VecDeque::new(),
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HubState> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn deliver(&self, update: TransactionUpdate) {
        let mut state = self.lock();
        state
            .subscribers
            .retain(|subscriber| !subscriber.sender.is_closed());
        if state.subscribers.is_empty() {
            if state.pending.len() >= MAX_PENDING {
                state.pending.pop_front();
                log::warn!("nsh-storekit: dropping an old buffered transaction update");
            }
            state.pending.push_back(update);
            return;
        }
        state
            .subscribers
            .retain(|subscriber| subscriber.sender.send(update.clone()).is_ok());
    }

    fn subscribe(&self) -> (u64, mpsc::UnboundedReceiver<TransactionUpdate>) {
        let (sender, receiver) = mpsc::unbounded_channel();
        let mut state = self.lock();
        let id = state.next;
        state.next = state.next.wrapping_add(1);
        if state.subscribers.is_empty() && !state.pending.is_empty() {
            let pending = std::mem::take(&mut state.pending);
            for update in pending {
                let _ = sender.send(update);
            }
        }
        state.subscribers.push(Subscriber { id, sender });
        (id, receiver)
    }

    fn unsubscribe(&self, id: u64) {
        self.lock()
            .subscribers
            .retain(|subscriber| subscriber.id != id);
    }

    fn requeue(&self, updates: impl IntoIterator<Item = TransactionUpdate>) {
        let mut state = self.lock();
        state
            .subscribers
            .retain(|subscriber| !subscriber.sender.is_closed());
        // Updates were fanned out to every live subscriber when they were
        // delivered; once another VM is still subscribed, buffering them again
        // would hand stale duplicates to a later VM.
        if !state.subscribers.is_empty() {
            return;
        }
        state.pending.extend(updates);
        while state.pending.len() > MAX_PENDING {
            state.pending.pop_front();
        }
    }

    #[cfg(test)]
    fn pending_len(&self) -> usize {
        self.lock().pending.len()
    }

    #[cfg(test)]
    fn subscriber_count(&self) -> usize {
        self.lock().subscribers.len()
    }

    #[cfg(test)]
    fn reset(&self) {
        let mut state = self.lock();
        state.subscribers.clear();
        state.pending.clear();
    }
}

// --- per-VM listeners -------------------------------------------------------

type Listener = (u32, Callback<String>);

#[derive(Default)]
struct Listeners {
    list: RefCell<Vec<Listener>>,
    next: Cell<u32>,
    subscriber: Cell<Option<u64>>,
    receiver: RefCell<Option<mpsc::UnboundedReceiver<TransactionUpdate>>>,
}

impl Listeners {
    fn drain_undelivered(&self, updates: &mut Vec<TransactionUpdate>) {
        let Some(mut receiver) = self.receiver.take() else {
            return;
        };
        receiver.close();
        while let Ok(update) = receiver.try_recv() {
            updates.push(update);
        }
    }
}

impl Local for Listeners {
    fn close(&self) {
        self.list.borrow_mut().clear();
        if let Some(id) = self.subscriber.take() {
            HUB.unsubscribe(id);
        }
        let mut updates = Vec::new();
        self.drain_undelivered(&mut updates);
        if !updates.is_empty() {
            HUB.requeue(updates);
        }
    }
}

fn remove_listener(listeners: &Rc<Listeners>, id: u32) {
    let empty = {
        let mut list = listeners.list.borrow_mut();
        list.retain(|(listener_id, _)| *listener_id != id);
        list.is_empty()
    };
    if empty {
        stop_listening(listeners);
    }
}

fn subscribe(listeners: &Rc<Listeners>, cx: &CallCx<'_>) {
    if listeners.subscriber.get().is_some() {
        return;
    }
    let (id, receiver) = HUB.subscribe();
    listeners.subscriber.set(Some(id));
    *listeners.receiver.borrow_mut() = Some(receiver);
    // NSH's public `CallCx` has no listener-task starter (`listen` is
    // crate-private), so the deliver loop is an ordinary task and keeps
    // `Core::async_calls_pending` true while a listener is attached. This is
    // the same workaround nsh-extra/push uses; the task ends when the last
    // listener stops.
    cx.start(deliver(Rc::downgrade(listeners)));
}

fn stop_listening(listeners: &Rc<Listeners>) {
    if let Some(id) = listeners.subscriber.take() {
        HUB.unsubscribe(id);
    }
    let mut updates = Vec::new();
    listeners.drain_undelivered(&mut updates);
    if !updates.is_empty() {
        HUB.requeue(updates);
    }
}

async fn next_update(listeners: &Weak<Listeners>) -> Option<TransactionUpdate> {
    std::future::poll_fn(|cx| {
        let Some(listeners) = listeners.upgrade() else {
            return Poll::Ready(None);
        };
        let mut receiver = listeners.receiver.borrow_mut();
        match receiver.as_mut() {
            Some(receiver) => receiver.poll_recv(cx),
            None => Poll::Ready(None),
        }
    })
    .await
}

async fn deliver(listeners: Weak<Listeners>) {
    while let Some(update) = next_update(&listeners).await {
        let Some(vm) = listeners.upgrade() else {
            return;
        };
        let callbacks: Vec<Callback<String>> = vm
            .list
            .borrow()
            .iter()
            .map(|(_, callback)| callback.clone())
            .collect();
        if callbacks.is_empty() {
            HUB.requeue([update]);
            continue;
        }
        let Ok(json) = serde_json::to_string(&update) else {
            continue;
        };
        for callback in callbacks {
            callback.post(json.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{HUB, Listeners, UpdateHub, deliver, dispatch, remove_listener, stop_listening};
    use crate::{
        FakeBackend, Product, ProductType, StoreKit, Transaction, TransactionUpdate, Verification,
    };
    use nsh_core::element::Local;
    use std::sync::{Arc, Mutex, MutexGuard};

    static GLOBAL_HUB_TEST_LOCK: Mutex<()> = Mutex::new(());

    fn lock_global_hub() -> MutexGuard<'static, ()> {
        let guard = GLOBAL_HUB_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        HUB.reset();
        guard
    }

    fn product(id: &str) -> Product {
        Product {
            id: id.into(),
            r#type: ProductType::NonConsumable,
            display_name: id.into(),
            description: "desc".into(),
            price: "38".into(),
            display_price: "HK$38.00".into(),
            currency_code: None,
            is_family_shareable: false,
            subscription: None,
        }
    }

    fn transaction(id: &str) -> Transaction {
        Transaction {
            id: id.into(),
            original_id: id.into(),
            web_order_line_item_id: None,
            product_id: "pro_unlock".into(),
            subscription_group_id: None,
            app_bundle_id: "dev.test".into(),
            product_type: ProductType::NonConsumable,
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
            storefront: Some("HKG".into()),
            price: Some("38".into()),
            currency_code: None,
            environment: Some("Sandbox".into()),
            signed_date_ms: None,
        }
    }

    fn verified(id: &str) -> Verification<Transaction> {
        Verification {
            payload: transaction(id),
            verified: true,
            jws: format!("jws-{id}"),
            signed_date_ms: None,
            error: None,
        }
    }

    fn update(id: &str) -> TransactionUpdate {
        TransactionUpdate {
            transaction: verified(id),
        }
    }

    #[tokio::test]
    async fn dispatch_returns_documented_json_shapes() {
        let fake = FakeBackend::new();
        fake.set_products(vec![product("pro_unlock")]);
        fake.set_entitlements(vec![verified("300")]);
        fake.set_all(vec![verified("200")]);
        fake.set_unfinished(vec![verified("100")]);
        fake.set_latest("pro_unlock", Some(verified("300")));
        fake.set_storefront(crate::Storefront {
            country_code: "HKG".into(),
            id: "hkg".into(),
            currency_code: Some("HKD".into()),
        });
        let app_transaction = Verification {
            payload: crate::AppTransaction {
                app_id: None,
                app_transaction_id: "app-tx".into(),
                bundle_id: "dev.test".into(),
                app_version: "1.0".into(),
                app_version_id: None,
                original_app_version: "1.0".into(),
                original_purchase_date_ms: 1_700_000_000_000,
                environment: Some("Sandbox".into()),
                preorder_date_ms: None,
                revocation_date_ms: None,
                signed_date_ms: None,
            },
            verified: true,
            jws: "app-jws".into(),
            signed_date_ms: None,
            error: None,
        };
        fake.set_app_transaction(app_transaction);
        let store = StoreKit::with_backend(Arc::new(fake));

        let products: serde_json::Value = serde_json::from_str(
            &dispatch(&store, "products", r#"{"ids":["pro_unlock"]}"#)
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(products["products"][0]["id"], "pro_unlock");
        assert_eq!(products["products"][0]["displayPrice"], "HK$38.00");

        let entitlement: serde_json::Value =
            serde_json::from_str(&dispatch(&store, "currentEntitlements", "{}").await.unwrap())
                .unwrap();
        assert_eq!(entitlement["transactions"][0]["payload"]["id"], "300");
        let all: serde_json::Value =
            serde_json::from_str(&dispatch(&store, "all", "{}").await.unwrap()).unwrap();
        assert_eq!(all["transactions"][0]["payload"]["id"], "200");
        let unfinished: serde_json::Value =
            serde_json::from_str(&dispatch(&store, "unfinished", "{}").await.unwrap()).unwrap();
        assert_eq!(unfinished["transactions"][0]["payload"]["id"], "100");

        let latest: serde_json::Value = serde_json::from_str(
            &dispatch(&store, "latest", r#"{"productId":"pro_unlock"}"#)
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(latest["transaction"]["payload"]["id"], "300");
        let missing: serde_json::Value = serde_json::from_str(
            &dispatch(&store, "latest", r#"{"productId":"missing"}"#)
                .await
                .unwrap(),
        )
        .unwrap();
        assert!(missing["transaction"].is_null());

        let status: serde_json::Value = serde_json::from_str(
            &dispatch(&store, "subscriptionStatus", r#"{"groupId":"pro"}"#)
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(status["statuses"], serde_json::json!([]));

        let storefront: serde_json::Value =
            serde_json::from_str(&dispatch(&store, "storefront", "{}").await.unwrap()).unwrap();
        assert_eq!(storefront["countryCode"], "HKG");
        let app: serde_json::Value =
            serde_json::from_str(&dispatch(&store, "appTransaction", "{}").await.unwrap()).unwrap();
        assert_eq!(app["payload"]["appTransactionId"], "app-tx");
        assert_eq!(app["verified"], true);

        let purchase: serde_json::Value = serde_json::from_str(
            &dispatch(&store, "purchase", r#"{"productId":"pro_unlock"}"#)
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(purchase["state"], "purchased");
        assert_eq!(purchase["transaction"]["verified"], true);

        assert_eq!(
            dispatch(&store, "finish", r#"{"transactionId":"100"}"#)
                .await
                .unwrap(),
            "null"
        );
        assert_eq!(dispatch(&store, "sync", "{}").await.unwrap(), "null");
    }

    #[tokio::test]
    async fn dispatch_rejects_unknown_method_and_bad_payloads() {
        let fake = FakeBackend::new();
        let store = StoreKit::with_backend(Arc::new(fake));

        for (method, payload) in [
            ("nope", "{}"),
            ("products", "{"),
            ("products", r#"{"ids":"x"}"#),
            ("finish", "{}"),
            ("latest", "{}"),
            ("subscriptionStatus", "{}"),
            ("purchase", "{}"),
            ("refundRequest", "{}"),
        ] {
            let error = dispatch(&store, method, payload).await.unwrap_err();
            assert_eq!(
                error.kind(),
                crate::ErrorKind::InvalidArgument,
                "{method} {payload}"
            );
        }
    }

    fn receive_all(
        receiver: &mut tokio::sync::mpsc::UnboundedReceiver<TransactionUpdate>,
    ) -> Vec<String> {
        let mut ids = Vec::new();
        while let Ok(update) = receiver.try_recv() {
            ids.push(update.transaction.payload.id);
        }
        ids
    }

    #[test]
    fn hub_buffers_up_to_64_and_drains_to_first_subscriber() {
        let hub = UpdateHub::new();
        for index in 0..70 {
            hub.deliver(update(&index.to_string()));
        }
        assert_eq!(hub.pending_len(), 64);

        let (first_id, mut first) = hub.subscribe();
        let ids = receive_all(&mut first);
        assert_eq!(ids.len(), 64);
        assert_eq!(ids.first().map(String::as_str), Some("6"));
        assert_eq!(ids.last().map(String::as_str), Some("69"));
        assert_eq!(hub.pending_len(), 0);

        let (second_id, mut second) = hub.subscribe();
        assert!(receive_all(&mut second).is_empty());
        hub.deliver(update("100"));
        assert_eq!(receive_all(&mut first), vec!["100"]);
        assert_eq!(receive_all(&mut second), vec!["100"]);

        hub.unsubscribe(second_id);
        hub.deliver(update("101"));
        assert_eq!(receive_all(&mut first), vec!["101"]);
        assert!(receive_all(&mut second).is_empty());
        hub.unsubscribe(first_id);
        assert_eq!(hub.subscriber_count(), 0);
    }

    #[test]
    fn hub_requeue_with_live_subscriber_does_not_leave_stale_pending() {
        let hub = UpdateHub::new();
        let (first_id, mut first) = hub.subscribe();
        let (_second_id, mut second) = hub.subscribe();
        hub.deliver(update("1"));
        assert_eq!(receive_all(&mut first), vec!["1"]);
        assert_eq!(receive_all(&mut second), vec!["1"]);
        hub.unsubscribe(first_id);
        hub.requeue(vec![update("1")]);
        assert_eq!(hub.pending_len(), 0);
        let (third_id, mut third) = hub.subscribe();
        assert!(receive_all(&mut third).is_empty());
        hub.deliver(update("2"));
        assert_eq!(receive_all(&mut second), vec!["2"]);
        assert_eq!(receive_all(&mut third), vec!["2"]);
        hub.unsubscribe(third_id);
    }

    #[test]
    fn hub_requeue_prunes_closed_subscribers_before_buffering() {
        let hub = UpdateHub::new();
        let (_id, dead) = hub.subscribe();
        drop(dead);
        hub.requeue(vec![update("5")]);
        assert_eq!(hub.pending_len(), 1);
        let (next_id, mut next) = hub.subscribe();
        assert_eq!(receive_all(&mut next), vec!["5"]);
        hub.unsubscribe(next_id);
    }

    #[test]
    fn listeners_drain_undelivered_collects_queued_updates() {
        let listeners = Listeners::default();
        let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
        sender.send(update("1")).unwrap();
        sender.send(update("2")).unwrap();
        *listeners.receiver.borrow_mut() = Some(receiver);
        let mut updates = Vec::new();
        listeners.drain_undelivered(&mut updates);
        let ids: Vec<&str> = updates
            .iter()
            .map(|item| item.transaction.payload.id.as_str())
            .collect();
        assert_eq!(ids, vec!["1", "2"]);
        assert!(listeners.receiver.borrow().is_none());
    }

    #[test]
    fn listeners_stop_and_close_requeue_undelivered_to_hub() {
        let _lock = lock_global_hub();
        let listeners = std::rc::Rc::new(Listeners::default());
        let (id, receiver) = HUB.subscribe();
        listeners.subscriber.set(Some(id));
        *listeners.receiver.borrow_mut() = Some(receiver);
        HUB.deliver(update("7"));
        listeners.close();
        assert!(listeners.subscriber.get().is_none());
        assert!(listeners.receiver.borrow().is_none());
        let (next_id, mut next) = HUB.subscribe();
        assert_eq!(receive_all(&mut next), vec!["7"]);
        HUB.unsubscribe(next_id);
    }

    #[test]
    fn stop_paths_requeue_undelivered_updates() {
        let _lock = lock_global_hub();
        let listeners = std::rc::Rc::new(Listeners::default());
        let (id, receiver) = HUB.subscribe();
        listeners.subscriber.set(Some(id));
        *listeners.receiver.borrow_mut() = Some(receiver);
        HUB.deliver(update("8"));
        remove_listener(&listeners, 1);
        assert!(listeners.subscriber.get().is_none());
        assert!(listeners.receiver.borrow().is_none());
        let (next_id, mut next) = HUB.subscribe();
        assert_eq!(receive_all(&mut next), vec!["8"]);
        HUB.unsubscribe(next_id);

        HUB.reset();
        let listeners = std::rc::Rc::new(Listeners::default());
        let (id, receiver) = HUB.subscribe();
        listeners.subscriber.set(Some(id));
        *listeners.receiver.borrow_mut() = Some(receiver);
        HUB.deliver(update("9"));
        stop_listening(&listeners);
        assert!(listeners.subscriber.get().is_none());
        let (next_id, mut next) = HUB.subscribe();
        assert_eq!(receive_all(&mut next), vec!["9"]);
        HUB.unsubscribe(next_id);
    }

    #[tokio::test]
    // The global hub's test lock is a std Mutex so synchronous tests can share
    // it; this test holds it across the one short deliver await on purpose.
    #[allow(clippy::await_holding_lock)]
    async fn deliver_requeues_when_no_listeners_and_ends() {
        let _lock = lock_global_hub();
        let listeners = std::rc::Rc::new(Listeners::default());
        let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
        sender.send(update("10")).unwrap();
        drop(sender);
        *listeners.receiver.borrow_mut() = Some(receiver);
        let weak = std::rc::Rc::downgrade(&listeners);
        tokio::time::timeout(std::time::Duration::from_secs(1), deliver(weak))
            .await
            .expect("deliver ends when the receiver closes");
        let (next_id, mut next) = HUB.subscribe();
        assert_eq!(receive_all(&mut next), vec!["10"]);
        HUB.unsubscribe(next_id);
    }

    #[test]
    fn hub_returns_undelivered_or_handles_dead_subscriber() {
        let hub = UpdateHub::new();
        let (alive_id, mut alive) = hub.subscribe();
        let (dead_id, dead) = hub.subscribe();
        drop(dead);
        hub.deliver(update("1"));
        assert_eq!(receive_all(&mut alive), vec!["1"]);
        assert_eq!(
            hub.subscriber_count(),
            1,
            "dead subscriber removed on deliver"
        );

        hub.unsubscribe(alive_id);
        assert_eq!(hub.subscriber_count(), 0);
        hub.deliver(update("2"));
        assert_eq!(hub.pending_len(), 1);
        let (next_id, mut next) = hub.subscribe();
        assert_eq!(receive_all(&mut next), vec!["2"]);
        hub.unsubscribe(next_id);

        let updates: Vec<TransactionUpdate> = (0..80).map(|i| update(&i.to_string())).collect();
        hub.requeue(updates);
        assert_eq!(hub.pending_len(), 64);
        let _ = dead_id;
    }
}

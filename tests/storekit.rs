use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use nsh_storekit::{
    AppTransaction, ErrorKind, FakeBackend, Product, ProductType, PromotionalOffer,
    PurchaseOptions, PurchaseResult, StoreKit, StoreKitError, Storefront, SubscriptionInfo,
    SubscriptionPeriod, Transaction, TransactionUpdate, UnsupportedBackend, Verification,
    VerificationError,
};

fn product(id: &str, kind: ProductType) -> Product {
    Product {
        id: id.into(),
        r#type: kind,
        display_name: id.into(),
        description: format!("{id} description"),
        price: "1.99".into(),
        display_price: "US$1.99".into(),
        currency_code: Some("USD".into()),
        is_family_shareable: false,
        subscription: None,
    }
}

fn transaction(id: &str, product_id: &str) -> Transaction {
    Transaction {
        id: id.into(),
        original_id: id.into(),
        web_order_line_item_id: None,
        product_id: product_id.into(),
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
        price: Some("1.99".into()),
        currency_code: Some("USD".into()),
        environment: Some("Sandbox".into()),
        signed_date_ms: None,
    }
}

fn verified(id: &str, product_id: &str) -> Verification<Transaction> {
    Verification {
        payload: transaction(id, product_id),
        verified: true,
        jws: format!("jws-{id}"),
        signed_date_ms: Some(1_700_000_001_000),
        error: None,
    }
}

fn default_options() -> PurchaseOptions {
    PurchaseOptions::default()
}

async fn wait_for_calls(fake: &FakeBackend, target: usize) {
    for _ in 0..100 {
        if fake.purchase_calls() >= target {
            return;
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    panic!("purchase did not start");
}

#[tokio::test]
async fn products_validates_and_normalizes() {
    let fake = FakeBackend::new();
    fake.set_products(vec![
        product("b", ProductType::Consumable),
        product("a", ProductType::NonConsumable),
    ]);
    let store = StoreKit::with_backend(Arc::new(fake.clone()));

    let result = store
        .products(&["a".into(), "missing".into(), "a".into(), "b".into()])
        .await
        .unwrap();
    let ids: Vec<&str> = result.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b"]);
    assert_eq!(fake.products_calls(), 1);

    for bad in [vec![], vec!["".into()], vec!["  ".into()]] {
        let error = store.products(&bad).await.unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidArgument);
    }
    assert_eq!(fake.products_calls(), 1);
}

#[tokio::test]
async fn purchase_validates_inputs_before_store() {
    let fake = FakeBackend::new();
    fake.set_products(vec![product("pro_unlock", ProductType::NonConsumable)]);
    let store = StoreKit::with_backend(Arc::new(fake.clone()));

    let invalid_cases = [
        ("", default_options()),
        (
            "pro_unlock",
            PurchaseOptions {
                quantity: Some(0),
                ..PurchaseOptions::default()
            },
        ),
        (
            "pro_unlock",
            PurchaseOptions {
                app_account_token: Some("nope".into()),
                ..PurchaseOptions::default()
            },
        ),
        (
            "pro_unlock",
            PurchaseOptions {
                promotional_offer: Some(PromotionalOffer {
                    offer_id: "".into(),
                    compact_jws: "jws".into(),
                }),
                ..PurchaseOptions::default()
            },
        ),
        (
            "pro_unlock",
            PurchaseOptions {
                promotional_offer: Some(PromotionalOffer {
                    offer_id: "promo".into(),
                    compact_jws: "  ".into(),
                }),
                ..PurchaseOptions::default()
            },
        ),
        (
            "pro_unlock",
            PurchaseOptions {
                win_back_offer_id: Some(" ".into()),
                ..PurchaseOptions::default()
            },
        ),
    ];
    for (product_id, options) in invalid_cases {
        let error = store.purchase(product_id, options).await.unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidArgument, "{product_id:?}");
    }
    assert_eq!(fake.purchase_calls(), 0);
}

#[tokio::test]
async fn purchase_gate_rejects_concurrently_and_clears_on_every_outcome() {
    let fake = FakeBackend::new();
    fake.set_products(vec![product("pro_unlock", ProductType::NonConsumable)]);
    let store = StoreKit::with_backend(Arc::new(fake.clone()));

    let outcomes: Vec<Result<PurchaseResult, StoreKitError>> = vec![
        Ok(PurchaseResult::Purchased(verified("1001", "pro_unlock"))),
        Ok(PurchaseResult::Pending),
        Ok(PurchaseResult::Cancelled),
        Err(StoreKitError::new(ErrorKind::Network)),
    ];

    let mut expected_calls = 0;
    for outcome in outcomes {
        let ticket = fake.hold_next_purchase();
        let task_store = store.clone();
        let task = tokio::spawn(async move {
            task_store
                .purchase("pro_unlock", PurchaseOptions::default())
                .await
        });
        expected_calls += 1;
        wait_for_calls(&fake, expected_calls).await;

        let second = store
            .purchase("pro_unlock", PurchaseOptions::default())
            .await
            .unwrap_err();
        assert_eq!(second.kind(), ErrorKind::PurchaseInProgress);

        ticket.answer(outcome.clone());
        let received = task.await.unwrap();
        match (&outcome, &received) {
            (Ok(expected), Ok(actual)) => assert_eq!(expected, actual),
            (Err(expected), Err(actual)) => assert_eq!(expected.kind(), actual.kind()),
            _ => panic!("unexpected result {received:?}"),
        }

        let next = store
            .purchase("pro_unlock", PurchaseOptions::default())
            .await
            .unwrap();
        assert!(matches!(next, PurchaseResult::Purchased(_)));
        expected_calls += 1;
    }

    // Dropping the first purchase future does not release the gate early;
    // answering the held purchase does.
    let ticket = fake.hold_next_purchase();
    let task_store = store.clone();
    let task = tokio::spawn(async move {
        task_store
            .purchase("pro_unlock", PurchaseOptions::default())
            .await
    });
    expected_calls += 1;
    wait_for_calls(&fake, expected_calls).await;
    task.abort();
    let _ = task.await;

    let still_held = store
        .purchase("pro_unlock", PurchaseOptions::default())
        .await
        .unwrap_err();
    assert_eq!(still_held.kind(), ErrorKind::PurchaseInProgress);

    ticket.answer(Ok(PurchaseResult::Cancelled));
    let after = store
        .purchase("pro_unlock", PurchaseOptions::default())
        .await
        .unwrap();
    assert!(matches!(after, PurchaseResult::Purchased(_)));
}

#[tokio::test]
async fn unverified_purchase_is_returned_as_purchased() {
    let fake = FakeBackend::new();
    fake.set_products(vec![product("pro_unlock", ProductType::NonConsumable)]);
    let unverified = Verification {
        payload: transaction("1001", "pro_unlock"),
        verified: false,
        jws: "jws".into(),
        signed_date_ms: Some(1_700_000_000_000),
        error: Some(VerificationError {
            code: "invalidSignature".into(),
            message: "bad".into(),
        }),
    };
    fake.set_next_purchase(Ok(PurchaseResult::Purchased(unverified.clone())));
    let store = StoreKit::with_backend(Arc::new(fake));

    let result = store
        .purchase("pro_unlock", PurchaseOptions::default())
        .await
        .unwrap();
    match result {
        PurchaseResult::Purchased(transaction) => {
            assert!(!transaction.verified);
            assert_eq!(transaction, unverified);
        }
        other => panic!("expected purchased, got {other:?}"),
    }
}

#[tokio::test]
async fn finish_validates_ids_and_is_idempotent() {
    let fake = FakeBackend::new();
    let unfinished = verified("100", "pro_unlock");
    let in_all = verified("200", "pro_unlock");
    let entitlement = verified("300", "pro_unlock");
    fake.set_unfinished(vec![unfinished.clone()]);
    fake.set_all(vec![in_all.clone()]);
    fake.set_entitlements(vec![entitlement.clone()]);
    let store = StoreKit::with_backend(Arc::new(fake));

    for bad in ["", "abc", "12a", " 12"] {
        let error = store.finish(bad).await.unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidArgument, "{bad:?}");
    }

    let unknown = store.finish("999").await.unwrap_err();
    assert_eq!(unknown.kind(), ErrorKind::TransactionNotFound);

    store.finish("100").await.unwrap();
    assert!(store.unfinished().await.unwrap().is_empty());
    store.finish("100").await.unwrap();
    store.finish("200").await.unwrap();
    store.finish("300").await.unwrap();
}

#[tokio::test]
async fn entitlements_lists_latest_subscription_sync_storefront_app_transaction_pass_through() {
    let fake = FakeBackend::new();
    let entitlement = verified("300", "pro_unlock");
    let all_transaction = verified("200", "pro_unlock");
    let unfinished = verified("100", "pro_unlock");
    fake.set_entitlements(vec![entitlement.clone()]);
    fake.set_all(vec![all_transaction.clone()]);
    fake.set_unfinished(vec![unfinished.clone()]);
    fake.set_latest("pro_unlock", Some(entitlement.clone()));
    fake.set_device_verification_id(Some("dev-id".into()));
    let period = SubscriptionPeriod {
        unit: "month".into(),
        value: 1,
    };
    let subscription_product = Product {
        id: "pro_monthly".into(),
        r#type: ProductType::AutoRenewable,
        display_name: "Pro Monthly".into(),
        description: "Monthly".into(),
        price: "1.99".into(),
        display_price: "US$1.99".into(),
        currency_code: Some("USD".into()),
        is_family_shareable: false,
        subscription: Some(SubscriptionInfo {
            subscription_group_id: "pro".into(),
            subscription_period: period,
            is_eligible_for_intro_offer: false,
            introductory_offer: None,
            promotional_offers: vec![],
            win_back_offers: vec![],
        }),
    };
    fake.set_products(vec![subscription_product]);
    let status = nsh_storekit::SubscriptionStatus {
        state: "subscribed".into(),
        transaction: entitlement.clone(),
        renewal_info: Verification {
            payload: nsh_storekit::RenewalInfo {
                original_transaction_id: "300".into(),
                current_product_id: "pro_unlock".into(),
                will_auto_renew: true,
                auto_renew_preference: Some("pro_unlock".into()),
                expiration_reason: None,
                price_increase_status: "noIncreasePending".into(),
                is_in_billing_retry: false,
                grace_period_expiration_date_ms: None,
                renewal_date_ms: Some(1_800_000_000_000),
                renewal_price: Some("1.99".into()),
                currency_code: Some("USD".into()),
                offer: None,
                app_account_token: None,
                environment: Some("Sandbox".into()),
            },
            verified: true,
            jws: "renewal-jws".into(),
            signed_date_ms: None,
            error: None,
        },
    };
    fake.set_subscription_status("pro", vec![status.clone()]);
    let storefront = Storefront {
        country_code: "HKG".into(),
        id: "hkg".into(),
        currency_code: Some("HKD".into()),
    };
    fake.set_storefront(storefront.clone());
    let app_transaction = Verification {
        payload: AppTransaction {
            app_id: Some("123".into()),
            app_transaction_id: "app-tx".into(),
            bundle_id: "dev.test".into(),
            app_version: "1.0".into(),
            app_version_id: Some("2".into()),
            original_app_version: "1.0".into(),
            original_purchase_date_ms: 1_700_000_000_000,
            environment: Some("Sandbox".into()),
            preorder_date_ms: None,
            revocation_date_ms: None,
            signed_date_ms: Some(1_700_000_001_000),
        },
        verified: true,
        jws: "app-jws".into(),
        signed_date_ms: Some(1_700_000_001_000),
        error: None,
    };
    fake.set_app_transaction(app_transaction.clone());
    let store = StoreKit::with_backend(Arc::new(fake));

    assert_eq!(
        store.current_entitlements().await.unwrap(),
        vec![entitlement.clone()]
    );
    assert_eq!(store.all().await.unwrap(), vec![all_transaction]);
    assert_eq!(store.unfinished().await.unwrap(), vec![unfinished]);
    assert_eq!(store.latest("pro_unlock").await.unwrap(), Some(entitlement));
    assert_eq!(store.latest("missing").await.unwrap(), None);
    assert_eq!(
        store.subscription_status("pro").await.unwrap(),
        vec![status]
    );
    store.sync().await.unwrap();
    assert_eq!(store.storefront().await.unwrap(), storefront);
    assert_eq!(store.app_transaction(false).await.unwrap(), app_transaction);
    assert_eq!(store.device_verification_id().as_deref(), Some("dev-id"));

    assert_eq!(
        store.latest("  ").await.unwrap_err().kind(),
        ErrorKind::InvalidArgument
    );
    assert_eq!(
        store.subscription_status("").await.unwrap_err().kind(),
        ErrorKind::InvalidArgument
    );
}

#[tokio::test]
async fn observers_receive_updates_and_unsubscribe_stops() {
    let fake = FakeBackend::new();
    let store = StoreKit::with_backend(Arc::new(fake.clone()));
    let first = Arc::new(Mutex::new(Vec::<String>::new()));
    let second = Arc::new(Mutex::new(Vec::<String>::new()));

    let first_log = first.clone();
    let sub_first = store.on_transaction_update(move |update| {
        first_log
            .lock()
            .unwrap()
            .push(update.transaction.payload.id.clone());
    });
    let second_log = second.clone();
    let sub_second = store.on_transaction_update(move |update| {
        second_log
            .lock()
            .unwrap()
            .push(update.transaction.payload.id.clone());
    });

    let update = |id: &str| TransactionUpdate {
        transaction: verified(id, "pro_unlock"),
    };
    fake.emit_transaction_update(update("1"));
    assert_eq!(*first.lock().unwrap(), vec!["1"]);
    assert_eq!(*second.lock().unwrap(), vec!["1"]);

    sub_first.unsubscribe();
    fake.emit_transaction_update(update("2"));
    assert_eq!(*first.lock().unwrap(), vec!["1"]);
    assert_eq!(*second.lock().unwrap(), vec!["1", "2"]);

    drop(sub_second);
    fake.emit_transaction_update(update("3"));
    assert_eq!(*second.lock().unwrap(), vec!["1", "2"]);
}

#[tokio::test]
async fn unsupported_backend_answers_not_available() {
    let store = StoreKit::with_backend(Arc::new(UnsupportedBackend));
    assert!(!store.available());
    assert!(!store.can_make_payments());
    assert_eq!(store.device_verification_id(), None);

    let check = |error: StoreKitError| assert_eq!(error.kind(), ErrorKind::NotAvailable);
    check(store.products(&["a".into()]).await.unwrap_err());
    check(
        store
            .purchase("a", PurchaseOptions::default())
            .await
            .unwrap_err(),
    );
    check(store.finish("1").await.unwrap_err());
    check(store.current_entitlements().await.unwrap_err());
    check(store.all().await.unwrap_err());
    check(store.unfinished().await.unwrap_err());
    check(store.latest("a").await.unwrap_err());
    check(store.subscription_status("g").await.unwrap_err());
    check(store.sync().await.unwrap_err());
    check(store.storefront().await.unwrap_err());
    check(store.app_transaction(false).await.unwrap_err());

    let count = Arc::new(AtomicUsize::new(0));
    let seen = count.clone();
    let _subscription = store.on_transaction_update(move |_| {
        seen.fetch_add(1, Ordering::SeqCst);
    });
    assert_eq!(count.load(Ordering::SeqCst), 0);
}

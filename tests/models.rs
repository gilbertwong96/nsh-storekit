use std::time::Instant;

use nsh_storekit::{
    Product, ProductType, PromotionalOffer, PurchaseOptions, PurchaseResult, SubscriptionInfo,
    SubscriptionOffer, SubscriptionPeriod, Transaction, TransactionOffer, Verification,
    VerificationError,
};
use serde_json::json;

fn empty_transaction(id: &str) -> Transaction {
    Transaction {
        id: id.into(),
        original_id: id.into(),
        web_order_line_item_id: None,
        product_id: "pro_unlock".into(),
        subscription_group_id: None,
        app_bundle_id: "com.gilbertwong.ngash".into(),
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
        currency_code: Some("HKD".into()),
        environment: Some("Sandbox".into()),
        signed_date_ms: Some(1_700_000_001_000),
    }
}

fn period(unit: &str, value: u32) -> SubscriptionPeriod {
    SubscriptionPeriod {
        unit: unit.into(),
        value,
    }
}

#[test]
fn product_json_is_camel_case_and_omits_absent_options() {
    let product = Product {
        id: "pro_unlock".into(),
        r#type: ProductType::NonConsumable,
        display_name: "Pro Unlock".into(),
        description: "Unlock".into(),
        price: "38".into(),
        display_price: "HK$38.00".into(),
        currency_code: None,
        is_family_shareable: false,
        subscription: None,
    };

    assert_eq!(
        serde_json::to_value(&product).unwrap(),
        json!({
            "id": "pro_unlock",
            "type": "nonConsumable",
            "displayName": "Pro Unlock",
            "description": "Unlock",
            "price": "38",
            "displayPrice": "HK$38.00",
            "isFamilyShareable": false
        })
    );
}

#[test]
fn subscription_offer_and_period_json() {
    let product = Product {
        id: "pro_monthly".into(),
        r#type: ProductType::AutoRenewable,
        display_name: "Pro Monthly".into(),
        description: "Monthly".into(),
        price: "1.99".into(),
        display_price: "US$1.99".into(),
        currency_code: Some("USD".into()),
        is_family_shareable: true,
        subscription: Some(SubscriptionInfo {
            subscription_group_id: "pro".into(),
            subscription_period: period("month", 1),
            is_eligible_for_intro_offer: true,
            introductory_offer: Some(SubscriptionOffer {
                id: Some("intro".into()),
                r#type: "introductory".into(),
                payment_mode: "freeTrial".into(),
                price: "0".into(),
                display_price: "US$0.00".into(),
                period: period("week", 1),
                period_count: 7,
            }),
            promotional_offers: vec![],
            win_back_offers: vec![],
        }),
    };

    let value = serde_json::to_value(&product).unwrap();
    assert_eq!(value["subscription"]["subscriptionGroupId"], json!("pro"));
    assert_eq!(
        value["subscription"]["subscriptionPeriod"],
        json!({"unit": "month", "value": 1})
    );
    assert_eq!(
        value["subscription"]["isEligibleForIntroOffer"],
        json!(true)
    );
    assert_eq!(
        value["subscription"]["introductoryOffer"]["id"],
        json!("intro")
    );
    assert_eq!(
        value["subscription"]["introductoryOffer"]["paymentMode"],
        json!("freeTrial")
    );
    assert_eq!(
        value["subscription"]["introductoryOffer"]["period"],
        json!({"unit": "week", "value": 1})
    );
    assert_eq!(
        value["subscription"]["introductoryOffer"]["periodCount"],
        json!(7)
    );
    assert!(value["subscription"]["winBackOffers"].is_array());
}

#[test]
fn unknown_product_type_round_trips() {
    let parsed: ProductType = serde_json::from_str("\"subscriptionBundle\"").unwrap();
    assert_eq!(parsed, ProductType::Other("subscriptionBundle".into()));
    assert_eq!(
        serde_json::to_string(&parsed).unwrap(),
        "\"subscriptionBundle\""
    );
}

#[test]
fn purchase_options_json_is_camel_case_and_omits_none() {
    let options = PurchaseOptions {
        quantity: Some(2),
        app_account_token: Some("00000000-0000-0000-0000-000000000000".into()),
        promotional_offer: Some(PromotionalOffer {
            offer_id: "promo".into(),
            compact_jws: "jws".into(),
        }),
        win_back_offer_id: None,
        simulate_ask_to_buy: None,
    };
    assert_eq!(
        serde_json::to_value(&options).unwrap(),
        json!({
            "quantity": 2,
            "appAccountToken": "00000000-0000-0000-0000-000000000000",
            "promotionalOffer": {"offerId": "promo", "compactJws": "jws"}
        })
    );
    assert_eq!(
        serde_json::to_value(PurchaseOptions::default()).unwrap(),
        json!({})
    );
}

#[test]
fn verification_json_preserves_unverified_and_large_ids() {
    let transaction = empty_transaction("9007199254740993");
    let unverified = Verification {
        payload: transaction.clone(),
        verified: false,
        jws: "eyJ...".into(),
        signed_date_ms: Some(1_700_000_000_000),
        error: Some(VerificationError {
            code: "invalidSignature".into(),
            message: "bad".into(),
        }),
    };
    let value = serde_json::to_value(&unverified).unwrap();
    assert_eq!(value["verified"], json!(false));
    assert_eq!(value["payload"]["id"], json!("9007199254740993"));
    assert_eq!(value["error"]["code"], json!("invalidSignature"));
    assert_eq!(value["jws"], json!("eyJ..."));
    assert_eq!(value["signedDateMs"].as_u64(), Some(1_700_000_000_000));
    assert_eq!(value["payload"]["purchasedQuantity"], json!(1));

    let verified = Verification {
        payload: transaction,
        verified: true,
        jws: "eyJ...".into(),
        signed_date_ms: None,
        error: None,
    };
    let value = serde_json::to_value(&verified).unwrap();
    assert_eq!(value["verified"], json!(true));
    assert!(value.get("error").is_none());
    assert!(value.get("signedDateMs").is_none());
    assert!(value["payload"].get("webOrderLineItemId").is_none());
    assert!(value["payload"].get("expirationDateMs").is_none());
}

#[test]
fn purchase_result_states_json() {
    let transaction = empty_transaction("1001");
    let verification = Verification {
        payload: transaction,
        verified: true,
        jws: "jws".into(),
        signed_date_ms: None,
        error: None,
    };
    let purchased = serde_json::to_value(PurchaseResult::Purchased(verification)).unwrap();
    assert_eq!(purchased["state"], json!("purchased"));
    assert_eq!(purchased["transaction"]["payload"]["id"], json!("1001"));
    assert!(purchased.get("payload").is_none());

    assert_eq!(
        serde_json::to_value(PurchaseResult::Pending).unwrap(),
        json!({"state": "pending"})
    );
    assert_eq!(
        serde_json::to_value(PurchaseResult::Cancelled).unwrap(),
        json!({"state": "cancelled"})
    );

    let decoded: PurchaseResult = serde_json::from_value(purchased).unwrap();
    assert!(matches!(decoded, PurchaseResult::Purchased(_)));
}

#[test]
fn hundred_transactions_round_trip() {
    let transactions: Vec<Transaction> = (0..100)
        .map(|index| {
            let mut transaction = empty_transaction(&(9007199254740993_u64 + index).to_string());
            transaction.offer = Some(TransactionOffer {
                id: Some("promo".into()),
                r#type: Some("promotional".into()),
                payment_mode: Some("payAsYouGo".into()),
                period: Some(period("month", 1)),
            });
            transaction
        })
        .collect();

    let start = Instant::now();
    let json = serde_json::to_string(&transactions).unwrap();
    let decoded: Vec<Transaction> = serde_json::from_str(&json).unwrap();
    let elapsed = start.elapsed();

    assert_eq!(decoded, transactions);
    eprintln!(
        "100 transactions round-trip: {elapsed:?}, {} bytes",
        json.len()
    );
    assert!(elapsed.as_secs_f64() < 1.0, "round-trip took {elapsed:?}");
}

#[test]
fn optional_offer_fields_are_omitted_when_absent() {
    let product = Product {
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
            subscription_period: period("month", 1),
            is_eligible_for_intro_offer: false,
            introductory_offer: None,
            promotional_offers: vec![SubscriptionOffer {
                id: None,
                r#type: "promotional".into(),
                payment_mode: "payAsYouGo".into(),
                price: "0.99".into(),
                display_price: "US$0.99".into(),
                period: period("month", 1),
                period_count: 1,
            }],
            win_back_offers: vec![],
        }),
    };
    let value = serde_json::to_value(&product).unwrap();
    assert!(value["subscription"].get("introductoryOffer").is_none());
    assert!(
        value["subscription"]["promotionalOffers"][0]
            .get("id")
            .is_none()
    );
}

#[test]
fn transaction_purchased_quantity_defaults_to_one_and_round_trips() {
    let mut value = serde_json::to_value(empty_transaction("1001")).unwrap();
    value.as_object_mut().unwrap().remove("purchasedQuantity");
    let decoded: Transaction = serde_json::from_value(value).unwrap();
    assert_eq!(decoded.purchased_quantity, 1);

    let mut original = empty_transaction("1002");
    original.purchased_quantity = 3;
    let json = serde_json::to_string(&original).unwrap();
    assert_eq!(
        serde_json::from_str::<Transaction>(&json).unwrap(),
        original
    );
}

#[test]
fn hundred_products_round_trip() {
    let products: Vec<Product> = (0..100)
        .map(|index| Product {
            id: format!("product_{index}"),
            r#type: ProductType::NonConsumable,
            display_name: format!("Product {index}"),
            description: "A product".into(),
            price: "38".into(),
            display_price: "HK$38.00".into(),
            currency_code: Some("HKD".into()),
            is_family_shareable: false,
            subscription: None,
        })
        .collect();

    let start = Instant::now();
    let json = serde_json::to_string(&products).unwrap();
    let decoded: Vec<Product> = serde_json::from_str(&json).unwrap();
    let elapsed = start.elapsed();

    assert_eq!(decoded, products);
    eprintln!("100 products round-trip: {elapsed:?}, {} bytes", json.len());
    assert!(elapsed.as_secs_f64() < 1.0, "round-trip took {elapsed:?}");
}

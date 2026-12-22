use nsh_storekit::{ErrorKind, StoreKitError};

fn envelope(domain: &str, name: &str, message: &str) -> String {
    format!(r#"{{"error":{{"domain":"{domain}","name":"{name}","message":"{message}"}}}}"#)
}

fn mapped(json: String) -> StoreKitError {
    nsh_storekit::from_swift_error_envelope(&json)
}

#[test]
fn every_kind_has_the_documented_code() {
    let cases = [
        (ErrorKind::NotAvailable, "ERR_STOREKIT_NOT_AVAILABLE"),
        (ErrorKind::Unsupported, "ERR_STOREKIT_UNSUPPORTED"),
        (ErrorKind::InvalidArgument, "ERR_STOREKIT_INVALID_ARGUMENT"),
        (
            ErrorKind::PurchaseInProgress,
            "ERR_STOREKIT_PURCHASE_IN_PROGRESS",
        ),
        (ErrorKind::ProductNotFound, "ERR_STOREKIT_PRODUCT_NOT_FOUND"),
        (
            ErrorKind::TransactionNotFound,
            "ERR_STOREKIT_TRANSACTION_NOT_FOUND",
        ),
        (ErrorKind::Cancelled, "ERR_STOREKIT_CANCELLED"),
        (ErrorKind::NotAllowed, "ERR_STOREKIT_NOT_ALLOWED"),
        (ErrorKind::Network, "ERR_STOREKIT_NETWORK"),
        (
            ErrorKind::ProductUnavailable,
            "ERR_STOREKIT_PRODUCT_UNAVAILABLE",
        ),
        (
            ErrorKind::IneligibleForOffer,
            "ERR_STOREKIT_INELIGIBLE_FOR_OFFER",
        ),
        (ErrorKind::InvalidOffer, "ERR_STOREKIT_INVALID_OFFER"),
        (ErrorKind::Backend, "ERR_STOREKIT_BACKEND"),
    ];
    for (kind, code) in cases {
        let error = StoreKitError::new(kind);
        assert_eq!(error.code(), code);
        assert_eq!(error.kind(), kind);
        assert!(
            !error.message().is_empty(),
            "{kind:?} has no default message"
        );
        assert_eq!(StoreKitError::from(kind).code(), code);
    }
}

#[test]
fn storekit_error_domain_maps_every_documented_case() {
    let cases = [
        ("networkError", ErrorKind::Network),
        ("systemError", ErrorKind::Backend),
        ("unknown", ErrorKind::Backend),
        ("userCancelled", ErrorKind::Cancelled),
        ("notAvailableInStorefront", ErrorKind::NotAvailable),
        ("notEntitled", ErrorKind::NotAllowed),
        ("unsupported", ErrorKind::Unsupported),
        ("invalidPresentationContext", ErrorKind::Backend),
    ];
    for (name, kind) in cases {
        let error = mapped(envelope("StoreKitError", name, "the message"));
        assert_eq!(error.kind(), kind, "{name}");
        assert_eq!(error.message(), "the message");
        assert_eq!(error.domain(), Some("StoreKitError"));
    }
}

#[test]
fn purchase_error_domain_maps_documented_cases() {
    let cases = [
        ("invalidQuantity", ErrorKind::InvalidArgument),
        ("productUnavailable", ErrorKind::ProductUnavailable),
        ("purchaseNotAllowed", ErrorKind::NotAllowed),
        ("ineligibleForOffer", ErrorKind::IneligibleForOffer),
        ("invalidOfferIdentifier", ErrorKind::InvalidOffer),
        ("invalidOfferPrice", ErrorKind::InvalidOffer),
        ("invalidOfferSignature", ErrorKind::InvalidOffer),
        ("missingOfferParameters", ErrorKind::InvalidOffer),
        (
            "paymentMethodBindingConfigurationRequired",
            ErrorKind::Backend,
        ),
    ];
    for (name, kind) in cases {
        let error = mapped(envelope("PurchaseError", name, "purchase failed"));
        assert_eq!(error.kind(), kind, "{name}");
        assert_eq!(error.message(), "purchase failed");
    }
}

#[test]
fn bridge_domain_maps_not_found_unsupported_invalid() {
    let cases = [
        ("productNotFound", ErrorKind::ProductNotFound),
        ("transactionNotFound", ErrorKind::TransactionNotFound),
        ("unsupported", ErrorKind::Unsupported),
        ("invalidArgument", ErrorKind::InvalidArgument),
        ("somethingElse", ErrorKind::Backend),
    ];
    for (name, kind) in cases {
        let error = mapped(envelope("Bridge", name, "from bridge"));
        assert_eq!(error.kind(), kind, "{name}");
        assert_eq!(error.message(), "from bridge");
        assert_eq!(error.domain(), Some("Bridge"));
    }
}

#[test]
fn unknown_and_malformed_envelopes_become_backend_with_raw_details() {
    let error = mapped(
        r#"{"error":{"domain":"NSCocoaErrorDomain","name":"someError","message":"boom","code":42,"nsDomain":"NSCocoaErrorDomain"}}"#
            .into(),
    );
    assert_eq!(error.kind(), ErrorKind::Backend);
    assert_eq!(error.code(), "ERR_STOREKIT_BACKEND");
    assert_eq!(error.message(), "boom");
    assert_eq!(error.raw_code(), Some(42));
    assert_eq!(error.domain(), Some("NSCocoaErrorDomain"));

    let malformed = mapped("not json".into());
    assert_eq!(malformed.kind(), ErrorKind::Backend);
    assert_eq!(malformed.message(), "not json");
    assert_eq!(malformed.raw_code(), None);
}

#[test]
fn bare_url_error_maps_to_network() {
    let error = mapped(
        r#"{"error":{"domain":"NSURLErrorDomain","name":"urlError","message":"offline","code":-1009,"nsDomain":"NSURLErrorDomain"}}"#
            .into(),
    );
    assert_eq!(error.kind(), ErrorKind::Network);
    assert_eq!(error.code(), "ERR_STOREKIT_NETWORK");
    assert_eq!(error.message(), "offline");
}

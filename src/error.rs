//! Errors, their stable codes, and the mapping from the Swift bridge's error
//! envelopes.

use std::{fmt, str::FromStr};

use nsh_core::element::JsError;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorKind {
    NotAvailable,
    Unsupported,
    InvalidArgument,
    PurchaseInProgress,
    ProductNotFound,
    TransactionNotFound,
    Cancelled,
    NotAllowed,
    Network,
    ProductUnavailable,
    IneligibleForOffer,
    InvalidOffer,
    Backend,
}

impl ErrorKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::NotAvailable => "ERR_STOREKIT_NOT_AVAILABLE",
            Self::Unsupported => "ERR_STOREKIT_UNSUPPORTED",
            Self::InvalidArgument => "ERR_STOREKIT_INVALID_ARGUMENT",
            Self::PurchaseInProgress => "ERR_STOREKIT_PURCHASE_IN_PROGRESS",
            Self::ProductNotFound => "ERR_STOREKIT_PRODUCT_NOT_FOUND",
            Self::TransactionNotFound => "ERR_STOREKIT_TRANSACTION_NOT_FOUND",
            Self::Cancelled => "ERR_STOREKIT_CANCELLED",
            Self::NotAllowed => "ERR_STOREKIT_NOT_ALLOWED",
            Self::Network => "ERR_STOREKIT_NETWORK",
            Self::ProductUnavailable => "ERR_STOREKIT_PRODUCT_UNAVAILABLE",
            Self::IneligibleForOffer => "ERR_STOREKIT_INELIGIBLE_FOR_OFFER",
            Self::InvalidOffer => "ERR_STOREKIT_INVALID_OFFER",
            Self::Backend => "ERR_STOREKIT_BACKEND",
        }
    }

    fn default_message(self) -> &'static str {
        match self {
            Self::NotAvailable => "StoreKit is not available here",
            Self::Unsupported => "This StoreKit feature is not available on this OS version",
            Self::InvalidArgument => "Invalid argument",
            Self::PurchaseInProgress => "A purchase is already in progress",
            Self::ProductNotFound => "The store does not know this product",
            Self::TransactionNotFound => "The store does not know this transaction",
            Self::Cancelled => "The user cancelled",
            Self::NotAllowed => "Payments are not allowed",
            Self::Network => "The store could not be reached",
            Self::ProductUnavailable => "The product is not available",
            Self::IneligibleForOffer => "The account is not eligible for this offer",
            Self::InvalidOffer => "The offer is invalid",
            Self::Backend => "The store failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreKitError {
    kind: ErrorKind,
    message: String,
    domain: Option<String>,
    raw_code: Option<i64>,
}

impl StoreKitError {
    pub fn new(kind: ErrorKind) -> Self {
        Self {
            kind,
            message: kind.default_message().to_owned(),
            domain: None,
            raw_code: None,
        }
    }

    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        let message = message.into();
        if !message.is_empty() {
            self.message = message;
        }
        self
    }

    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    pub fn code(&self) -> &'static str {
        self.kind.code()
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn domain(&self) -> Option<&str> {
        self.domain.as_deref()
    }

    pub fn raw_code(&self) -> Option<i64> {
        self.raw_code
    }

    pub(crate) fn with_backend(mut self, domain: Option<String>, raw_code: Option<i64>) -> Self {
        self.domain = domain;
        self.raw_code = raw_code;
        self
    }

    pub(crate) fn into_js(self) -> JsError {
        let mut error = JsError::Error(self.message.clone()).with_code(self.code());
        if let Some(domain) = self.domain {
            error = error.with("domain", domain);
        }
        if let Some(raw_code) = self.raw_code {
            error = error.with("rawCode", raw_code);
        }
        error
    }
}

impl From<ErrorKind> for StoreKitError {
    fn from(kind: ErrorKind) -> Self {
        Self::new(kind)
    }
}

impl fmt::Display for StoreKitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code(), self.message)
    }
}

impl std::error::Error for StoreKitError {}

#[derive(Deserialize)]
struct Envelope {
    error: Body,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Body {
    domain: String,
    name: String,
    #[serde(default)]
    message: String,
    #[serde(default)]
    code: Option<i64>,
    #[serde(default)]
    ns_domain: Option<String>,
}

/// Maps the error envelope the Swift bridge returns to a [`StoreKitError`].
/// Internal to the crate's Swift bridge; hidden from the public API.
#[doc(hidden)]
pub fn from_swift_error_envelope(json: &str) -> StoreKitError {
    let Ok(envelope) = serde_json::from_str::<Envelope>(json) else {
        return StoreKitError::new(ErrorKind::Backend).with_message(json);
    };
    let body = envelope.error;
    let kind = match body.domain.as_str() {
        "StoreKitError" => match body.name.as_str() {
            "networkError" => ErrorKind::Network,
            "userCancelled" => ErrorKind::Cancelled,
            "notAvailableInStorefront" => ErrorKind::NotAvailable,
            "notEntitled" => ErrorKind::NotAllowed,
            "unsupported" => ErrorKind::Unsupported,
            _ => ErrorKind::Backend,
        },
        "PurchaseError" => match body.name.as_str() {
            "invalidQuantity" => ErrorKind::InvalidArgument,
            "productUnavailable" => ErrorKind::ProductUnavailable,
            "purchaseNotAllowed" => ErrorKind::NotAllowed,
            "ineligibleForOffer" => ErrorKind::IneligibleForOffer,
            "invalidOfferIdentifier"
            | "invalidOfferPrice"
            | "invalidOfferSignature"
            | "missingOfferParameters" => ErrorKind::InvalidOffer,
            _ => ErrorKind::Backend,
        },
        "NSURLErrorDomain" => ErrorKind::Network,
        "Bridge" => match body.name.as_str() {
            "productNotFound" => ErrorKind::ProductNotFound,
            "transactionNotFound" => ErrorKind::TransactionNotFound,
            "unsupported" => ErrorKind::Unsupported,
            "invalidArgument" => ErrorKind::InvalidArgument,
            _ => ErrorKind::Backend,
        },
        _ => ErrorKind::Backend,
    };
    let mut error = StoreKitError::new(kind).with_message(body.message);
    if kind == ErrorKind::Backend {
        let domain = match body.domain.as_str() {
            "NSError" | "" => body.ns_domain.or(Some(body.domain)),
            other => Some(other.to_owned()),
        };
        error = error.with_backend(domain, body.code);
    } else {
        error = error.with_backend(Some(body.domain), body.code);
    }
    error
}

impl FromStr for ErrorKind {
    type Err = ();

    fn from_str(code: &str) -> Result<Self, Self::Err> {
        Ok(match code {
            "ERR_STOREKIT_NOT_AVAILABLE" => Self::NotAvailable,
            "ERR_STOREKIT_UNSUPPORTED" => Self::Unsupported,
            "ERR_STOREKIT_INVALID_ARGUMENT" => Self::InvalidArgument,
            "ERR_STOREKIT_PURCHASE_IN_PROGRESS" => Self::PurchaseInProgress,
            "ERR_STOREKIT_PRODUCT_NOT_FOUND" => Self::ProductNotFound,
            "ERR_STOREKIT_TRANSACTION_NOT_FOUND" => Self::TransactionNotFound,
            "ERR_STOREKIT_CANCELLED" => Self::Cancelled,
            "ERR_STOREKIT_NOT_ALLOWED" => Self::NotAllowed,
            "ERR_STOREKIT_NETWORK" => Self::Network,
            "ERR_STOREKIT_PRODUCT_UNAVAILABLE" => Self::ProductUnavailable,
            "ERR_STOREKIT_INELIGIBLE_FOR_OFFER" => Self::IneligibleForOffer,
            "ERR_STOREKIT_INVALID_OFFER" => Self::InvalidOffer,
            "ERR_STOREKIT_BACKEND" => Self::Backend,
            _ => return Err(()),
        })
    }
}

#[cfg(test)]
mod tests {
    use nsh_core::element::JsError;

    use super::{ErrorKind, StoreKitError};

    #[test]
    fn into_js_carries_domain_and_raw_code() {
        let error = StoreKitError::new(ErrorKind::Backend)
            .with_backend(Some("NSCocoaErrorDomain".into()), Some(42));
        let js = error.into_js();
        assert_eq!(js.code(), Some("ERR_STOREKIT_BACKEND"));
        match js {
            JsError::Fields(fields) => {
                assert_eq!(
                    fields.field("domain").and_then(|value| value.as_str()),
                    Some("NSCocoaErrorDomain")
                );
                assert_eq!(fields.field("rawCode"), Some(&serde_json::json!(42)));
            }
            other => panic!("expected fields, got {other:?}"),
        }
    }
}

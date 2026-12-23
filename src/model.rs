//! StoreKit 2 models in the crate's JSON and TSX shape (camelCase, string IDs,
//! millisecond timestamps, decimal-string prices).

use std::{fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A product's kind as StoreKit reports it. Unknown kinds are preserved in
/// [`ProductType::Other`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ProductType {
    Consumable,
    NonConsumable,
    AutoRenewable,
    NonRenewable,
    Other(String),
}

impl ProductType {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Consumable => "consumable",
            Self::NonConsumable => "nonConsumable",
            Self::AutoRenewable => "autoRenewable",
            Self::NonRenewable => "nonRenewable",
            Self::Other(raw) => raw,
        }
    }
}

impl fmt::Display for ProductType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ProductType {
    type Err = std::convert::Infallible;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Ok(match value {
            "consumable" => Self::Consumable,
            "nonConsumable" => Self::NonConsumable,
            "autoRenewable" => Self::AutoRenewable,
            "nonRenewable" => Self::NonRenewable,
            other => Self::Other(other.to_owned()),
        })
    }
}

impl Serialize for ProductType {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for ProductType {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Ok(raw.parse().unwrap())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionPeriod {
    pub unit: String,
    pub value: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionOffer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub r#type: String,
    pub payment_mode: String,
    pub price: String,
    pub display_price: String,
    pub period: SubscriptionPeriod,
    pub period_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionInfo {
    pub subscription_group_id: String,
    pub subscription_period: SubscriptionPeriod,
    pub is_eligible_for_intro_offer: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub introductory_offer: Option<SubscriptionOffer>,
    pub promotional_offers: Vec<SubscriptionOffer>,
    pub win_back_offers: Vec<SubscriptionOffer>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Product {
    pub id: String,
    pub r#type: ProductType,
    pub display_name: String,
    pub description: String,
    pub price: String,
    pub display_price: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency_code: Option<String>,
    pub is_family_shareable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription: Option<SubscriptionInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerificationError {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Verification<T> {
    pub payload: T,
    pub verified: bool,
    pub jws: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_date_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<VerificationError>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionOffer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<SubscriptionPeriod>,
}

fn default_purchased_quantity() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transaction {
    pub id: String,
    pub original_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_order_line_item_id: Option<String>,
    pub product_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription_group_id: Option<String>,
    pub app_bundle_id: String,
    pub product_type: ProductType,
    pub purchase_date_ms: u64,
    pub original_purchase_date_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expiration_date_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revocation_date_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revocation_reason: Option<String>,
    pub is_upgraded: bool,
    #[serde(default = "default_purchased_quantity")]
    pub purchased_quantity: u32,
    pub ownership_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transaction_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<TransactionOffer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_account_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storefront: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_date_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Storefront {
    pub country_code: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenewalInfo {
    pub original_transaction_id: String,
    pub current_product_id: String,
    pub will_auto_renew: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_renew_preference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expiration_reason: Option<String>,
    pub price_increase_status: String,
    pub is_in_billing_retry: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grace_period_expiration_date_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renewal_date_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renewal_price: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<TransactionOffer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_account_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionStatus {
    pub state: String,
    pub transaction: Verification<Transaction>,
    pub renewal_info: Verification<RenewalInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppTransaction {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_id: Option<String>,
    pub app_transaction_id: String,
    pub bundle_id: String,
    pub app_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_version_id: Option<String>,
    pub original_app_version: String,
    pub original_purchase_date_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preorder_date_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revocation_date_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_date_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionUpdate {
    pub transaction: Verification<Transaction>,
}

// The purchased variant carries the full public transaction JSON shape.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", content = "transaction", rename_all = "camelCase")]
pub enum PurchaseResult {
    Purchased(Verification<Transaction>),
    Pending,
    Cancelled,
}

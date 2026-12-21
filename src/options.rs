//! What a purchase accepts beyond the product id.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromotionalOffer {
    pub offer_id: String,
    pub compact_jws: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantity: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_account_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promotional_offer: Option<PromotionalOffer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub win_back_offer_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub simulate_ask_to_buy: Option<bool>,
}

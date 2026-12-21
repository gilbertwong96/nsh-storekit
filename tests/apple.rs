#![cfg(any(target_os = "ios", target_os = "macos"))]

use nsh_storekit::StoreKit;

#[test]
fn available_is_true_on_apple() {
    let store = StoreKit::new();
    assert!(store.available());
}

#[test]
fn sync_getters_do_not_panic() {
    let store = StoreKit::new();
    let _ = store.can_make_payments();
    let _ = store.device_verification_id();
}

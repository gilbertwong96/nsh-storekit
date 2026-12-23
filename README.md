[![CI](https://github.com/gilbertwong96/nsh-storekit/actions/workflows/ci.yml/badge.svg)](https://github.com/gilbertwong96/nsh-storekit/actions/workflows/ci.yml)
[![codecov](https://codecov.io/gh/gilbertwong96/nsh-storekit/branch/main/graph/badge.svg)](https://codecov.io/gh/gilbertwong96/nsh-storekit)
[![crates.io](https://img.shields.io/crates/v/nsh-storekit.svg)](https://crates.io/crates/nsh-storekit)
[![docs.rs](https://img.shields.io/docsrs/nsh-storekit)](https://docs.rs/nsh-storekit)

# nsh-storekit

StoreKit 2 for [Native Shell](https://nsh.dev) (NSH) apps, in Rust and TSX: products, purchases, restores, entitlements, subscription status, renewal info, and `Transaction.updates`.

The crate is an nshm on [crates.io](https://crates.io/crates/nsh-storekit) (`nsh add nsh-storekit`) with:

- a Swift static library compiled by `build.rs` that calls StoreKit 2 on iOS 15+ and macOS 14+;
- a typed Rust facade (`StoreKit`) with a `Backend` trait and `FakeBackend` for tests;
- a JSON RPC native module (`nsh-storekit/native`) and a typed TSX wrapper (`nsh-storekit`);
- a pure TypeScript `memoryBackend` (`nsh-storekit/memory`) for headless tests and demos;
- an on-by-default unsupported backend on non-Apple targets (`available() == false`, calls reject `ERR_STOREKIT_NOT_AVAILABLE`).

It is StoreKit 2 only. StoreKit 1, receipt validation servers, StoreKit UI helper sheets and an entitlement policy are out of scope.

## Requirements

- NSH 0.10 or later.
- iOS 15+ or macOS 14+ for real purchases; building for an Apple target needs Xcode (or Apple Command Line Tools for macOS builds) with `swiftc`.
- Products and the Paid Applications agreement configured in App Store Connect. The crate needs no Info.plist keys or entitlements; it adds `-Wl,-rpath,/usr/lib/swift` for the Swift runtime on iOS.

## Install

In an NSH app:

```sh
nsh add nsh-storekit
```

Pin a version line with `nsh add nsh-storekit@0.1`.

Or add the crate to a Rust project:

```sh
cargo add nsh-storekit
```

To work against a local checkout instead:

```json
{
  "dependencies": {
    "nsh-storekit": { "path": "../nsh-storekit" }
  }
}
```

## TSX quick start

```tsx
import { StoreKit } from "nsh-storekit";

const products = await StoreKit.products(["my.pro.unlock"]);

const result = await StoreKit.purchase("my.pro.unlock");
if (result.state === "purchased") {
  const transaction = result.transaction;
  // Grant only verified transactions.
  if (transaction.verified) {
    await deliver(transaction.payload.productId);
    await StoreKit.finish(transaction.payload.id);
  }
}

const owned = await StoreKit.currentEntitlements();
const visible = owned.filter((item) => item.verified);

const stop = StoreKit.onTransactionUpdate(({ transaction }) => {
  if (transaction.verified) {
    // Renewals, Ask to Buy approvals, Family Sharing and other devices
    // arrive here; finish after delivering.
    void handle(transaction);
  }
});
```

`purchase()` resolves with one of:

```ts
type PurchaseResult =
  | { state: "purchased"; transaction: Verification<Transaction> }
  | { state: "pending" }
  | { state: "cancelled" };
```

Cancellation is a result, not an error. Pending is Ask to Buy, SCA or another approval that arrives later through `onTransactionUpdate`.

### Restore, subscriptions and storefront

```ts
await StoreKit.sync(); // AppStore.sync(); re-read currentEntitlements afterwards
const entitlements = await StoreKit.currentEntitlements();

const statuses = await StoreKit.subscriptionStatus("my.pro.group");
const latest = await StoreKit.latest("my.pro.monthly");
const storefront = await StoreKit.storefront();
const app = await StoreKit.appTransaction({ refresh: false });
```

`StoreKit.available()`, `StoreKit.canMakePayments()` and `StoreKit.deviceVerificationId()` are synchronous.

## Rust quick start

```rust
use nsh_storekit::{PurchaseOptions, PurchaseResult, StoreKit};

let store = StoreKit::new();

let products = store.products(&["my.pro.unlock".to_owned()]).await?;
let result = store.purchase("my.pro.unlock", PurchaseOptions::default()).await?;
match result {
    PurchaseResult::Purchased(transaction) if transaction.verified => {
        deliver(&transaction.payload.product_id).await?;
        store.finish(&transaction.payload.id).await?;
    }
    PurchaseResult::Purchased(_) => { /* unverified: do not grant or finish */ }
    PurchaseResult::Pending => {}
    PurchaseResult::Cancelled => {}
}

let _subscription = store.on_transaction_update(|update| {
    let _ = &update.transaction;
});

// Tests and embedding:
// let store = StoreKit::with_backend(Arc::new(nsh_storekit::FakeBackend::new()));
```

## API summary

The TSX `StoreKit` singleton and `createStoreKit({ backend })` expose the same methods as the Rust `StoreKit` facade:

| Method | Notes |
|---|---|
| `available()`, `canMakePayments()`, `deviceVerificationId()` | Sync getters |
| `products(ids)` | JSON payload `{ ids }`; non-empty ids; returns found products in requested order, unknown ids dropped |
| `purchase(productId, options?)` | Options: `quantity`, `appAccountToken`, `promotionalOffer: { offerId, compactJws }`, `winBackOfferId` (iOS 18+/macOS 15+), `simulateAskToBuy`. One purchase at a time: a concurrent call rejects `ERR_STOREKIT_PURCHASE_IN_PROGRESS` |
| `finish(transactionId)` | Decimal string id; resolves cached/unfinished transaction, or an already-finished known id; unknown id rejects `ERR_STOREKIT_TRANSACTION_NOT_FOUND` |
| `currentEntitlements()`, `all()`, `unfinished()` | Lists of `Verification<Transaction>` |
| `latest(productId)` | Latest transaction for a product or null |
| `subscriptionStatus(groupId)` | Subscription statuses with renewal info |
| `sync()` | `AppStore.sync()` restore |
| `storefront()` | Current storefront (country code, id, optional currency) |
| `appTransaction({ refresh? })` | App transaction (iOS 16+/macOS 13+; below returns `ERR_STOREKIT_UNSUPPORTED`) |
| `requestRefund(transactionId)` | TSX/native only, iOS only: presents Apple's system refund request sheet for a transaction (Sandbox auto-approves); resolves `success` / `userCancelled` |
| `onTransactionUpdate(listener)` | Returns an unsubscribe function; `Transaction.updates` |

Every successful store result carries `Verification<T>`:

```ts
interface Verification<T> {
  payload: T;
  verified: boolean;
  jws: string;
  signedDateMs?: number;
  error?: { code: string; message: string };
}
```

IDs and prices are strings (64-bit transaction ids stay exact); times are integer milliseconds; `purchasedQuantity` is a positive integer (1 by default). Optional fields are omitted in JSON.

## Error codes

Errors are `StoreKitError` in TSX (`code`, optional `domain` and `rawCode`) and `StoreKitError` in Rust (`kind()`, `code()`, `message()`, `domain()`, `raw_code()`).

| Code | When |
|---|---|
| `ERR_STOREKIT_NOT_AVAILABLE` | Non-Apple target, storefront unavailable, or no host store |
| `ERR_STOREKIT_UNSUPPORTED` | API unavailable on this OS version (e.g. AppTransaction on iOS 15, win-back offers below iOS 18) |
| `ERR_STOREKIT_INVALID_ARGUMENT` | Empty/unknown ids, invalid quantity, UUID or offer fields, malformed RPC payload |
| `ERR_STOREKIT_PURCHASE_IN_PROGRESS` | A purchase is already running |
| `ERR_STOREKIT_PRODUCT_NOT_FOUND` | Purchase for an id the store does not know |
| `ERR_STOREKIT_TRANSACTION_NOT_FOUND` | Finish for an id the store/history does not know |
| `ERR_STOREKIT_CANCELLED` | A non-purchase StoreKit call was cancelled |
| `ERR_STOREKIT_NOT_ALLOWED` | Payments restricted or not entitled |
| `ERR_STOREKIT_NETWORK` | Network/StoreKit network error |
| `ERR_STOREKIT_PRODUCT_UNAVAILABLE` | Product unavailable |
| `ERR_STOREKIT_INELIGIBLE_FOR_OFFER` | Account not eligible for an offer |
| `ERR_STOREKIT_INVALID_OFFER` | Invalid/missing promotional or win-back offer |
| `ERR_STOREKIT_BACKEND` | Unknown/system/NSError failures; carries `domain`/`rawCode` when available |

## Behavior rules and caveats

- **`purchase()` does not synthesize an update event**, but StoreKit itself may also deliver an in-app purchase or renewal through `Transaction.updates` (observed on device for `pro_monthly`). `onTransactionUpdate` forwards whatever StoreKit emits; handle updates idempotently by transaction id and finish only after delivering. Reconcile on launch with `currentEntitlements()` and `unfinished()`: `Transaction.updates` is not durable storage, and the native JS hub buffers at most 64 updates arrived before a listener.
- **Grant only verified transactions; finish only after delivering.** Unverified transactions are returned with `verified: false`, their payload, JWS and `error`; the library never turns them into success or drops them. `finish(id)` resolves known transactions in the Swift cache, `Transaction.unfinished` or `Transaction.all` regardless of verification, so an unverified unfinished transaction can still be cleared and a repeated `finish` stays idempotent. Refunded transactions carry `revocationDateMs` and `revocationReason` (`developerIssue` / `other` / `upgradedToBundle`).
- **Update listener task.** While a JS `onTransactionUpdate` listener is registered, the native module runs a delivery task started with `CallCx::start`; NSH keeps `Core::async_calls_pending` true for such tasks (the same workaround `nsh-extra/push` uses because the public `CallCx` has no listener-task starter). Stop listeners when they are no longer needed; the task ends when the last listener stops.
- **Trials.** StoreKit has no trial for non-consumables: an app-side trial is the app's own logic. Subscription introductory offers are exposed in `Product.subscription` (`introductoryOffer`, `isEligibleForIntroOffer`), and promotional offers are passed to `purchase` as a server-signed compact JWS.
- **Quantity.** `Transaction.purchasedQuantity` carries the purchased quantity (StoreKit 2 exposes it on every transaction; the Rust model decodes a missing field in older JSON as `1`). Use it to reconcile `purchase(productId, { quantity })` rather than assuming one unit.
- **Offer period availability.** `TransactionOffer.period` is present only on iOS 18.4+/macOS 15.4+; full `RenewalInfo.offer` requires iOS 18+/macOS 15+. Below those versions the bridge fills `id`, `type` and `paymentMode` from back-deployed StoreKit properties and leaves `period` nil. The raw `jws` always contains the complete offer details.
- **No StoreKit 1, UI helper sheets or server validation in v1.** No manage-subscriptions, offer-code redemption or refund sheets; no App Store Server API. Forward `jws` to your own server if you need server-side validation.
- **Targets.** The default nshm entry compiles on every target with an unavailable stub, so static imports work everywhere. If an app lists the nshm with `"targets": ["ios", "macos"]`, TSX must not statically import `nsh-storekit/native` on other targets; use a dynamic `import()` behind `platform.os` or a `"resolve"` alias for a stand-in, as described in NSH's nshm docs.
- **Swift runtime.** `build.rs` emits `-Wl,-rpath,/usr/lib/swift` and `Cargo.toml` declares it under `[package.metadata.nsh.ios.linkerArgs]`. Keep it if you repackage the Swift sources.

## Testing

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cd examples/demo
/Volumes/GILBERT/workspaces/rust/nsh/target/debug/nsh check
/Volumes/GILBERT/workspaces/rust/nsh/target/debug/nsh test
/Volumes/GILBERT/workspaces/rust/nsh/target/debug/nsh package --target ios-simulator
/Volumes/GILBERT/workspaces/rust/nsh/target/debug/nsh package --target macos
```

StoreKit Testing (Xcode + `xcodegen` on macOS) covers refunds/revocation without App Store Connect or network:

```sh
./scripts/storekit-refund-test.sh
```

It generates a tiny host app in `tests/storekit-test/`, loads `Fixtures/refund.storekit`, buys `pro_unlock` with `SKTestSession.buyProduct`, refunds it with `SKTestSession.refundTransaction`, and checks `Transaction.updates` revocation (`revocationDateMs` / `revocationReason`), removal from `currentEntitlements`, retention in `Transaction.all`, and the `swift/Models.swift` mapping (`transactionOut` / `transactionVerification`).

Rust tests use `FakeBackend`; TSX tests and the demo use `memoryBackend`. On macOS, `tests/swift_mapping.rs` compiles `swift/Models.swift` with a Swift harness and runs it, covering the Swift mapping helpers (offer/mode/reason/state mapping, error envelopes, verification errors). No test contacts a real store account. On Apple hosts `build.rs` runs `swiftc` and links the static library, so compile/link errors surface there; real StoreKit behavior is verified in Sandbox/TestFlight with the checklist below.

### Manual Sandbox / TestFlight checklist

1. Add real product ids (consumable, non-consumable, auto-renewable subscription) in App Store Connect, accept the Paid Applications agreement, and use a Sandbox Apple Account on device or TestFlight.
2. `products(ids)` returns localized `displayPrice`, `currencyCode`, subscription period and offers; `isEligibleForIntroOffer` matches the Sandbox account.
3. Purchase a non-consumable: the app receives `state: "purchased"` with `verified: true`, the JWS verifies, and `finish(transaction.id)` succeeds.
4. Purchase a consumable: finish after granting currency; buying again produces a new transaction id.
5. Cancel the system sheet: the result is `state: "cancelled"` (not an error). Decline/disable payments: the error maps to a documented `ERR_STOREKIT_*` code.
6. Enable Ask to Buy (or `simulateAskToBuy`) and confirm the result is `state: "pending"`; approve later and confirm `onTransactionUpdate` receives the transaction.
7. Buy on a second device or via Family Sharing and confirm `onTransactionUpdate` fires and `currentEntitlements()` reflects it.
8. Refund/revoke a purchase in Sandbox and confirm `currentEntitlements()` no longer treats it as active and `onTransactionUpdate` reports the revocation.
9. `sync()` (restore) plus re-reading `currentEntitlements()` restores a purchase after reinstalling.
10. For a subscription, check `subscriptionStatus(groupId)` (subscribed/expired/grace/retry states) and renewal info; confirm renewals arrive through `onTransactionUpdate`.
11. Confirm `finish()` on a transaction already finished before an app restart resolves success, and that `finish` for an unknown id rejects `ERR_STOREKIT_TRANSACTION_NOT_FOUND` — this verifies the assumption that `Transaction.all` contains finished transactions.
12. Build with `nsh package --target macos` and `nsh package --target ios-simulator`; launch the packages to confirm the Swift runtime links and StoreKit calls respond (`available()` is true; StoreKit errors surface instead of a crash).

## Demo

`examples/demo` is a small TSX app on `memoryBackend` that lists products, buys, answers the fake store, shows entitlements and transaction updates.

```sh
cd examples/demo
/Volumes/GILBERT/workspaces/rust/nsh/target/debug/nsh run
```

## Sandbox smoke testing

`examples/sandbox` is the native StoreKit 2 counterpart: it uses the default Apple backend with bundle id `dev.nsh.storekit.demo` and product ids `pro_unlock`, `coins_100`, `pro_monthly`, runs a probe on launch (products, storefront, latest, `subscriptionStatus`, entitlements, unfinished, `appTransaction`), and has buttons for purchase, `simulateAskToBuy`, restore (`sync`), `finish` / `Finish all`, and a system refund request for `pro_unlock`.

Prerequisites (manual, once):

1. App Store Connect app `dev.nsh.storekit.demo` exists; the Paid Applications agreement is active; the products with the ids above have a price and localized name/description (Ready to Submit is enough; App Review approval is not needed for sandbox).
2. Developer portal → Identifiers → `dev.nsh.storekit.demo` has **In-App Purchase** capability enabled.
3. A Sandbox Apple Account exists (Users and Access → Sandbox → Testers) and is signed in on the simulator: Settings → Developer → Sandbox Apple Account (or App Store → Sandbox Account), after the first purchase attempt if the Developer entry is hidden.

Run the probe (builds, installs, launches, and waits for the report):

```sh
# uses the local NSH 0.10 binary by default; override with NSH=... if needed
./scripts/sandbox-smoke.sh
# or pick a simulator / required products while setting things up:
SIMULATOR="iPhone 16" EXPECTED_PRODUCTS="coins_100" ./scripts/sandbox-smoke.sh
```

The script uninstalls the previous copy, installs the packaged simulator app, launches it, reads `sandboxReport` from the app's NSH storage, prints the JSON, and fails if `available` is false, `storefrontError` is set, or expected products are missing. A report with an empty `products` array and `appTransactionError: "ERR_STOREKIT_BACKEND"` usually means the Sandbox account is not signed in yet; a `storefrontError: "ERR_STOREKIT_NOT_AVAILABLE"` early in launch usually clears on a second probe once StoreKit's daemon answers.

Interactive flows (the system purchase sheet cannot be confirmed by this script):

- Tap **Buy** for a product, confirm the sheet, and check the purchase row and the `Unfinished transactions` section.
- Tap **Ask to Buy pro_monthly** to request `purchase(..., { simulateAskToBuy: true })`; approve/decline it in Settings → Developer → Sandbox Apple Account → Manage → Ask to Buy.
- Tap **Restore (sync)**, **Finish** / **Finish all**, and watch the `update` row for `Transaction.updates`.
- Tap **Refund pro_unlock** to present Apple's refund request sheet. In App Store Connect Sandbox the sheet may show Apple's known `Cannot Connect` issue (FB24527792); use `./scripts/storekit-refund-test.sh` for automated refund/revocation coverage.
- The app records `sandboxReport`, `sandboxLastPurchase`, `sandboxLastUpdate`, `sandboxLastSync`, `sandboxLastFinish`, `sandboxLastFinishAll`, and `sandboxLastRefund` in `<app data>/Library/Application Support/nsh/dev.nsh.storekit.demo/storage.log` (and `storage.json` after flush).

For hot development instead of a packaged app:

```sh
cd examples/sandbox
/Volumes/GILBERT/workspaces/rust/nsh/target/debug/nsh run --target ios
```

`nsh run --target ios` uses the app's id (`dev.nsh.storekit.demo`) for the development host, so StoreKit sees the right bundle id. Headless `nsh test` and `nsh test --target ios` still use the fake/memory backends or the NSH development host's own bundle id; they cannot replace this sandbox probe. Fully automating the system purchase sheet needs an XCUITest, Maestro, or Appium driver against the packaged app; the probe covers everything that does not require tapping a system dialog.

## License

MIT — see [LICENSE](LICENSE).

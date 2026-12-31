# Changelog

## Unreleased

## 0.3.0 - 2026-12-31

### Breaking changes

- Requires NSH 0.12 or later (`nsh-core = "0.12"`). Apps on NSH 0.11 should stay on 0.2.0.

### Compatibility

- Built for NSH 0.12.x, Rust 1.97 or later, and iOS 15+ or macOS 14+ for StoreKit functionality.

## 0.2.0 - 2026-12-23

### Breaking changes

- Requires NSH 0.11 or later (`nsh-core = "0.11"`). Apps on NSH 0.10 should stay on 0.1.0.

### Compatibility

- Built for NSH 0.11.x, Rust 1.97 or later, and iOS 15+ or macOS 14+ for StoreKit functionality.

## 0.1.0 - 2026-12-23

### Added

- StoreKit 2 support for Native Shell apps on iOS 15+ and macOS 14+, using a Swift bridge compiled by `build.rs`.
- Rust `StoreKit` API for products, purchases, transaction finishing, current entitlements, transaction history, unfinished transactions, subscription status and renewal info, App Store sync, storefront, app transaction, and transaction updates.
- Purchase options for quantity, app account token, promotional offers, win-back offers, and Ask to Buy simulation.
- iOS refund requests and revoked-transaction mapping (`revocationDateMs`, `revocationReason`).
- `Backend` trait, `FakeBackend` for tests, and an unsupported backend for non-Apple targets.
- JSON RPC native module (`nsh-storekit/native`) and typed TSX wrapper (`nsh-storekit`), plus `memoryBackend` (`nsh-storekit/memory`) for headless tests and demos.
- NSHM metadata and demo and sandbox example apps.

### Compatibility

- Requires NSH 0.10 or later (`nsh-core = "0.10"`), Rust 1.97 or later, and iOS 15+ or macOS 14+ for StoreKit functionality.

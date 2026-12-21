import { createStoreKit } from "./client";

export { createStoreKit, StoreKitClient, type StoreKitClientOptions } from "./client";
export {
  asStoreKitError,
  storeKitError,
  StoreKitError,
  type StoreKitErrorCode,
  type StoreKitErrorOptions,
} from "./errors";
export {
  memoryBackend,
  type MemoryPurchaseAnswer,
  type MemoryStoreKit,
  type MemoryStoreKitOptions,
} from "./memory";
export type {
  AppTransaction,
  AppTransactionOptions,
  Product,
  ProductType,
  PromotionalOffer,
  PurchaseOptions,
  PurchaseResult,
  RenewalInfo,
  StoreKitBackend,
  Storefront,
  SubscriptionInfo,
  SubscriptionOffer,
  SubscriptionPeriod,
  SubscriptionStatus,
  Transaction,
  TransactionOffer,
  TransactionUpdate,
  Verification,
  VerificationError,
} from "./types";

export const StoreKit = createStoreKit();

export type ProductType =
  | "consumable"
  | "nonConsumable"
  | "autoRenewable"
  | "nonRenewable"
  | (string & {});

export interface SubscriptionPeriod {
  unit: string;
  value: number;
}

export interface SubscriptionOffer {
  id?: string;
  type: string;
  paymentMode: string;
  price: string;
  displayPrice: string;
  period: SubscriptionPeriod;
  periodCount: number;
}

export interface SubscriptionInfo {
  subscriptionGroupId: string;
  subscriptionPeriod: SubscriptionPeriod;
  isEligibleForIntroOffer: boolean;
  introductoryOffer?: SubscriptionOffer;
  promotionalOffers: SubscriptionOffer[];
  winBackOffers: SubscriptionOffer[];
}

export interface Product {
  id: string;
  type: ProductType;
  displayName: string;
  description: string;
  price: string;
  displayPrice: string;
  currencyCode?: string;
  isFamilyShareable: boolean;
  subscription?: SubscriptionInfo;
}

export interface VerificationError {
  code: string;
  message: string;
}

export interface Verification<T> {
  payload: T;
  verified: boolean;
  jws: string;
  signedDateMs?: number;
  error?: VerificationError;
}

export interface TransactionOffer {
  id?: string;
  type?: string;
  paymentMode?: string;
  period?: SubscriptionPeriod;
}

export interface Transaction {
  id: string;
  originalId: string;
  webOrderLineItemId?: string;
  productId: string;
  subscriptionGroupId?: string;
  appBundleId: string;
  productType: ProductType;
  purchaseDateMs: number;
  originalPurchaseDateMs: number;
  expirationDateMs?: number;
  revocationDateMs?: number;
  isUpgraded: boolean;
  purchasedQuantity: number;
  ownershipType: string;
  transactionReason?: string;
  offer?: TransactionOffer;
  appAccountToken?: string;
  storefront?: string;
  price?: string;
  currencyCode?: string;
  environment?: string;
  signedDateMs?: number;
}

export interface Storefront {
  countryCode: string;
  id: string;
  currencyCode?: string;
}

export interface RenewalInfo {
  originalTransactionId: string;
  currentProductId: string;
  willAutoRenew: boolean;
  autoRenewPreference?: string;
  expirationReason?: string;
  priceIncreaseStatus: string;
  isInBillingRetry: boolean;
  gracePeriodExpirationDateMs?: number;
  renewalDateMs?: number;
  renewalPrice?: string;
  currencyCode?: string;
  offer?: TransactionOffer;
  appAccountToken?: string;
  environment?: string;
}

export interface SubscriptionStatus {
  state: string;
  transaction: Verification<Transaction>;
  renewalInfo: Verification<RenewalInfo>;
}

export interface AppTransaction {
  appId?: string;
  appTransactionId: string;
  bundleId: string;
  appVersion: string;
  appVersionId?: string;
  originalAppVersion: string;
  originalPurchaseDateMs: number;
  environment?: string;
  preorderDateMs?: number;
  revocationDateMs?: number;
  signedDateMs?: number;
}

export interface TransactionUpdate {
  transaction: Verification<Transaction>;
}

export interface PromotionalOffer {
  offerId: string;
  compactJws: string;
}

export interface PurchaseOptions {
  quantity?: number;
  appAccountToken?: string;
  promotionalOffer?: PromotionalOffer;
  winBackOfferId?: string;
  simulateAskToBuy?: boolean;
}

export type PurchaseResult =
  | { state: "purchased"; transaction: Verification<Transaction> }
  | { state: "pending" }
  | { state: "cancelled" };

export interface AppTransactionOptions {
  refresh?: boolean;
}

export type RefundRequestStatus = "success" | "userCancelled" | (string & {});

export interface StoreKitBackend {
  available(): boolean;
  canMakePayments(): boolean;
  deviceVerificationId(): string | null;
  products(ids: string[]): Promise<Product[]>;
  purchase(productId: string, options: PurchaseOptions): Promise<PurchaseResult>;
  finish(transactionId: string): Promise<void>;
  currentEntitlements(): Promise<Verification<Transaction>[]>;
  all(): Promise<Verification<Transaction>[]>;
  unfinished(): Promise<Verification<Transaction>[]>;
  latest(productId: string): Promise<Verification<Transaction> | null>;
  subscriptionStatus(groupId: string): Promise<SubscriptionStatus[]>;
  sync(): Promise<void>;
  storefront(): Promise<Storefront>;
  appTransaction(refresh: boolean): Promise<Verification<AppTransaction>>;
  requestRefund(transactionId: string): Promise<RefundRequestStatus>;
  onTransactionUpdate(listener: (update: TransactionUpdate) => void): () => void;
}

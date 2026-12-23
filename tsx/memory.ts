import { storeKitError, type StoreKitErrorCode } from "./errors";
import type {
  AppTransaction,
  Product,
  PurchaseOptions,
  PurchaseResult,
  RefundRequestStatus,
  StoreKitBackend,
  Storefront,
  SubscriptionStatus,
  Transaction,
  TransactionUpdate,
  Verification,
} from "./types";

const NOW_MS = 1_700_000_000_000;

const DEFAULT_PRODUCTS: Product[] = [
  {
    id: "pro_unlock",
    type: "nonConsumable",
    displayName: "Pro Unlock",
    description: "Unlock every Pro feature once.",
    price: "38",
    displayPrice: "HK$38.00",
    currencyCode: "HKD",
    isFamilyShareable: false,
  },
  {
    id: "coins_100",
    type: "consumable",
    displayName: "100 Coins",
    description: "A bag of 100 coins.",
    price: "0.99",
    displayPrice: "US$0.99",
    currencyCode: "USD",
    isFamilyShareable: false,
  },
  {
    id: "pro_monthly",
    type: "autoRenewable",
    displayName: "Pro Monthly",
    description: "Pro every month.",
    price: "1.99",
    displayPrice: "US$1.99",
    currencyCode: "USD",
    isFamilyShareable: true,
    subscription: {
      subscriptionGroupId: "pro",
      subscriptionPeriod: { unit: "month", value: 1 },
      isEligibleForIntroOffer: true,
      introductoryOffer: {
        id: "intro",
        type: "introductory",
        paymentMode: "freeTrial",
        price: "0",
        displayPrice: "US$0.00",
        period: { unit: "week", value: 1 },
        periodCount: 7,
      },
      promotionalOffers: [],
      winBackOffers: [],
    },
  },
];

const DEFAULT_STOREFRONT: Storefront = {
  countryCode: "HKG",
  id: "hkg",
  currencyCode: "HKD",
};

const DEFAULT_APP_TRANSACTION: Verification<AppTransaction> = {
  payload: {
    appTransactionId: "memory-app-tx",
    bundleId: "dev.nsh.storekit.demo",
    appVersion: "1.0.0",
    originalAppVersion: "1.0.0",
    originalPurchaseDateMs: NOW_MS,
    environment: "Sandbox",
  },
  verified: true,
  jws: "memory-app-jws",
  signedDateMs: NOW_MS,
};

export interface MemoryStoreKitOptions {
  available?: boolean;
  canMakePayments?: boolean;
  deviceVerificationId?: string | null;
  products?: Product[];
  storefront?: Storefront;
  entitlements?: Verification<Transaction>[];
  all?: Verification<Transaction>[];
  unfinished?: Verification<Transaction>[];
  subscriptionStatuses?: Record<string, SubscriptionStatus[]>;
  appTransaction?: Verification<AppTransaction>;
}

export type MemoryPurchaseAnswer =
  | PurchaseResult
  | StoreKitErrorCode
  | "purchased"
  | "pending"
  | "cancelled"
  | "unverified";

export interface MemoryStoreKit extends StoreKitBackend {
  finishPurchase(answer: MemoryPurchaseAnswer): boolean;
  purchasePending(): boolean;
  setProducts(products: Product[]): void;
  setEntitlements(items: Verification<Transaction>[]): void;
  setAll(items: Verification<Transaction>[]): void;
  setUnfinished(items: Verification<Transaction>[]): void;
  setSubscriptionStatuses(groupId: string, statuses: SubscriptionStatus[]): void;
  setStorefront(storefront: Storefront): void;
  setAppTransaction(value: Verification<AppTransaction>): void;
  setAvailable(value: boolean): void;
  setCanMakePayments(value: boolean): void;
  setDeviceVerificationId(value: string | null): void;
  emitTransactionUpdate(update: TransactionUpdate): void;
  finishedIds(): string[];
  calls(): string[];
}

function fakeTransaction(product: Product, id: string, storefront: Storefront): Transaction {
  return {
    id,
    originalId: id,
    productId: product.id,
    subscriptionGroupId: product.subscription?.subscriptionGroupId,
    appBundleId: "dev.nsh.storekit.demo",
    productType: product.type,
    purchaseDateMs: NOW_MS,
    originalPurchaseDateMs: NOW_MS,
    isUpgraded: false,
    purchasedQuantity: 1,
    ownershipType: "purchased",
    transactionReason: "purchase",
    storefront: storefront.countryCode,
    price: product.price,
    currencyCode: product.currencyCode,
    environment: "Sandbox",
    signedDateMs: NOW_MS,
  };
}

export function memoryBackend(options: MemoryStoreKitOptions = {}): MemoryStoreKit {
  let isAvailable = options.available ?? true;
  let paymentsAllowed = options.canMakePayments ?? true;
  let verificationId = options.deviceVerificationId ?? null;
  let products = [...(options.products ?? DEFAULT_PRODUCTS)];
  let entitlements = [...(options.entitlements ?? [])];
  let allTransactions = [...(options.all ?? [])];
  let unfinished = [...(options.unfinished ?? [])];
  const subscriptionStatuses = new Map<string, SubscriptionStatus[]>(
    Object.entries(options.subscriptionStatuses ?? {}),
  );
  let storefront = options.storefront ?? { ...DEFAULT_STOREFRONT };
  let appTransaction = options.appTransaction ?? DEFAULT_APP_TRANSACTION;
  const finished = new Set<string>();
  const calls: string[] = [];
  const listeners = new Set<(update: TransactionUpdate) => void>();
  let nextTransactionId = 1000;
  let pending: {
    product: Product;
    resolve: (result: PurchaseResult) => void;
    reject: (reason: unknown) => void;
  } | null = null;

  const ensureAvailable = () => {
    if (!isAvailable) {
      throw storeKitError("ERR_STOREKIT_NOT_AVAILABLE", "the memory store is unavailable");
    }
  };

  return {
    available() {
      return isAvailable;
    },

    canMakePayments() {
      return paymentsAllowed;
    },

    deviceVerificationId() {
      return verificationId;
    },

    async products(ids) {
      calls.push("products");
      ensureAvailable();
      const byId = new Map(products.map((product) => [product.id, product]));
      const found: Product[] = [];
      for (const id of ids) {
        const product = byId.get(id);
        if (product !== undefined && !found.includes(product)) found.push(product);
      }
      return found;
    },

    purchase(productId, _options: PurchaseOptions) {
      calls.push("purchase");
      return new Promise<PurchaseResult>((resolve, reject) => {
        if (!isAvailable) {
          reject(storeKitError("ERR_STOREKIT_NOT_AVAILABLE", "the memory store is unavailable"));
          return;
        }
        if (pending !== null) {
          reject(storeKitError("ERR_STOREKIT_PURCHASE_IN_PROGRESS"));
          return;
        }
        const product = products.find((item) => item.id === productId);
        if (product === undefined) {
          reject(storeKitError("ERR_STOREKIT_PRODUCT_NOT_FOUND"));
          return;
        }
        pending = { product, resolve, reject };
      });
    },

    async finish(transactionId) {
      calls.push("finish");
      ensureAvailable();
      if (finished.has(transactionId)) return;
      const index = unfinished.findIndex((item) => item.payload.id === transactionId);
      if (index !== -1) {
        unfinished.splice(index, 1);
        finished.add(transactionId);
        return;
      }
      const known =
        allTransactions.some((item) => item.payload.id === transactionId) ||
        entitlements.some((item) => item.payload.id === transactionId);
      if (known) {
        finished.add(transactionId);
        return;
      }
      throw storeKitError(
        "ERR_STOREKIT_TRANSACTION_NOT_FOUND",
        "the memory store does not know this transaction",
      );
    },

    async currentEntitlements() {
      calls.push("currentEntitlements");
      ensureAvailable();
      return [...entitlements];
    },

    async all() {
      calls.push("all");
      ensureAvailable();
      return [...allTransactions];
    },

    async unfinished() {
      calls.push("unfinished");
      ensureAvailable();
      return [...unfinished];
    },

    async latest(productId) {
      calls.push("latest");
      ensureAvailable();
      const candidates = [...allTransactions, ...entitlements].filter(
        (item) => item.payload.productId === productId,
      );
      if (candidates.length === 0) return null;
      return candidates.reduce((best, item) =>
        item.payload.purchaseDateMs >= best.payload.purchaseDateMs ? item : best,
      );
    },

    async subscriptionStatus(groupId) {
      calls.push("subscriptionStatus");
      ensureAvailable();
      return [...(subscriptionStatuses.get(groupId) ?? [])];
    },

    async sync() {
      calls.push("sync");
      ensureAvailable();
    },

    async storefront() {
      calls.push("storefront");
      ensureAvailable();
      return { ...storefront };
    },

    async appTransaction(_refresh) {
      calls.push("appTransaction");
      ensureAvailable();
      return appTransaction;
    },

    async requestRefund(_transactionId): Promise<RefundRequestStatus> {
      calls.push("requestRefund");
      throw storeKitError("ERR_STOREKIT_UNSUPPORTED", "refund requests need the native store");
    },

    onTransactionUpdate(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },

    finishPurchase(answer: MemoryPurchaseAnswer) {
      if (pending === null) return false;
      const runtimeAnswer: unknown = answer;
      if (runtimeAnswer === null || runtimeAnswer === undefined) return false;
      const isObject = typeof runtimeAnswer === "object";
      if (!isObject && typeof runtimeAnswer !== "string") return false;
      const current = pending;
      pending = null;
      if (isObject) {
        current.resolve(runtimeAnswer as PurchaseResult);
        return true;
      }
      if (typeof answer !== "string") return false;
      if (answer === "pending") {
        current.resolve({ state: "pending" });
        return true;
      }
      if (answer === "cancelled") {
        current.resolve({ state: "cancelled" });
        return true;
      }
      if (answer === "purchased" || answer === "unverified") {
        const id = String(nextTransactionId);
        nextTransactionId += 1;
        const payload = fakeTransaction(current.product, id, storefront);
        const jws = `memory-jws-${id}`;
        const transaction: Verification<Transaction> =
          answer === "purchased"
            ? { payload, verified: true, jws, signedDateMs: NOW_MS }
            : {
                payload,
                verified: false,
                jws,
                signedDateMs: NOW_MS,
                error: { code: "invalidSignature", message: "memory backend: unverified" },
              };
        current.resolve({ state: "purchased", transaction });
        return true;
      }
      current.reject(storeKitError(answer));
      return true;
    },

    purchasePending() {
      return pending !== null;
    },

    setProducts(value) {
      products = [...value];
    },

    setEntitlements(value) {
      entitlements = [...value];
    },

    setAll(value) {
      allTransactions = [...value];
    },

    setUnfinished(value) {
      unfinished = [...value];
    },

    setSubscriptionStatuses(groupId, statuses) {
      subscriptionStatuses.set(groupId, [...statuses]);
    },

    setStorefront(value) {
      storefront = { ...value };
    },

    setAppTransaction(value) {
      appTransaction = value;
    },

    setAvailable(value) {
      isAvailable = value;
    },

    setCanMakePayments(value) {
      paymentsAllowed = value;
    },

    setDeviceVerificationId(value) {
      verificationId = value;
    },

    emitTransactionUpdate(update) {
      for (const listener of [...listeners]) {
        try {
          listener(update);
        } catch (error) {
          console.warn("nsh-storekit: memory transaction update listener failed", error);
        }
      }
    },

    finishedIds() {
      return [...finished];
    },

    calls() {
      return [...calls];
    },
  };
}

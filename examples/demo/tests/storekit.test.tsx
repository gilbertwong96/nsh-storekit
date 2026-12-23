import { expect, test } from "nsh/test";
import {
  asStoreKitError,
  createStoreKit,
  StoreKitError,
  type MemoryPurchaseAnswer,
  type Product,
  type PurchaseOptions,
  type PurchaseResult,
  type SubscriptionStatus,
  type Transaction,
  type TransactionUpdate,
  type Verification,
} from "nsh-storekit";
import { memoryBackend } from "nsh-storekit/memory";

function transaction(id: string, productId = "pro_unlock", purchaseDateMs = 1_700_000_000_000): Transaction {
  return {
    id,
    originalId: id,
    productId,
    appBundleId: "dev.test",
    productType: productId === "pro_monthly" ? "autoRenewable" : "nonConsumable",
    purchaseDateMs,
    originalPurchaseDateMs: purchaseDateMs,
    isUpgraded: false,
    purchasedQuantity: 1,
    ownershipType: "purchased",
    transactionReason: "purchase",
    storefront: "HKG",
    environment: "Sandbox",
  };
}

function verified(id: string, productId = "pro_unlock", purchaseDateMs = 1_700_000_000_000): Verification<Transaction> {
  return {
    payload: transaction(id, productId, purchaseDateMs),
    verified: true,
    jws: `jws-${id}`,
    signedDateMs: purchaseDateMs,
  };
}

function product(id: string, type: Product["type"] = "nonConsumable"): Product {
  return {
    id,
    type,
    displayName: id,
    description: "desc",
    price: "1.99",
    displayPrice: "US$1.99",
    currencyCode: "USD",
    isFamilyShareable: false,
  };
}

test("products validates, dedupes, orders, and drops unknown ids", async () => {
  const backend = memoryBackend();
  const store = createStoreKit({ backend });

  const found = await store.products(["pro_monthly", "missing", "pro_unlock", "pro_monthly"]);
  expect(found.map((item) => item.id)).toEqual(["pro_monthly", "pro_unlock"]);

  await expect(store.products([])).rejects.toMatchObject({
    code: "ERR_STOREKIT_INVALID_ARGUMENT",
  });
  await expect(store.products([""])).rejects.toMatchObject({
    code: "ERR_STOREKIT_INVALID_ARGUMENT",
  });
  await expect(store.products(["  "])).rejects.toMatchObject({
    code: "ERR_STOREKIT_INVALID_ARGUMENT",
  });
});

test("purchase validates and preserves pending, cancelled, unverified, and errors", async () => {
  const backend = memoryBackend();
  const store = createStoreKit({ backend });

  await expect(store.purchase("pro_unlock", { quantity: 0 })).rejects.toMatchObject({
    code: "ERR_STOREKIT_INVALID_ARGUMENT",
  });
  await expect(store.purchase("pro_unlock", { appAccountToken: "nope" })).rejects.toMatchObject({
    code: "ERR_STOREKIT_INVALID_ARGUMENT",
  });
  await expect(
    store.purchase("pro_unlock", {
      promotionalOffer: { offerId: "", compactJws: "jws" },
    }),
  ).rejects.toMatchObject({ code: "ERR_STOREKIT_INVALID_ARGUMENT" });
  await expect(
    store.purchase("pro_unlock", { winBackOfferId: "  " }),
  ).rejects.toMatchObject({ code: "ERR_STOREKIT_INVALID_ARGUMENT" });

  const pendingCall = store.purchase("pro_unlock");
  expect(backend.purchasePending()).toBe(true);
  expect(backend.finishPurchase("pending")).toBe(true);
  expect(await pendingCall).toEqual({ state: "pending" });

  const cancelledCall = store.purchase("pro_unlock");
  backend.finishPurchase("cancelled");
  expect(await cancelledCall).toEqual({ state: "cancelled" });

  const failedCall = store.purchase("pro_unlock");
  backend.finishPurchase("ERR_STOREKIT_NETWORK");
  await expect(failedCall).rejects.toMatchObject({ code: "ERR_STOREKIT_NETWORK" });

  const unverifiedCall = store.purchase("pro_unlock");
  backend.finishPurchase("unverified");
  const unverified = await unverifiedCall;
  expect(unverified.state).toBe("purchased");
  if (unverified.state === "purchased") {
    expect(unverified.transaction.verified).toBe(false);
    expect(unverified.transaction.error?.code).toBe("invalidSignature");
  }

  const large: PurchaseResult = {
    state: "purchased",
    transaction: { ...verified("9007199254740993"), verified: false, error: { code: "invalidSignature", message: "bad" } },
  };
  const objectCall = store.purchase("pro_unlock");
  backend.finishPurchase(large);
  expect(await objectCall).toEqual(large);
});

test("the purchase gate rejects a second purchase and clears on answer or error", async () => {
  const backend = memoryBackend();
  const store = createStoreKit({ backend });

  const first = store.purchase("pro_unlock");
  const second = store.purchase("coins_100");
  await expect(second).rejects.toMatchObject({ code: "ERR_STOREKIT_PURCHASE_IN_PROGRESS" });
  backend.finishPurchase("cancelled");
  expect(await first).toEqual({ state: "cancelled" });

  const third = store.purchase("coins_100");
  backend.finishPurchase("ERR_STOREKIT_PURCHASE_IN_PROGRESS");
  await expect(third).rejects.toMatchObject({ code: "ERR_STOREKIT_PURCHASE_IN_PROGRESS" });

  const fourth = store.purchase("coins_100");
  backend.finishPurchase("purchased");
  expect((await fourth).state).toBe("purchased");

  await expect(store.purchase("missing")).rejects.toMatchObject({
    code: "ERR_STOREKIT_PRODUCT_NOT_FOUND",
  });
});

test("finish validates ids, consumes unfinished, and is idempotent for known ids", async () => {
  const backend = memoryBackend({
    unfinished: [verified("100")],
    all: [verified("200")],
    entitlements: [verified("300")],
  });
  const store = createStoreKit({ backend });

  for (const bad of ["", "abc", "12a"]) {
    await expect(store.finish(bad)).rejects.toMatchObject({
      code: "ERR_STOREKIT_INVALID_ARGUMENT",
    });
  }
  await expect(store.finish("999")).rejects.toMatchObject({
    code: "ERR_STOREKIT_TRANSACTION_NOT_FOUND",
  });

  await store.finish("100");
  expect(await store.unfinished()).toEqual([]);
  await store.finish("100");
  await store.finish("200");
  await store.finish("300");
  expect(backend.finishedIds().sort()).toEqual(["100", "200", "300"]);
});

test("entitlements, latest, status, storefront, and app transaction pass through", async () => {
  const backend = memoryBackend();
  const entitlement = verified("300");
  const old = verified("250", "pro_unlock", 1_600_000_000_000);
  const unfinished = verified("100");
  const status: SubscriptionStatus = {
    state: "subscribed",
    transaction: verified("400", "pro_monthly"),
    renewalInfo: {
      payload: {
        originalTransactionId: "400",
        currentProductId: "pro_monthly",
        willAutoRenew: true,
        priceIncreaseStatus: "noIncreasePending",
        isInBillingRetry: false,
        renewalDateMs: 1_800_000_000_000,
      },
      verified: true,
      jws: "renewal-jws",
    },
  };
  backend.setEntitlements([entitlement]);
  backend.setAll([old, entitlement]);
  backend.setUnfinished([unfinished]);
  backend.setSubscriptionStatuses("pro", [status]);
  backend.setStorefront({ countryCode: "HKG", id: "hkg", currencyCode: "HKD" });
  backend.setDeviceVerificationId("device-id");
  const appTransaction = {
    payload: {
      appTransactionId: "app-tx",
      bundleId: "dev.test",
      appVersion: "1.0",
      originalAppVersion: "1.0",
      originalPurchaseDateMs: 1_700_000_000_000,
    },
    verified: true,
    jws: "app-jws",
  };
  backend.setAppTransaction(appTransaction);
  const store = createStoreKit({ backend });

  expect(await store.currentEntitlements()).toEqual([entitlement]);
  expect(await store.all()).toEqual([old, entitlement]);
  expect(await store.unfinished()).toEqual([unfinished]);
  expect(await store.latest("pro_unlock")).toEqual(entitlement);
  expect(await store.latest("missing")).toBeNull();
  expect(await store.subscriptionStatus("pro")).toEqual([status]);
  expect(await store.subscriptionStatus("missing")).toEqual([]);
  await store.sync();
  expect(await store.storefront()).toEqual({ countryCode: "HKG", id: "hkg", currencyCode: "HKD" });
  expect(await store.appTransaction()).toEqual(appTransaction);
  expect(backend.deviceVerificationId()).toBe("device-id");
  expect(store.available()).toBe(true);
  expect(store.canMakePayments()).toBe(true);
  await expect(store.latest(" ")).rejects.toMatchObject({
    code: "ERR_STOREKIT_INVALID_ARGUMENT",
  });
  await expect(store.subscriptionStatus("")).rejects.toMatchObject({
    code: "ERR_STOREKIT_INVALID_ARGUMENT",
  });
});

test("64-bit transaction ids survive as strings", async () => {
  const id = "9007199254740993";
  const backend = memoryBackend({ entitlements: [verified(id)] });
  const store = createStoreKit({ backend });
  const items = await store.currentEntitlements();
  expect(items[0].payload.id).toBe(id);
});

test("update listeners fan out, unsubscribe, and purchase does not emit", async () => {
  const backend = memoryBackend();
  const store = createStoreKit({ backend });
  const first: string[] = [];
  const second: string[] = [];
  const stopFirst = store.onTransactionUpdate((update) => first.push(update.transaction.payload.id));
  const stopSecond = store.onTransactionUpdate((update) =>
    second.push(update.transaction.payload.id),
  );

  const update = (id: string): TransactionUpdate => ({ transaction: verified(id) });
  const call = store.purchase("pro_unlock");
  backend.finishPurchase("purchased");
  await call;
  expect(first).toEqual([]);
  expect(second).toEqual([]);

  backend.emitTransactionUpdate(update("1"));
  expect(first).toEqual(["1"]);
  expect(second).toEqual(["1"]);

  stopFirst();
  backend.emitTransactionUpdate(update("2"));
  expect(first).toEqual(["1"]);
  expect(second).toEqual(["1", "2"]);
  stopSecond();
  backend.emitTransactionUpdate(update("3"));
  expect(second).toEqual(["1", "2"]);
});

test("errors wrap and unavailable stores reject", async () => {
  const wrapped = asStoreKitError(new Error("boom"));
  expect(wrapped instanceof StoreKitError).toBe(true);
  expect(wrapped.code).toBe("ERR_STOREKIT_BACKEND");
  const network = asStoreKitError({
    code: "ERR_STOREKIT_NETWORK",
    message: "offline",
    domain: "StoreKitError",
    rawCode: -1009,
  });
  expect(network.code).toBe("ERR_STOREKIT_NETWORK");
  expect(network.domain).toBe("StoreKitError");
  expect(network.rawCode).toBe(-1009);
  expect(asStoreKitError({ code: "ERR_NSH_HOST_ERROR", message: "ERR_STOREKIT_CANCELLED: no" }).code).toBe(
    "ERR_STOREKIT_CANCELLED",
  );

  const backend = memoryBackend({ available: false });
  const store = createStoreKit({ backend });
  expect(store.available()).toBe(false);
  await expect(store.products(["pro_unlock"])).rejects.toMatchObject({
    code: "ERR_STOREKIT_NOT_AVAILABLE",
  });
  await expect(store.purchase("pro_unlock")).rejects.toMatchObject({
    code: "ERR_STOREKIT_NOT_AVAILABLE",
  });
  await expect(store.sync()).rejects.toMatchObject({ code: "ERR_STOREKIT_NOT_AVAILABLE" });
});

test("validation edges reject null options, oversized quantity, trailing newline ids, and null answers", async () => {
  const backend = memoryBackend();
  const store = createStoreKit({ backend });

  await expect(
    store.purchase("pro_unlock", null as unknown as PurchaseOptions),
  ).rejects.toMatchObject({ code: "ERR_STOREKIT_INVALID_ARGUMENT" });
  await expect(store.purchase("pro_unlock", { quantity: 4_294_967_296 })).rejects.toMatchObject({
    code: "ERR_STOREKIT_INVALID_ARGUMENT",
  });
  await expect(store.finish("123\n")).rejects.toMatchObject({
    code: "ERR_STOREKIT_INVALID_ARGUMENT",
  });
  await expect(
    (store as { appTransaction(options: unknown): Promise<unknown> }).appTransaction(null),
  ).rejects.toMatchObject({ code: "ERR_STOREKIT_INVALID_ARGUMENT" });

  const pendingCall = store.purchase("pro_unlock");
  expect(backend.finishPurchase(null as unknown as MemoryPurchaseAnswer)).toBe(false);
  expect(backend.purchasePending()).toBe(true);
  backend.finishPurchase("cancelled");
  expect(await pendingCall).toEqual({ state: "cancelled" });
});

test("nested offer fields reject null and non-object values with invalid argument", async () => {
  const store = createStoreKit({ backend: memoryBackend() });

  await expect(
    store.purchase("pro_unlock", {
      promotionalOffer: null as unknown as PurchaseOptions["promotionalOffer"],
    }),
  ).rejects.toMatchObject({ code: "ERR_STOREKIT_INVALID_ARGUMENT" });
  await expect(
    store.purchase("pro_unlock", {
      winBackOfferId: null as unknown as string,
    }),
  ).rejects.toMatchObject({ code: "ERR_STOREKIT_INVALID_ARGUMENT" });
  await expect(
    store.purchase("pro_unlock", {
      appAccountToken: 123 as unknown as string,
    }),
  ).rejects.toMatchObject({ code: "ERR_STOREKIT_INVALID_ARGUMENT" });
});

test("memory transactions carry purchasedQuantity and product order follows the request", async () => {
  const backend = memoryBackend();
  const store = createStoreKit({ backend });
  expect((await store.products(["pro_monthly", "pro_unlock"])).map((item) => item.id)).toEqual([
    "pro_monthly",
    "pro_unlock",
  ]);

  const call = store.purchase("coins_100", { quantity: 2 });
  backend.finishPurchase("purchased");
  const result = await call;
  expect(result.state).toBe("purchased");
  if (result.state === "purchased") {
    expect(result.transaction.payload.purchasedQuantity).toBe(1);
  }
});

test("requestRefund validates ids and memory backends report unsupported", async () => {
  const store = createStoreKit({ backend: memoryBackend() });
  await expect(store.requestRefund("")).rejects.toMatchObject({
    code: "ERR_STOREKIT_INVALID_ARGUMENT",
  });
  await expect(store.requestRefund("123\n")).rejects.toMatchObject({
    code: "ERR_STOREKIT_INVALID_ARGUMENT",
  });
  await expect(store.requestRefund("2000001282360643")).rejects.toMatchObject({
    code: "ERR_STOREKIT_UNSUPPORTED",
  });
});

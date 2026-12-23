import { Scroll, Storage, Text, View, mount, signal } from "nsh";
import {
  createStoreKit,
  type Product,
  type PurchaseOptions,
  type PurchaseResult,
  type SubscriptionStatus,
  type Transaction,
  type Verification,
} from "nsh-storekit";

const BUNDLE_ID = "dev.nsh.storekit.demo";
const PRODUCT_IDS = ["pro_unlock", "coins_100", "pro_monthly"];
const store = createStoreKit();

const status = signal("probing");
const products = signal<Product[]>([]);
const entitlements = signal<string[]>([]);
const unfinished = signal<string[]>([]);
const message = signal("starting");
const lastUpdate = signal("no updates yet");
const lastPurchase = signal("no purchase yet");
const reportJson = signal("{}");
const unlockTransactionId = signal("");

function codeOf(error: unknown): string {
  if (
    typeof error === "object" &&
    error !== null &&
    "code" in error &&
    typeof error.code === "string"
  ) {
    return error.code;
  }
  return "ERR_STOREKIT_BACKEND";
}

function detailOf(error: unknown) {
  const raw = (error ?? {}) as {
    code?: unknown;
    message?: unknown;
    domain?: unknown;
    rawCode?: unknown;
  };
  return {
    code: typeof raw.code === "string" ? raw.code : "ERR_STOREKIT_BACKEND",
    message: typeof raw.message === "string" ? raw.message : String(error),
    domain: typeof raw.domain === "string" ? raw.domain : undefined,
    rawCode: typeof raw.rawCode === "number" ? raw.rawCode : undefined,
  };
}

function summarizeTransaction(verification: Verification<Transaction>) {
  const payload = verification.payload;
  return {
    id: payload.id,
    originalId: payload.originalId,
    productId: payload.productId,
    productType: payload.productType,
    purchasedQuantity: payload.purchasedQuantity,
    verified: verification.verified,
    error: verification.error?.code,
    expirationDateMs: payload.expirationDateMs ?? null,
    revocationDateMs: payload.revocationDateMs ?? null,
    ownershipType: payload.ownershipType,
    transactionReason: payload.transactionReason ?? null,
    offer: payload.offer ?? null,
    jwsLength: verification.jws.length,
  };
}

function summarizeSubscriptionStatus(status: SubscriptionStatus) {
  const renewal = status.renewalInfo;
  const info = renewal.payload;
  return {
    state: status.state,
    transaction: summarizeTransaction(status.transaction),
    renewalInfo: {
      verified: renewal.verified,
      error: renewal.error?.code,
      originalTransactionId: info.originalTransactionId,
      currentProductId: info.currentProductId,
      willAutoRenew: info.willAutoRenew,
      autoRenewPreference: info.autoRenewPreference ?? null,
      expirationReason: info.expirationReason ?? null,
      priceIncreaseStatus: info.priceIncreaseStatus,
      isInBillingRetry: info.isInBillingRetry,
      gracePeriodExpirationDateMs: info.gracePeriodExpirationDateMs ?? null,
      renewalDateMs: info.renewalDateMs ?? null,
      renewalPrice: info.renewalPrice ?? null,
      currencyCode: info.currencyCode ?? null,
      offer: info.offer ?? null,
      environment: info.environment ?? null,
      jwsLength: renewal.jws.length,
    },
  };
}

async function save(key: string, value: unknown): Promise<void> {
  try {
    await Storage.setItem(key, JSON.stringify(value));
  } catch (error) {
    console.warn("sandbox storage failed", key, error);
  }
}

async function probe(): Promise<void> {
  status.set("probing");
  const report: Record<string, unknown> = { at: Date.now(), bundleId: BUNDLE_ID };
  try {
    report.available = store.available();
    report.canMakePayments = store.canMakePayments();
    report.deviceVerificationId = store.deviceVerificationId();
  } catch (error) {
    report.capabilitiesError = codeOf(error);
  }

  try {
    report.storefront = await store.storefront();
  } catch (error) {
    report.storefrontError = codeOf(error);
    report.storefrontErrorDetail = detailOf(error);
  }

  let subscriptionGroupId: string | null = null;
  try {
    const found = await store.products(PRODUCT_IDS);
    products.set(found);
    for (const product of found) {
      if (product.subscription && subscriptionGroupId === null) {
        subscriptionGroupId = product.subscription.subscriptionGroupId;
      }
    }
    report.products = found.map((product) => ({
      id: product.id,
      type: product.type,
      displayName: product.displayName,
      displayPrice: product.displayPrice,
      currencyCode: product.currencyCode ?? null,
      eligibleForIntroOffer: product.subscription?.isEligibleForIntroOffer ?? null,
      subscriptionGroupId: product.subscription?.subscriptionGroupId ?? null,
      subscriptionPeriod: product.subscription?.subscriptionPeriod ?? null,
      introductoryOffer: product.subscription?.introductoryOffer ?? null,
    }));
  } catch (error) {
    products.set([]);
    report.productsError = codeOf(error);
    report.productsErrorDetail = detailOf(error);
  }

  const latest: Record<string, unknown> = {};
  for (const productId of PRODUCT_IDS) {
    try {
      const item = await store.latest(productId);
      if (productId === "pro_unlock") {
        unlockTransactionId.set(item?.payload.id ?? "");
      }
      latest[productId] = item === null ? null : summarizeTransaction(item);
    } catch (error) {
      latest[productId] = {
        error: codeOf(error),
        detail: detailOf(error),
      };
    }
  }
  report.latest = latest;

  report.subscriptionGroupId = subscriptionGroupId;
  if (subscriptionGroupId !== null) {
    try {
      const statuses = await store.subscriptionStatus(subscriptionGroupId);
      report.subscriptionStatus = statuses.map(summarizeSubscriptionStatus);
    } catch (error) {
      report.subscriptionStatusError = codeOf(error);
      report.subscriptionStatusErrorDetail = detailOf(error);
    }
  }

  try {
    const owned = await store.currentEntitlements();
    entitlements.set(owned.map((item) => item.payload.productId));
    report.entitlements = owned.map(summarizeTransaction);
  } catch (error) {
    entitlements.set([]);
    report.entitlementsError = codeOf(error);
    report.entitlementsErrorDetail = detailOf(error);
  }

  try {
    const pending = await store.unfinished();
    unfinished.set(pending.map((item) => item.payload.id));
    report.unfinished = pending.map(summarizeTransaction);
  } catch (error) {
    unfinished.set([]);
    report.unfinishedError = codeOf(error);
    report.unfinishedErrorDetail = detailOf(error);
  }

  try {
    const app = await store.appTransaction({ refresh: false });
    report.appTransaction = {
      verified: app.verified,
      appTransactionId: app.payload.appTransactionId,
      bundleId: app.payload.bundleId,
      appVersion: app.payload.appVersion,
    };
  } catch (error) {
    report.appTransactionError = codeOf(error);
    report.appTransactionErrorDetail = detailOf(error);
  }

  const encoded = JSON.stringify(report);
  reportJson.set(encoded);
  status.set("probed");
  message.set(`probe complete at ${new Date(report.at as number).toISOString()}`);
  await save("sandboxReport", report);
  console.log(`NSH_STOREKIT_SMOKE ${encoded}`);
}

void probe();

store.onTransactionUpdate((update) => {
  const summary = summarizeTransaction(update.transaction);
  lastUpdate.set(`update ${summary.productId} verified=${summary.verified}`);
  void save("sandboxLastUpdate", summary);
  void probe();
});

async function buy(productId: string, options: PurchaseOptions = {}): Promise<void> {
  const label = options.simulateAskToBuy === true ? `${productId} (Ask to Buy)` : productId;
  message.set(`buying ${label}`);
  try {
    const result: PurchaseResult = await store.purchase(productId, options);
    let summary: Record<string, unknown> = { state: result.state };
    if (result.state === "purchased") {
      summary = { state: result.state, transaction: summarizeTransaction(result.transaction) };
    }
    const encoded = JSON.stringify(summary);
    lastPurchase.set(`purchase ${productId}: ${encoded}`);
    await save("sandboxLastPurchase", summary);
    message.set(`purchase ${productId}: ${result.state}`);
    await probe();
  } catch (error) {
    const detail = detailOf(error);
    message.set(`purchase ${productId} failed: ${detail.code} ${detail.domain ?? ""} ${detail.rawCode ?? ""} ${detail.message}`);
  }
}

async function finishAll(): Promise<void> {
  const ids = [...unfinished()];
  if (ids.length === 0) {
    message.set("nothing unfinished");
    return;
  }
  const at = Date.now();
  const errors: Record<string, unknown>[] = [];
  let finished = 0;
  for (const id of ids) {
    try {
      await store.finish(id);
      finished += 1;
    } catch (error) {
      errors.push({ id, detail: detailOf(error) });
    }
  }
  message.set(`finished ${finished}/${ids.length}`);
  await save("sandboxLastFinishAll", {
    at,
    ok: errors.length === 0,
    finished,
    total: ids.length,
    errors,
  });
  await probe();
}

async function refundUnlock(): Promise<void> {
  const transactionId = unlockTransactionId();
  if (transactionId === "") {
    message.set("no pro_unlock transaction to refund");
    return;
  }
  message.set(`requesting refund ${transactionId}`);
  const at = Date.now();
  try {
    const status = await store.requestRefund(transactionId);
    message.set(`refund ${status}`);
    await save("sandboxLastRefund", { at, transactionId, ok: true, status });
    await probe();
  } catch (error) {
    const detail = detailOf(error);
    message.set(`refund failed: ${detail.code} ${detail.domain ?? ""} ${detail.message}`);
    await save("sandboxLastRefund", { at, transactionId, ok: false, error: detail.code, detail });
  }
}

async function sync(): Promise<void> {
  message.set("syncing");
  const at = Date.now();
  try {
    await store.sync();
    message.set("sync complete");
    await save("sandboxLastSync", { at, ok: true });
    await probe();
  } catch (error) {
    const detail = detailOf(error);
    message.set(
      `sync failed: ${detail.code} ${detail.domain ?? ""} ${detail.rawCode ?? ""} ${detail.message}`,
    );
    await save("sandboxLastSync", { at, ok: false, error: detail.code, detail });
  }
}

async function finish(transactionId: string): Promise<void> {
  const at = Date.now();
  try {
    await store.finish(transactionId);
    message.set(`finished ${transactionId}`);
    await save("sandboxLastFinish", { at, ok: true, transactionId });
    await probe();
  } catch (error) {
    const detail = detailOf(error);
    message.set(`finish failed: ${detail.code} ${detail.domain ?? ""} ${detail.message}`);
    await save("sandboxLastFinish", { at, ok: false, transactionId, detail });
  }
}

function Action(props: { testID: string; label: string; onPress: () => void }) {
  return (
    <Text
      testID={props.testID}
      role="button"
      onPress={props.onPress}
      class="rounded-lg bg-primary px-3 py-2 text-sm text-primary-foreground"
    >
      {props.label}
    </Text>
  );
}

function App() {
  return (
    <Scroll class="flex-1">
      <View
        style={{
          gap: 16,
          paddingTop: "calc(env(safe-area-inset-top) + 16px)",
          paddingRight: "calc(env(safe-area-inset-right) + 16px)",
          paddingBottom: "calc(env(safe-area-inset-bottom) + 16px)",
          paddingLeft: "calc(env(safe-area-inset-left) + 16px)",
        }}
      >
        <View class="gap-1">
          <Text testID="title" class="text-lg font-semibold text-foreground">
            nsh-storekit sandbox
          </Text>
          <Text class="text-xs text-muted-foreground">
            Real StoreKit 2 backend. Bundle {BUNDLE_ID}. Sign in with a Sandbox Apple Account in
            this simulator before buying.
          </Text>
        </View>

        <Text testID="status" class="font-mono text-xs text-muted-foreground">
          {status()}
        </Text>
        <Text testID="message" class="font-mono text-sm text-foreground">
          {message()}
        </Text>
        <Text testID="update" class="font-mono text-xs text-muted-foreground">
          {lastUpdate()}
        </Text>
        <Text testID="purchase" class="font-mono text-xs text-muted-foreground">
          {lastPurchase()}
        </Text>

        <View class="flex-row flex-wrap gap-2">
          <Action testID="probe" label="Probe" onPress={() => void probe()} />
          <Action testID="sync" label="Restore (sync)" onPress={() => void sync()} />
          <Action testID="finish-all" label="Finish all" onPress={() => void finishAll()} />
          <Action
            testID="buy-ask-to-buy"
            label="Ask to Buy pro_monthly"
            onPress={() => void buy("pro_monthly", { simulateAskToBuy: true })}
          />
          <Action
            testID="refund-pro_unlock"
            label="Refund pro_unlock"
            onPress={() => void refundUnlock()}
          />
        </View>

        <View class="gap-2">
          <Text class="text-sm font-semibold text-muted-foreground">Products</Text>
          {products().length === 0 ? (
            <Text testID="no-products" class="text-xs text-muted-foreground">
              no products loaded
            </Text>
          ) : (
            <Each of={products()}>
              {(product) => (
                <View
                  testID={`product-${product().id}`}
                  class="flex-row items-center justify-between gap-2 rounded-lg border border-border bg-card p-3"
                >
                  <View class="min-w-0 flex-1 gap-0.5">
                    <Text class="text-sm font-medium text-foreground">{product().displayName}</Text>
                    <Text class="font-mono text-xs text-muted-foreground">
                      {`${product().id} · ${product().displayPrice} · ${product().type}`}
                    </Text>
                  </View>
                  <Action
                    testID={`buy-${product().id}`}
                    label="Buy"
                    onPress={() => void buy(product().id)}
                  />
                </View>
              )}
            </Each>
          )}
        </View>

        <View class="gap-2">
          <Text class="text-sm font-semibold text-muted-foreground">Entitlements</Text>
          {entitlements().length === 0 ? (
            <Text testID="no-entitlements" class="text-xs text-muted-foreground">
              nothing owned
            </Text>
          ) : (
            <Each of={entitlements()}>
              {(id) => (
                <Text testID={`entitlement-${id()}`} class="font-mono text-sm text-foreground">
                  {`entitlement ${id()}`}
                </Text>
              )}
            </Each>
          )}
        </View>

        <View class="gap-2">
          <Text class="text-sm font-semibold text-muted-foreground">Unfinished transactions</Text>
          {unfinished().length === 0 ? (
            <Text testID="no-unfinished" class="text-xs text-muted-foreground">
              nothing unfinished
            </Text>
          ) : (
            <Each of={unfinished()}>
              {(id) => (
                <View class="flex-row items-center justify-between gap-2 rounded-lg border border-border bg-card p-3">
                  <Text testID={`unfinished-${id()}`} class="font-mono text-xs text-foreground">
                    {id()}
                  </Text>
                  <Action
                    testID={`finish-${id()}`}
                    label="Finish"
                    onPress={() => void finish(id())}
                  />
                </View>
              )}
            </Each>
          )}
        </View>

        <View class="gap-2">
          <Text class="text-sm font-semibold text-muted-foreground">Report</Text>
          <Text testID="report" class="font-mono text-xs text-muted-foreground">
            {reportJson()}
          </Text>
        </View>
      </View>
    </Scroll>
  );
}

mount(() => <App />);

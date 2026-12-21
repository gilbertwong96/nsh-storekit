import { Scroll, Text, View, mount, signal } from "nsh";
import {
  createStoreKit,
  type Product,
  type Transaction,
  type Verification,
} from "nsh-storekit";
import { memoryBackend } from "nsh-storekit/memory";

const backend = memoryBackend();
const store = createStoreKit({ backend });

const products = signal<Product[]>([]);
const unlocked = signal<string[]>([]);
const message = signal("starting");
const lastUpdate = signal("no updates yet");
const waitingForStore = signal(false);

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

function activeIds(transactions: Verification<Transaction>[]): string[] {
  const ids: string[] = [];
  for (const item of transactions) {
    if (item.verified && !ids.includes(item.payload.productId)) {
      ids.push(item.payload.productId);
    }
  }
  return ids;
}

const refreshEntitlements = async () => {
  try {
    unlocked.set(activeIds(await store.currentEntitlements()));
  } catch (error) {
    message.set(codeOf(error));
  }
};

void (async () => {
  try {
    products.set(await store.products(["pro_unlock", "coins_100", "pro_monthly"]));
    await refreshEntitlements();
    message.set("ready");
  } catch (error) {
    message.set(codeOf(error));
  }
})();

store.onTransactionUpdate((update) => {
  lastUpdate.set(`updated ${update.transaction.payload.id}`);
});

function buy(product: Product) {
  waitingForStore.set(true);
  message.set(`buying ${product.id}`);
  store.purchase(product.id).then(
    (result) => {
      waitingForStore.set(false);
      if (result.state === "purchased") {
        const transaction = result.transaction;
        if (transaction.verified) {
          const id = transaction.payload.productId;
          if (!unlocked().includes(id)) unlocked.set([...unlocked(), id]);
          message.set(`bought ${id}`);
        } else {
          message.set(`bought ${transaction.payload.productId} (unverified)`);
        }
      } else {
        message.set(`purchase ${result.state}`);
      }
    },
    (error: unknown) => {
      waitingForStore.set(false);
      message.set(codeOf(error));
    },
  );
}

function answer() {
  if (!backend.finishPurchase("purchased")) {
    message.set("no purchase waiting");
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
      <View class="gap-4 p-4">
        <View class="gap-1">
          <Text testID="title" class="text-lg font-semibold text-foreground">
            nsh-storekit demo
          </Text>
          <Text class="text-xs text-muted-foreground">
            Running on the in-memory store from nsh-storekit/memory — no real store, no real money.
          </Text>
        </View>

        <Text testID="message" class="font-mono text-sm text-foreground">
          {message()}
        </Text>
        <Text testID="update" class="font-mono text-xs text-muted-foreground">
          {lastUpdate()}
        </Text>

        {waitingForStore() && (
          <View testID="sheet" class="gap-2 rounded-lg border border-border bg-card p-3">
            <Text class="text-xs text-muted-foreground">
              The fake store is waiting for an answer.
            </Text>
            <Action testID="answer" label="Answer purchased" onPress={answer} />
          </View>
        )}

        <View class="gap-2">
          <Text class="text-sm font-semibold text-muted-foreground">Products</Text>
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
                  onPress={() => buy(product())}
                />
              </View>
            )}
          </Each>
        </View>

        <View class="gap-2">
          <Text class="text-sm font-semibold text-muted-foreground">Entitlements</Text>
          {unlocked().length === 0 ? (
            <Text testID="no-entitlements" class="text-xs text-muted-foreground">
              nothing unlocked
            </Text>
          ) : (
            <Each of={unlocked()}>
              {(id) => (
                <Text testID={`entitlement-${id()}`} class="font-mono text-sm text-foreground">
                  {`entitlement ${id()}`}
                </Text>
              )}
            </Each>
          )}
        </View>
      </View>
    </Scroll>
  );
}

mount(() => <App />);

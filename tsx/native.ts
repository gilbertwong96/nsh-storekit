import { NativeStoreKit } from "nsh-storekit/native";
import { asStoreKitError } from "./errors";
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

export function nativeBackend(): StoreKitBackend {
  return new NativeBackend();
}

class NativeBackend implements StoreKitBackend {
  available(): boolean {
    return NativeStoreKit.available();
  }

  canMakePayments(): boolean {
    return NativeStoreKit.canMakePayments();
  }

  deviceVerificationId(): string | null {
    return NativeStoreKit.deviceVerificationId() ?? null;
  }

  private async call<T>(method: string, payload: unknown): Promise<T> {
    try {
      const json = await NativeStoreKit.call(method, JSON.stringify(payload));
      return JSON.parse(json) as T;
    } catch (error) {
      throw asStoreKitError(error);
    }
  }

  async products(ids: string[]): Promise<Product[]> {
    const response = await this.call<{ products: Product[] }>("products", { ids });
    return response.products;
  }

  purchase(productId: string, options: PurchaseOptions): Promise<PurchaseResult> {
    return this.call<PurchaseResult>("purchase", { productId, options });
  }

  async finish(transactionId: string): Promise<void> {
    await this.call<null>("finish", { transactionId });
  }

  async currentEntitlements(): Promise<Verification<Transaction>[]> {
    const response = await this.call<{ transactions: Verification<Transaction>[] }>(
      "currentEntitlements",
      {},
    );
    return response.transactions;
  }

  async all(): Promise<Verification<Transaction>[]> {
    const response = await this.call<{ transactions: Verification<Transaction>[] }>("all", {});
    return response.transactions;
  }

  async unfinished(): Promise<Verification<Transaction>[]> {
    const response = await this.call<{ transactions: Verification<Transaction>[] }>(
      "unfinished",
      {},
    );
    return response.transactions;
  }

  async latest(productId: string): Promise<Verification<Transaction> | null> {
    const response = await this.call<{ transaction: Verification<Transaction> | null }>("latest", {
      productId,
    });
    return response.transaction;
  }

  async subscriptionStatus(groupId: string): Promise<SubscriptionStatus[]> {
    const response = await this.call<{ statuses: SubscriptionStatus[] }>("subscriptionStatus", {
      groupId,
    });
    return response.statuses;
  }

  async sync(): Promise<void> {
    await this.call<null>("sync", {});
  }

  storefront(): Promise<Storefront> {
    return this.call<Storefront>("storefront", {});
  }

  appTransaction(refresh: boolean): Promise<Verification<AppTransaction>> {
    return this.call<Verification<AppTransaction>>("appTransaction", { refresh });
  }

  requestRefund(transactionId: string): Promise<RefundRequestStatus> {
    return this.call<RefundRequestStatus>("refundRequest", { transactionId });
  }

  onTransactionUpdate(listener: (update: TransactionUpdate) => void): () => void {
    const stop = NativeStoreKit.onTransactionUpdate((payloadJson: string) => {
      try {
        listener(JSON.parse(payloadJson) as TransactionUpdate);
      } catch (error) {
        console.warn("nsh-storekit: transaction update listener failed", error);
      }
    });
    return () => {
      stop();
    };
  }
}

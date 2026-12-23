import { asStoreKitError, storeKitError } from "./errors";
import { nativeBackend } from "./native";
import type {
  AppTransaction,
  AppTransactionOptions,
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

export interface StoreKitClientOptions {
  backend?: StoreKitBackend;
}

function invalid(message: string): never {
  throw storeKitError("ERR_STOREKIT_INVALID_ARGUMENT", message);
}

function isUuid(value: string): boolean {
  return /^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$/.test(
    value,
  );
}

function validateOptions(options: PurchaseOptions): void {
  if (options === null || typeof options !== "object" || Array.isArray(options)) {
    invalid("purchase: options must be an object");
  }
  if (
    options.quantity !== undefined &&
    (!Number.isInteger(options.quantity) || options.quantity < 1 || options.quantity > 0xffffffff)
  ) {
    invalid("purchase: quantity must be an integer between 1 and 4294967295");
  }
  if (
    options.appAccountToken !== undefined &&
    (typeof options.appAccountToken !== "string" || !isUuid(options.appAccountToken))
  ) {
    invalid("purchase: appAccountToken must be a UUID string");
  }
  if (options.promotionalOffer !== undefined) {
    const offer: unknown = options.promotionalOffer;
    if (
      offer === null ||
      typeof offer !== "object" ||
      Array.isArray(offer) ||
      typeof (offer as { offerId?: unknown }).offerId !== "string" ||
      typeof (offer as { compactJws?: unknown }).compactJws !== "string" ||
      (offer as { offerId: string }).offerId.trim() === "" ||
      (offer as { compactJws: string }).compactJws.trim() === ""
    ) {
      invalid("purchase: promotionalOffer needs a non-empty offerId and compactJws");
    }
  }
  if (
    options.winBackOfferId !== undefined &&
    (typeof options.winBackOfferId !== "string" || options.winBackOfferId.trim() === "")
  ) {
    invalid("purchase: winBackOfferId must be a non-empty string");
  }
}

function validateNonEmpty(field: string, value: string): void {
  if (typeof value !== "string" || value.trim() === "") {
    invalid(`${field} must not be empty`);
  }
}

export class StoreKitClient {
  private readonly backend: StoreKitBackend;

  constructor(options: StoreKitClientOptions = {}) {
    this.backend = options.backend ?? nativeBackend();
  }

  available(): boolean {
    return this.backend.available();
  }

  canMakePayments(): boolean {
    return this.backend.canMakePayments();
  }

  deviceVerificationId(): string | null {
    return this.backend.deviceVerificationId();
  }

  async products(ids: string[]): Promise<Product[]> {
    if (!Array.isArray(ids) || ids.length === 0) {
      invalid("products: ids must be a non-empty list");
    }
    for (const id of ids) {
      if (typeof id !== "string" || id.trim() === "") {
        invalid("products: ids must not contain empty ids");
      }
    }
    const requested: string[] = [];
    const seen = new Set<string>();
    for (const id of ids) {
      if (!seen.has(id)) {
        seen.add(id);
        requested.push(id);
      }
    }
    try {
      const found = await this.backend.products(requested);
      const byId = new Map<string, Product>();
      for (const product of found) {
        if (!byId.has(product.id)) byId.set(product.id, product);
      }
      const result: Product[] = [];
      for (const id of requested) {
        const product = byId.get(id);
        if (product !== undefined) result.push(product);
      }
      return result;
    } catch (error) {
      throw asStoreKitError(error);
    }
  }

  async purchase(productId: string, options: PurchaseOptions = {}): Promise<PurchaseResult> {
    validateNonEmpty("purchase: productId", productId);
    validateOptions(options);
    try {
      return await this.backend.purchase(productId, options);
    } catch (error) {
      throw asStoreKitError(error);
    }
  }

  async finish(transactionId: string): Promise<void> {
    if (
      typeof transactionId !== "string" ||
      !/^[0-9]+$/.test(transactionId) ||
      /\s/.test(transactionId)
    ) {
      invalid("finish: transactionId must be a non-empty decimal transaction id");
    }
    try {
      await this.backend.finish(transactionId);
    } catch (error) {
      throw asStoreKitError(error);
    }
  }

  async currentEntitlements(): Promise<Verification<Transaction>[]> {
    try {
      return await this.backend.currentEntitlements();
    } catch (error) {
      throw asStoreKitError(error);
    }
  }

  async all(): Promise<Verification<Transaction>[]> {
    try {
      return await this.backend.all();
    } catch (error) {
      throw asStoreKitError(error);
    }
  }

  async unfinished(): Promise<Verification<Transaction>[]> {
    try {
      return await this.backend.unfinished();
    } catch (error) {
      throw asStoreKitError(error);
    }
  }

  async latest(productId: string): Promise<Verification<Transaction> | null> {
    validateNonEmpty("latest: productId", productId);
    try {
      return await this.backend.latest(productId);
    } catch (error) {
      throw asStoreKitError(error);
    }
  }

  async subscriptionStatus(groupId: string): Promise<SubscriptionStatus[]> {
    validateNonEmpty("subscriptionStatus: groupId", groupId);
    try {
      return await this.backend.subscriptionStatus(groupId);
    } catch (error) {
      throw asStoreKitError(error);
    }
  }

  async sync(): Promise<void> {
    try {
      await this.backend.sync();
    } catch (error) {
      throw asStoreKitError(error);
    }
  }

  async storefront(): Promise<Storefront> {
    try {
      return await this.backend.storefront();
    } catch (error) {
      throw asStoreKitError(error);
    }
  }

  async appTransaction(options: AppTransactionOptions = {}): Promise<Verification<AppTransaction>> {
    if (options === null || typeof options !== "object" || Array.isArray(options)) {
      invalid("appTransaction: options must be an object");
    }
    try {
      return await this.backend.appTransaction(options.refresh === true);
    } catch (error) {
      throw asStoreKitError(error);
    }
  }

  async requestRefund(transactionId: string): Promise<RefundRequestStatus> {
    if (
      typeof transactionId !== "string" ||
      !/^[0-9]+$/.test(transactionId) ||
      /\s/.test(transactionId)
    ) {
      invalid("requestRefund: transactionId must be a non-empty decimal transaction id");
    }
    try {
      return await this.backend.requestRefund(transactionId);
    } catch (error) {
      throw asStoreKitError(error);
    }
  }

  onTransactionUpdate(listener: (update: TransactionUpdate) => void): () => void {
    return this.backend.onTransactionUpdate(listener);
  }
}

export function createStoreKit(options: StoreKitClientOptions = {}): StoreKitClient {
  return new StoreKitClient(options);
}

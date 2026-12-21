export type StoreKitErrorCode =
  | "ERR_STOREKIT_NOT_AVAILABLE"
  | "ERR_STOREKIT_UNSUPPORTED"
  | "ERR_STOREKIT_INVALID_ARGUMENT"
  | "ERR_STOREKIT_PURCHASE_IN_PROGRESS"
  | "ERR_STOREKIT_PRODUCT_NOT_FOUND"
  | "ERR_STOREKIT_TRANSACTION_NOT_FOUND"
  | "ERR_STOREKIT_CANCELLED"
  | "ERR_STOREKIT_NOT_ALLOWED"
  | "ERR_STOREKIT_NETWORK"
  | "ERR_STOREKIT_PRODUCT_UNAVAILABLE"
  | "ERR_STOREKIT_INELIGIBLE_FOR_OFFER"
  | "ERR_STOREKIT_INVALID_OFFER"
  | "ERR_STOREKIT_BACKEND"
  | (string & {});

const MESSAGES: Record<string, string> = {
  ERR_STOREKIT_NOT_AVAILABLE: "StoreKit is not available here",
  ERR_STOREKIT_UNSUPPORTED: "This StoreKit feature is not available on this OS version",
  ERR_STOREKIT_INVALID_ARGUMENT: "Invalid argument",
  ERR_STOREKIT_PURCHASE_IN_PROGRESS: "A purchase is already in progress",
  ERR_STOREKIT_PRODUCT_NOT_FOUND: "The store does not know this product",
  ERR_STOREKIT_TRANSACTION_NOT_FOUND: "The store does not know this transaction",
  ERR_STOREKIT_CANCELLED: "The user cancelled",
  ERR_STOREKIT_NOT_ALLOWED: "Payments are not allowed",
  ERR_STOREKIT_NETWORK: "The store could not be reached",
  ERR_STOREKIT_PRODUCT_UNAVAILABLE: "The product is not available",
  ERR_STOREKIT_INELIGIBLE_FOR_OFFER: "The account is not eligible for this offer",
  ERR_STOREKIT_INVALID_OFFER: "The offer is invalid",
  ERR_STOREKIT_BACKEND: "The store failed",
};

export interface StoreKitErrorOptions {
  domain?: string;
  rawCode?: number;
}

export class StoreKitError extends Error {
  readonly code: string;
  readonly domain?: string;
  readonly rawCode?: number;

  constructor(code: string, message?: string, options?: StoreKitErrorOptions) {
    super(message ?? MESSAGES[code] ?? code);
    this.name = "StoreKitError";
    this.code = code;
    if (options?.domain !== undefined) this.domain = options.domain;
    if (options?.rawCode !== undefined) this.rawCode = options.rawCode;
  }
}

export function storeKitError(
  code: string,
  message?: string,
  options?: StoreKitErrorOptions,
): StoreKitError {
  return new StoreKitError(code, message, options);
}

export function asStoreKitError(error: unknown): StoreKitError {
  if (error instanceof StoreKitError) return error;
  const raw = (error ?? {}) as {
    code?: unknown;
    message?: unknown;
    domain?: unknown;
    rawCode?: unknown;
  };
  let code = typeof raw.code === "string" ? raw.code : "";
  let message = typeof raw.message === "string" ? raw.message : "";
  if (code === "ERR_NSH_HOST_ERROR") {
    const match = /^(ERR_STOREKIT_[A-Z_]+):\s?(.*)$/.exec(message);
    if (match) {
      code = match[1];
      message = match[2] || (MESSAGES[code] ?? "");
    }
  }
  const known = code.startsWith("ERR_STOREKIT_");
  const options: StoreKitErrorOptions = {};
  if (typeof raw.domain === "string") options.domain = raw.domain;
  if (typeof raw.rawCode === "number") options.rawCode = raw.rawCode;
  if (known) {
    return new StoreKitError(code, message || undefined, options);
  }
  const detail = message || (error instanceof Error ? error.message : String(error));
  return new StoreKitError("ERR_STOREKIT_BACKEND", detail || undefined, options);
}

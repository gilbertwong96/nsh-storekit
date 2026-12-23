import Foundation
import StoreKit

struct BridgeError: Error {
    let name: String
    let message: String

    init(_ name: String, _ message: String) {
        self.name = name
        self.message = message
    }
}

struct ErrorEnvelope: Encodable {
    let error: ErrorBody
}

struct ErrorBody: Encodable {
    let domain: String
    let name: String
    let message: String
    let code: Int64?
    let nsDomain: String?
}

struct ProductsRequest: Decodable {
    let ids: [String]
}

struct PromotionalOfferIn: Decodable {
    let offerId: String
    let compactJws: String
}

struct PurchaseOptionsIn: Decodable {
    let quantity: Int?
    let appAccountToken: String?
    let promotionalOffer: PromotionalOfferIn?
    let winBackOfferId: String?
    let simulateAskToBuy: Bool?
}

struct PurchaseRequest: Decodable {
    let productId: String
    let options: PurchaseOptionsIn?
}

struct FinishRequest: Decodable {
    let transactionId: String
}

struct LatestRequest: Decodable {
    let productId: String
}

struct SubscriptionStatusRequest: Decodable {
    let groupId: String
}

struct AppTransactionRequest: Decodable {
    let refresh: Bool?
}

struct RefundRequest: Decodable {
    let transactionId: String
}

struct SubscriptionPeriodOut: Encodable {
    let unit: String
    let value: UInt32
}

struct SubscriptionOfferOut: Encodable {
    let id: String?
    let type: String
    let paymentMode: String
    let price: String
    let displayPrice: String
    let period: SubscriptionPeriodOut
    let periodCount: UInt32
}

struct SubscriptionInfoOut: Encodable {
    let subscriptionGroupId: String
    let subscriptionPeriod: SubscriptionPeriodOut
    let isEligibleForIntroOffer: Bool
    let introductoryOffer: SubscriptionOfferOut?
    let promotionalOffers: [SubscriptionOfferOut]
    let winBackOffers: [SubscriptionOfferOut]
}

struct ProductOut: Encodable {
    let id: String
    let type: String
    let displayName: String
    let description: String
    let price: String
    let displayPrice: String
    let currencyCode: String?
    let isFamilyShareable: Bool
    let subscription: SubscriptionInfoOut?
}

struct TransactionOfferOut: Encodable {
    let id: String?
    let type: String?
    let paymentMode: String?
    let period: SubscriptionPeriodOut?
}

struct TransactionOut: Encodable {
    let id: String
    let originalId: String
    let webOrderLineItemId: String?
    let productId: String
    let subscriptionGroupId: String?
    let appBundleId: String
    let productType: String
    let purchaseDateMs: UInt64
    let originalPurchaseDateMs: UInt64
    let expirationDateMs: UInt64?
    let revocationDateMs: UInt64?
    let revocationReason: String?
    let isUpgraded: Bool
    let purchasedQuantity: UInt32
    let ownershipType: String
    let transactionReason: String?
    let offer: TransactionOfferOut?
    let appAccountToken: String?
    let storefront: String?
    let price: String?
    let currencyCode: String?
    let environment: String?
    let signedDateMs: UInt64?
}

struct VerificationErrorOut: Encodable {
    let code: String
    let message: String
}

struct VerificationOut<T: Encodable>: Encodable {
    let payload: T
    let verified: Bool
    let jws: String
    let signedDateMs: UInt64?
    let error: VerificationErrorOut?
}

struct RenewalInfoOut: Encodable {
    let originalTransactionId: String
    let currentProductId: String
    let willAutoRenew: Bool
    let autoRenewPreference: String?
    let expirationReason: String?
    let priceIncreaseStatus: String
    let isInBillingRetry: Bool
    let gracePeriodExpirationDateMs: UInt64?
    let renewalDateMs: UInt64?
    let renewalPrice: String?
    let currencyCode: String?
    let offer: TransactionOfferOut?
    let appAccountToken: String?
    let environment: String?
}

struct SubscriptionStatusOut: Encodable {
    let state: String
    let transaction: VerificationOut<TransactionOut>
    let renewalInfo: VerificationOut<RenewalInfoOut>
}

struct AppTransactionOut: Encodable {
    let appId: String?
    let appTransactionId: String
    let bundleId: String
    let appVersion: String
    let appVersionId: String?
    let originalAppVersion: String
    let originalPurchaseDateMs: UInt64
    let environment: String?
    let preorderDateMs: UInt64?
    let revocationDateMs: UInt64?
    let signedDateMs: UInt64?
}

struct StorefrontOut: Encodable {
    let countryCode: String
    let id: String
    let currencyCode: String?
}

enum PurchaseResultOut: Encodable {
    case purchased(VerificationOut<TransactionOut>)
    case pending
    case cancelled

    enum CodingKeys: String, CodingKey {
        case state
        case transaction
    }

    func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .purchased(let transaction):
            try container.encode("purchased", forKey: .state)
            try container.encode(transaction, forKey: .transaction)
        case .pending:
            try container.encode("pending", forKey: .state)
        case .cancelled:
            try container.encode("cancelled", forKey: .state)
        }
    }
}

struct TransactionUpdateOut: Encodable {
    let transaction: VerificationOut<TransactionOut>
}

struct ProductsResponse: Encodable {
    let products: [ProductOut]
}

struct TransactionsResponse: Encodable {
    let transactions: [VerificationOut<TransactionOut>]
}

struct LatestResponse: Encodable {
    let transaction: VerificationOut<TransactionOut>?

    enum CodingKeys: String, CodingKey {
        case transaction
    }

    func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        if let transaction {
            try container.encode(transaction, forKey: .transaction)
        } else {
            try container.encodeNil(forKey: .transaction)
        }
    }
}

struct SubscriptionStatusResponse: Encodable {
    let statuses: [SubscriptionStatusOut]
}

func encodeJSON<T: Encodable>(_ value: T) throws -> String {
    let data = try JSONEncoder().encode(value)
    return String(decoding: data, as: UTF8.self)
}

func decodeRequest<T: Decodable>(_ type: T.Type, _ json: String) throws -> T {
    let trimmed = json.trimmingCharacters(in: .whitespacesAndNewlines)
    let body = trimmed.isEmpty ? "{}" : trimmed
    do {
        return try JSONDecoder().decode(type, from: Data(body.utf8))
    } catch {
        throw BridgeError("invalidArgument", "invalid request: \(error)")
    }
}

func ms(_ date: Date) -> UInt64 {
    UInt64(max(0, (date.timeIntervalSince1970 * 1000.0).rounded()))
}

func priceString(_ price: Decimal) -> String {
    NSDecimalNumber(decimal: price).stringValue
}

func errorCaseName(_ error: Error) -> String {
    let text = String(describing: error)
    return text.split(separator: "(", maxSplits: 1).first.map(String.init) ?? text
}

func errorEnvelopeJSON(_ error: Error) -> String {
    let body: ErrorBody
    if let bridge = error as? BridgeError {
        body = ErrorBody(domain: "Bridge", name: bridge.name, message: bridge.message, code: nil, nsDomain: nil)
    } else if error is StoreKit.StoreKitError {
        let name = errorCaseName(error)
        if name == "networkError" {
            let urlError = Mirror(reflecting: error).children.first?.value as? URLError
            body = ErrorBody(
                domain: "StoreKitError",
                name: name,
                message: error.localizedDescription,
                code: urlError.map { Int64($0.code.rawValue) },
                nsDomain: "NSURLErrorDomain"
            )
        } else if name == "systemError",
                  let inner = Mirror(reflecting: error).children.first?.value {
            let nsError = inner as? NSError
            body = ErrorBody(
                domain: "NSError",
                name: name,
                message: error.localizedDescription,
                code: nsError.map { Int64($0.code) },
                nsDomain: nsError?.domain
            )
        } else {
            body = ErrorBody(
                domain: "StoreKitError",
                name: name,
                message: error.localizedDescription,
                code: nil,
                nsDomain: nil
            )
        }
    } else if error is Product.PurchaseError {
        body = ErrorBody(
            domain: "PurchaseError",
            name: errorCaseName(error),
            message: error.localizedDescription,
            code: nil,
            nsDomain: nil
        )
    } else if let urlError = error as? URLError {
        body = ErrorBody(
            domain: "NSURLErrorDomain",
            name: "urlError",
            message: error.localizedDescription,
            code: Int64(urlError.code.rawValue),
            nsDomain: "NSURLErrorDomain"
        )
    } else {
        let nsError = error as NSError
        body = ErrorBody(
            domain: "NSError",
            name: "error",
            message: error.localizedDescription,
            code: Int64(nsError.code),
            nsDomain: nsError.domain
        )
    }
    return (try? encodeJSON(ErrorEnvelope(error: body)))
        ?? "{\"error\":{\"domain\":\"Bridge\",\"name\":\"errorEncoding\",\"message\":\"failed to encode error\"}}"
}

func productTypeString(_ type: Product.ProductType) -> String {
    if type == .consumable { return "consumable" }
    if type == .nonConsumable { return "nonConsumable" }
    if type == .nonRenewable { return "nonRenewable" }
    if type == .autoRenewable { return "autoRenewable" }
    return type.rawValue
}

func periodOut(_ period: Product.SubscriptionPeriod) -> SubscriptionPeriodOut {
    let unit: String
    switch period.unit {
    case .day: unit = "day"
    case .week: unit = "week"
    case .month: unit = "month"
    case .year: unit = "year"
    @unknown default: unit = "other"
    }
    return SubscriptionPeriodOut(unit: unit, value: UInt32(max(0, period.value)))
}

func subscriptionOfferType(_ type: Product.SubscriptionOffer.OfferType) -> String {
    if type == .introductory { return "introductory" }
    if type == .promotional { return "promotional" }
    if #available(iOS 18.0, macOS 15.0, *), type == .winBack { return "winBack" }
    return type.rawValue
}

func subscriptionPaymentMode(_ mode: Product.SubscriptionOffer.PaymentMode) -> String {
    if mode == .freeTrial { return "freeTrial" }
    if mode == .payAsYouGo { return "payAsYouGo" }
    if mode == .payUpFront { return "payUpFront" }
    return mode.rawValue
}

func subscriptionOfferOut(_ offer: Product.SubscriptionOffer) -> SubscriptionOfferOut {
    SubscriptionOfferOut(
        id: offer.id,
        type: subscriptionOfferType(offer.type),
        paymentMode: subscriptionPaymentMode(offer.paymentMode),
        price: priceString(offer.price),
        displayPrice: offer.displayPrice,
        period: periodOut(offer.period),
        periodCount: UInt32(max(0, offer.periodCount))
    )
}

func transactionOfferType(_ type: Transaction.OfferType) -> String {
    if type == .introductory { return "introductory" }
    if type == .promotional { return "promotional" }
    if type == .code { return "code" }
    if type.rawValue == 4 { return "winBack" }
    if type.rawValue == 5 { return "retention" }
    return String(type.rawValue)
}

@available(iOS 17.2, macOS 14.2, *)
func offerPaymentMode(_ mode: Transaction.Offer.PaymentMode) -> String {
    if mode == .freeTrial { return "freeTrial" }
    if mode == .payAsYouGo { return "payAsYouGo" }
    if mode == .payUpFront { return "payUpFront" }
    if mode.rawValue.uppercased() == "ONE_TIME" { return "oneTime" }
    return mode.rawValue
}

func paymentModeFromString(_ raw: String?) -> String? {
    guard let raw, !raw.isEmpty else { return nil }
    let key = raw.uppercased().replacingOccurrences(of: "_", with: "")
    switch key {
    case "FREETRIAL": return "freeTrial"
    case "PAYASYGO": return "payAsYouGo"
    case "PAYASYOUGO": return "payAsYouGo"
    case "PAYUPFRONT": return "payUpFront"
    case "ONETIME": return "oneTime"
    default: return raw
    }
}

@available(iOS 17.2, macOS 14.2, *)
func transactionOfferOut(_ offer: Transaction.Offer) -> TransactionOfferOut {
    var period: SubscriptionPeriodOut? = nil
    if #available(iOS 18.4, macOS 15.4, *), let value = offer.period {
        period = periodOut(value)
    }
    return TransactionOfferOut(
        id: offer.id,
        type: transactionOfferType(offer.type),
        paymentMode: offer.paymentMode.map(offerPaymentMode),
        period: period
    )
}

func transactionOfferOut(_ transaction: Transaction) -> TransactionOfferOut? {
    if #available(iOS 17.2, macOS 14.2, *), let offer = transaction.offer {
        return transactionOfferOut(offer)
    }
    let rawID = transaction.offerID
    let id = (rawID?.isEmpty ?? true) ? nil : rawID
    let type = transaction.offerType.map(transactionOfferType)
    let paymentMode = paymentModeFromString(transaction.offerPaymentModeStringRepresentation)
    if id == nil && type == nil && paymentMode == nil {
        return nil
    }
    return TransactionOfferOut(id: id, type: type, paymentMode: paymentMode, period: nil)
}

func ownershipTypeString(_ type: Transaction.OwnershipType) -> String {
    if type == .purchased { return "purchased" }
    if type == .familyShared { return "familyShared" }
    if type.rawValue == "ASSIGNED" { return "assigned" }
    return type.rawValue
}

func normalizeReason(_ raw: String?) -> String? {
    guard let raw, !raw.isEmpty else { return nil }
    switch raw.uppercased() {
    case "PURCHASE": return "purchase"
    case "RENEWAL": return "renewal"
    default: return raw
    }
}

func renewalStateString(_ state: Product.SubscriptionInfo.RenewalState) -> String {
    if state == .subscribed { return "subscribed" }
    if state == .expired { return "expired" }
    if state == .inBillingRetryPeriod { return "inBillingRetryPeriod" }
    if state == .inGracePeriod { return "inGracePeriod" }
    if state == .revoked { return "revoked" }
    return String(state.rawValue)
}

func expirationReasonString(_ reason: Product.SubscriptionInfo.RenewalInfo.ExpirationReason?) -> String? {
    guard let reason else { return nil }
    if reason == .autoRenewDisabled { return "autoRenewDisabled" }
    if reason == .billingError { return "billingError" }
    if reason == .didNotConsentToPriceIncrease { return "didNotConsentToPriceIncrease" }
    if reason == .productUnavailable { return "productUnavailable" }
    if reason == .unknown { return "unknown" }
    if reason.rawValue == 6 { return "unbundled" }
    return String(reason.rawValue)
}

func priceIncreaseStatusString(_ status: Product.SubscriptionInfo.RenewalInfo.PriceIncreaseStatus) -> String {
    switch status {
    case .noIncreasePending: return "noIncreasePending"
    case .pending: return "pending"
    case .agreed: return "agreed"
    }
}

func environmentString(_ transaction: Transaction) -> String? {
    if #available(iOS 16.0, macOS 13.0, *) {
        return transaction.environment.rawValue
    }
    return transaction.environmentStringRepresentation
}

func transactionStorefront(_ transaction: Transaction) -> String? {
    let code: String
    if #available(iOS 17.0, macOS 14.0, *) {
        code = transaction.storefront.countryCode
    } else {
        code = transaction.storefrontCountryCode
    }
    return code.isEmpty ? nil : code
}

func transactionPrice(_ transaction: Transaction) -> String? {
    transaction.price.map(priceString)
}

func transactionCurrency(_ transaction: Transaction) -> String? {
    if #available(iOS 16.0, macOS 13.0, *) {
        return transaction.currency?.identifier
    }
    return transaction.currencyCode
}

func transactionReason(_ transaction: Transaction) -> String? {
    if #available(iOS 17.0, macOS 14.0, *) {
        return normalizeReason(transaction.reason.rawValue)
    }
    return normalizeReason(transaction.reasonStringRepresentation)
}

func revocationReasonString(_ reason: Transaction.RevocationReason?) -> String? {
    guard let reason else { return nil }
    if reason == .developerIssue { return "developerIssue" }
    if reason == .other { return "other" }
    if reason.rawValue == 2 { return "upgradedToBundle" }
    return String(reason.rawValue)
}

func transactionOut(_ transaction: Transaction) -> TransactionOut {
    TransactionOut(
        id: String(transaction.id),
        originalId: String(transaction.originalID),
        webOrderLineItemId: transaction.webOrderLineItemID,
        productId: transaction.productID,
        subscriptionGroupId: transaction.subscriptionGroupID,
        appBundleId: transaction.appBundleID,
        productType: productTypeString(transaction.productType),
        purchaseDateMs: ms(transaction.purchaseDate),
        originalPurchaseDateMs: ms(transaction.originalPurchaseDate),
        expirationDateMs: transaction.expirationDate.map(ms),
        revocationDateMs: transaction.revocationDate.map(ms),
        revocationReason: revocationReasonString(transaction.revocationReason),
        isUpgraded: transaction.isUpgraded,
        purchasedQuantity: UInt32(max(0, transaction.purchasedQuantity)),
        ownershipType: ownershipTypeString(transaction.ownershipType),
        transactionReason: transactionReason(transaction),
        offer: transactionOfferOut(transaction),
        appAccountToken: transaction.appAccountToken?.uuidString.lowercased(),
        storefront: transactionStorefront(transaction),
        price: transactionPrice(transaction),
        currencyCode: transactionCurrency(transaction),
        environment: environmentString(transaction),
        signedDateMs: ms(transaction.signedDate)
    )
}

func verificationErrorCode<T>(_ error: VerificationResult<T>.VerificationError) -> String {
    switch error {
    case .revokedCertificate: return "revokedCertificate"
    case .invalidCertificateChain: return "invalidCertificateChain"
    case .invalidDeviceVerification: return "invalidDeviceVerification"
    case .invalidEncoding: return "invalidEncoding"
    case .invalidSignature: return "invalidSignature"
    case .missingRequiredProperties: return "missingRequiredProperties"
    @unknown default: return "other"
    }
}

func verificationErrorOut<T>(_ error: VerificationResult<T>.VerificationError) -> VerificationErrorOut {
    VerificationErrorOut(code: verificationErrorCode(error), message: error.localizedDescription)
}

func transactionVerification(_ result: VerificationResult<Transaction>) -> VerificationOut<TransactionOut> {
    let payload = transactionOut(result.unsafePayloadValue)
    let jws = result.jwsRepresentation
    let signedDateMs = ms(result.signedDate)
    switch result {
    case .verified:
        return VerificationOut(payload: payload, verified: true, jws: jws, signedDateMs: signedDateMs, error: nil)
    case .unverified(_, let error):
        return VerificationOut(payload: payload, verified: false, jws: jws, signedDateMs: signedDateMs, error: verificationErrorOut(error))
    }
}

func renewalInfoOut(_ info: Product.SubscriptionInfo.RenewalInfo) -> RenewalInfoOut {
    let offer: TransactionOfferOut?
    if #available(iOS 18.0, macOS 15.0, *), let typed = info.offer {
        offer = transactionOfferOut(typed)
    } else {
        let rawID = info.offerID
        let id = (rawID?.isEmpty ?? true) ? nil : rawID
        let type = info.offerType.map(transactionOfferType)
        let paymentMode = paymentModeFromString(info.offerPaymentModeStringRepresentation)
        if id == nil && type == nil && paymentMode == nil {
            offer = nil
        } else {
            offer = TransactionOfferOut(id: id, type: type, paymentMode: paymentMode, period: nil)
        }
    }
    let currency: String?
    if #available(iOS 16.0, macOS 13.0, *) {
        currency = info.currency?.identifier
    } else {
        currency = info.currencyCode
    }
    return RenewalInfoOut(
        originalTransactionId: String(info.originalTransactionID),
        currentProductId: info.currentProductID,
        willAutoRenew: info.willAutoRenew,
        autoRenewPreference: info.autoRenewPreference,
        expirationReason: expirationReasonString(info.expirationReason),
        priceIncreaseStatus: priceIncreaseStatusString(info.priceIncreaseStatus),
        isInBillingRetry: info.isInBillingRetry,
        gracePeriodExpirationDateMs: info.gracePeriodExpirationDate.map(ms),
        renewalDateMs: info.renewalDate.map(ms),
        renewalPrice: info.renewalPrice.map(priceString),
        currencyCode: currency,
        offer: offer,
        appAccountToken: info.appAccountToken?.uuidString.lowercased(),
        environment: info.environmentStringRepresentation
    )
}

func renewalInfoVerification(_ result: VerificationResult<Product.SubscriptionInfo.RenewalInfo>) -> VerificationOut<RenewalInfoOut> {
    let payload = renewalInfoOut(result.unsafePayloadValue)
    let jws = result.jwsRepresentation
    let signedDateMs = ms(result.signedDate)
    switch result {
    case .verified:
        return VerificationOut(payload: payload, verified: true, jws: jws, signedDateMs: signedDateMs, error: nil)
    case .unverified(_, let error):
        return VerificationOut(payload: payload, verified: false, jws: jws, signedDateMs: signedDateMs, error: verificationErrorOut(error))
    }
}

func subscriptionStatusOut(_ status: Product.SubscriptionInfo.Status) -> SubscriptionStatusOut {
    storeKitTransactionCache.store(status.transaction.unsafePayloadValue)
    return SubscriptionStatusOut(
        state: renewalStateString(status.state),
        transaction: transactionVerification(status.transaction),
        renewalInfo: renewalInfoVerification(status.renewalInfo)
    )
}

@available(iOS 16.0, macOS 13.0, *)
func appTransactionOut(_ transaction: AppTransaction) -> AppTransactionOut {
    #if compiler(>=6.4)
    let revocationDateMs = transaction.revocationDate.map(ms)
    #else
    let revocationDateMs: UInt64? = nil
    #endif
    return AppTransactionOut(
        appId: transaction.appID.map(String.init),
        appTransactionId: transaction.appTransactionID,
        bundleId: transaction.bundleID,
        appVersion: transaction.appVersion,
        appVersionId: transaction.appVersionID.map(String.init),
        originalAppVersion: transaction.originalAppVersion,
        originalPurchaseDateMs: ms(transaction.originalPurchaseDate),
        environment: transaction.environment.rawValue,
        preorderDateMs: transaction.preorderDate.map(ms),
        revocationDateMs: revocationDateMs,
        signedDateMs: ms(transaction.signedDate)
    )
}

@available(iOS 16.0, macOS 13.0, *)
func appTransactionVerification(_ result: VerificationResult<AppTransaction>) -> VerificationOut<AppTransactionOut> {
    let payload = appTransactionOut(result.unsafePayloadValue)
    let jws = result.jwsRepresentation
    let signedDateMs = ms(result.signedDate)
    switch result {
    case .verified:
        return VerificationOut(payload: payload, verified: true, jws: jws, signedDateMs: signedDateMs, error: nil)
    case .unverified(_, let error):
        return VerificationOut(payload: payload, verified: false, jws: jws, signedDateMs: signedDateMs, error: verificationErrorOut(error))
    }
}

final class TransactionCache: @unchecked Sendable {
    private let lock = NSLock()
    private var items: [String: Transaction] = [:]
    private var order: [String] = []
    private let limit = 128

    func store(_ transaction: Transaction) {
        let key = String(transaction.id)
        lock.lock()
        defer { lock.unlock() }
        if items[key] == nil {
            order.append(key)
        }
        items[key] = transaction
        while order.count > limit {
            let oldest = order.removeFirst()
            items.removeValue(forKey: oldest)
        }
    }

    func get(_ id: String) -> Transaction? {
        lock.lock()
        defer { lock.unlock() }
        return items[id]
    }

    func remove(_ id: String) {
        lock.lock()
        defer { lock.unlock() }
        items.removeValue(forKey: id)
        order.removeAll { $0 == id }
    }
}

let storeKitTransactionCache = TransactionCache()

import Foundation
import StoreKit
#if os(iOS)
import UIKit
#endif

enum StoreKitBridge {
    static func handle(method: String, request: String, reply: Reply) {
        if method == "purchase" {
            Task { @MainActor in
                do {
                    let decoded = try decodeRequest(PurchaseRequest.self, request)
                    let result = try await purchase(decoded)
                    reply.send(ok: true, json: try encodeJSON(result))
                } catch {
                    reply.send(ok: false, json: errorEnvelopeJSON(error))
                }
            }
            return
        }
        if method == "refundRequest" {
            Task { @MainActor in
                do {
                    let decoded = try decodeRequest(RefundRequest.self, request)
                    let status = try await requestRefund(decoded)
                    reply.send(ok: true, json: try encodeJSON(status))
                } catch {
                    reply.send(ok: false, json: errorEnvelopeJSON(error))
                }
            }
            return
        }
        Task {
            do {
                let json = try await handleOther(method: method, request: request)
                reply.send(ok: true, json: json)
            } catch {
                reply.send(ok: false, json: errorEnvelopeJSON(error))
            }
        }
    }

    static func handleOther(method: String, request: String) async throws -> String {
        switch method {
        case "products":
            let decoded = try decodeRequest(ProductsRequest.self, request)
            return try encodeJSON(await products(decoded))
        case "finish":
            let decoded = try decodeRequest(FinishRequest.self, request)
            try await finish(decoded)
            return "null"
        case "currentEntitlements":
            return try encodeJSON(await collect(Transaction.currentEntitlements))
        case "all":
            return try encodeJSON(await collect(Transaction.all))
        case "unfinished":
            return try encodeJSON(await collect(Transaction.unfinished))
        case "latest":
            let decoded = try decodeRequest(LatestRequest.self, request)
            return try encodeJSON(await latest(decoded))
        case "subscriptionStatus":
            let decoded = try decodeRequest(SubscriptionStatusRequest.self, request)
            return try encodeJSON(try await subscriptionStatus(decoded))
        case "sync":
            try await AppStore.sync()
            return "null"
        case "storefront":
            return try encodeJSON(try await storefront())
        case "appTransaction":
            let decoded = try decodeRequest(AppTransactionRequest.self, request)
            return try encodeJSON(try await appTransaction(refresh: decoded.refresh ?? false))
        default:
            throw BridgeError("invalidArgument", "unknown method \(method)")
        }
    }

    static func products(_ request: ProductsRequest) async throws -> ProductsResponse {
        let found = try await Product.products(for: request.ids)
        var eligibility: [String: Bool] = [:]
        var output: [ProductOut] = []
        for product in found {
            var subscriptionOut: SubscriptionInfoOut? = nil
            if let subscription = product.subscription {
                let group = subscription.subscriptionGroupID
                let eligible: Bool
                if let known = eligibility[group] {
                    eligible = known
                } else {
                    let value = await Product.SubscriptionInfo.isEligibleForIntroOffer(for: group)
                    eligibility[group] = value
                    eligible = value
                }
                var winBack: [Product.SubscriptionOffer]
                if #available(iOS 18.0, macOS 15.0, *) {
                    winBack = subscription.winBackOffers
                } else {
                    winBack = []
                }
                let pricingOffers: [Product.SubscriptionOffer]
                if #available(iOS 26.4, macOS 26.4, *) {
                    pricingOffers = subscription.pricingTerms.flatMap { $0.subscriptionOffers }
                } else {
                    pricingOffers = []
                }
                let introductory = subscription.introductoryOffer
                    ?? pricingOffers.first { subscriptionOfferType($0.type) == "introductory" }
                let promotional = subscription.promotionalOffers.isEmpty
                    ? pricingOffers.filter { subscriptionOfferType($0.type) == "promotional" }
                    : subscription.promotionalOffers
                if winBack.isEmpty {
                    winBack = pricingOffers.filter { subscriptionOfferType($0.type) == "winBack" }
                }
                subscriptionOut = SubscriptionInfoOut(
                    subscriptionGroupId: group,
                    subscriptionPeriod: periodOut(subscription.subscriptionPeriod),
                    isEligibleForIntroOffer: eligible,
                    introductoryOffer: introductory.map(subscriptionOfferOut),
                    promotionalOffers: promotional.map(subscriptionOfferOut),
                    winBackOffers: winBack.map(subscriptionOfferOut)
                )
            }
            let currency = product.priceFormatStyle.currencyCode
            output.append(
                ProductOut(
                    id: product.id,
                    type: productTypeString(product.type),
                    displayName: product.displayName,
                    description: product.description,
                    price: priceString(product.price),
                    displayPrice: product.displayPrice,
                    currencyCode: currency.isEmpty ? nil : currency,
                    isFamilyShareable: product.isFamilyShareable,
                    subscription: subscriptionOut
                )
            )
        }
        return ProductsResponse(products: output)
    }

    @MainActor
    static func purchase(_ request: PurchaseRequest) async throws -> PurchaseResultOut {
        let productId = request.productId
        let found = try await Product.products(for: [productId])
        guard let product = found.first(where: { $0.id == productId }) else {
            throw BridgeError("productNotFound", "product \(productId) was not found")
        }

        var options = Set<Product.PurchaseOption>()
        if let input = request.options {
            if let quantity = input.quantity {
                options.insert(.quantity(quantity))
            }
            if let token = input.appAccountToken {
                guard let uuid = UUID(uuidString: token) else {
                    throw BridgeError("invalidArgument", "appAccountToken is not a UUID")
                }
                options.insert(.appAccountToken(uuid))
            }
            if let promo = input.promotionalOffer {
                options.formUnion(
                    Product.PurchaseOption.promotionalOffer(promo.offerId, compactJWS: promo.compactJws)
                )
            }
            if let winBackId = input.winBackOfferId {
                if #available(iOS 18.0, macOS 15.0, *) {
                    guard let offer = product.subscription?.winBackOffers.first(where: { $0.id == winBackId }) else {
                        throw Product.PurchaseError.invalidOfferIdentifier
                    }
                    options.insert(.winBackOffer(offer))
                } else {
                    throw BridgeError("unsupported", "win-back offers require iOS 18 or macOS 15")
                }
            }
            if input.simulateAskToBuy == true {
                options.insert(.simulatesAskToBuyInSandbox(true))
            }
        }

        let result = try await product.purchase(options: options)
        switch result {
        case .success(let verification):
            storeKitTransactionCache.store(verification.unsafePayloadValue)
            return .purchased(transactionVerification(verification))
        case .pending:
            return .pending
        case .userCancelled:
            return .cancelled
        @unknown default:
            throw BridgeError("unknown", "unknown purchase result")
        }
    }

    @MainActor
    static func requestRefund(_ request: RefundRequest) async throws -> String {
#if os(iOS)
        guard let id = UInt64(request.transactionId) else {
            throw BridgeError("invalidArgument", "transactionId is not a decimal transaction id")
        }
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        guard
            let scene = scenes.first(where: { $0.activationState == .foregroundActive })
                ?? scenes.first
        else {
            throw BridgeError("unsupported", "no foreground window scene for the refund request")
        }
        do {
            let status = try await Transaction.beginRefundRequest(for: id, in: scene)
            switch status {
            case .success: return "success"
            case .userCancelled: return "userCancelled"
            @unknown default: return "unknown"
            }
        } catch let error as Transaction.RefundRequestError {
            switch error {
            case .duplicateRequest:
                throw BridgeError(
                    "invalidArgument",
                    "a refund request for this transaction is already in progress"
                )
            case .failed:
                throw BridgeError("failed", "the refund request failed")
            @unknown default:
                throw BridgeError("failed", "unknown refund request error")
            }
        }
#else
        throw BridgeError("unsupported", "refund requests require iOS")
#endif
    }

    static func finish(_ request: FinishRequest) async throws {
        let id = request.transactionId
        if let transaction = storeKitTransactionCache.get(id) {
            await transaction.finish()
            storeKitTransactionCache.remove(id)
            return
        }
        // The cache stores every transaction, verified or not; the scans do
        // the same so an unverified transaction can still be finished or
        // recognized as already finished after a restart.
        for await result in Transaction.unfinished {
            let transaction = result.unsafePayloadValue
            if String(transaction.id) == id {
                await transaction.finish()
                storeKitTransactionCache.remove(id)
                return
            }
        }
        for await result in Transaction.all {
            let transaction = result.unsafePayloadValue
            if String(transaction.id) == id {
                storeKitTransactionCache.remove(id)
                return
            }
        }
        throw BridgeError("transactionNotFound", "no transaction \(id)")
    }

    static func collect(_ transactions: Transaction.Transactions) async -> TransactionsResponse {
        var output: [VerificationOut<TransactionOut>] = []
        for await result in transactions {
            storeKitTransactionCache.store(result.unsafePayloadValue)
            output.append(transactionVerification(result))
        }
        return TransactionsResponse(transactions: output)
    }

    static func latest(_ request: LatestRequest) async -> LatestResponse {
        guard let result = await Transaction.latest(for: request.productId) else {
            return LatestResponse(transaction: nil)
        }
        storeKitTransactionCache.store(result.unsafePayloadValue)
        return LatestResponse(transaction: transactionVerification(result))
    }

    static func subscriptionStatus(_ request: SubscriptionStatusRequest) async throws -> SubscriptionStatusResponse {
        let statuses = try await Product.SubscriptionInfo.status(for: request.groupId)
        return SubscriptionStatusResponse(statuses: statuses.map(subscriptionStatusOut))
    }

    static func storefront() async throws -> StorefrontOut {
        guard let current = await Storefront.current else {
            throw StoreKit.StoreKitError.notAvailableInStorefront
        }
        let currency: String?
        if #available(iOS 17.0, macOS 14.0, *) {
            currency = current.currency?.identifier
        } else {
            currency = nil
        }
        return StorefrontOut(countryCode: current.countryCode, id: current.id, currencyCode: currency)
    }

    static func appTransaction(refresh: Bool) async throws -> VerificationOut<AppTransactionOut> {
        if #available(iOS 16.0, macOS 13.0, *) {
            let result: VerificationResult<AppTransaction>
            if refresh {
                result = try await AppTransaction.refresh()
            } else {
                result = try await AppTransaction.shared
            }
            return appTransactionVerification(result)
        }
        throw BridgeError("unsupported", "AppTransaction requires iOS 16 or macOS 13")
    }
}

import Foundation
import StoreKit

func check(_ condition: Bool, _ message: String) {
    if !condition {
        FileHandle.standardError.write(Data("FAIL: \(message)\n".utf8))
        exit(1)
    }
}

@main
struct SwiftMappingTests {
    static func main() {
        check(subscriptionOfferType(.introductory) == "introductory", "offer introductory")
        check(subscriptionOfferType(.promotional) == "promotional", "offer promotional")
        check(subscriptionPaymentMode(.freeTrial) == "freeTrial", "mode freeTrial")
        check(subscriptionPaymentMode(.payAsYouGo) == "payAsYouGo", "mode payAsYouGo")
        check(paymentModeFromString("FREE_TRIAL") == "freeTrial", "legacy free trial")
        check(paymentModeFromString("PAY_AS_YOU_GO") == "payAsYouGo", "legacy pay as you go")
        check(paymentModeFromString("PAY_UP_FRONT") == "payUpFront", "legacy pay up front")
        check(paymentModeFromString("ONE_TIME") == "oneTime", "legacy one time")
        check(paymentModeFromString("custom") == "custom", "legacy custom")
        check(paymentModeFromString(nil) == nil, "legacy nil")

        check(transactionOfferType(.introductory) == "introductory", "tx offer introductory")
        check(transactionOfferType(.promotional) == "promotional", "tx offer promotional")
        check(transactionOfferType(.code) == "code", "tx offer code")
        check(transactionOfferType(.winBack) == "winBack", "tx offer winBack")
        check(transactionOfferType(Transaction.OfferType(rawValue: 5)) == "retention", "tx offer retention")
        check(transactionOfferType(Transaction.OfferType(rawValue: 99)) == "99", "tx offer unknown raw")

        check(renewalStateString(.subscribed) == "subscribed", "state subscribed")
        check(renewalStateString(.expired) == "expired", "state expired")
        check(renewalStateString(.inBillingRetryPeriod) == "inBillingRetryPeriod", "state retry")
        check(renewalStateString(.inGracePeriod) == "inGracePeriod", "state grace")
        check(renewalStateString(.revoked) == "revoked", "state revoked")
        check(renewalStateString(Product.SubscriptionInfo.RenewalState(rawValue: 99)) == "99", "state unknown raw")

        check(expirationReasonString(.autoRenewDisabled) == "autoRenewDisabled", "reason auto renew")
        check(expirationReasonString(.billingError) == "billingError", "reason billing")
        check(expirationReasonString(.didNotConsentToPriceIncrease) == "didNotConsentToPriceIncrease", "reason price")
        check(expirationReasonString(.productUnavailable) == "productUnavailable", "reason unavailable")
        check(expirationReasonString(.unknown) == "unknown", "reason unknown")
        check(expirationReasonString(Product.SubscriptionInfo.RenewalInfo.ExpirationReason(rawValue: 6)) == "unbundled", "reason unbundled")
        check(expirationReasonString(Product.SubscriptionInfo.RenewalInfo.ExpirationReason(rawValue: 99)) == "99", "reason unknown raw")
        check(expirationReasonString(nil) == nil, "reason nil")

        check(normalizeReason("PURCHASE") == "purchase", "reason purchase")
        check(normalizeReason("RENEWAL") == "renewal", "reason renewal")
        check(normalizeReason("other") == "other", "reason other")
        check(normalizeReason(nil) == nil, "reason nil")
        check(ms(Date(timeIntervalSince1970: 1.7)) == 1700, "ms")
        check(priceString(Decimal(string: "38.90")!) == "38.9", "price string")

        let network = errorEnvelopeJSON(StoreKit.StoreKitError.networkError(URLError(.notConnectedToInternet)))
        check(network.contains("\"domain\":\"StoreKitError\""), "network domain: \(network)")
        check(network.contains("\"name\":\"networkError\""), "network name: \(network)")
        check(network.contains("\"code\":-1009"), "network code: \(network)")
        check(network.contains("\"nsDomain\":\"NSURLErrorDomain\""), "network nsDomain: \(network)")

        let system = errorEnvelopeJSON(StoreKit.StoreKitError.systemError(URLError(.timedOut)))
        check(system.contains("\"name\":\"systemError\""), "system name: \(system)")
        check(system.contains("\"code\":-1001"), "system code: \(system)")
        check(system.contains("\"nsDomain\":\"NSURLErrorDomain\""), "system nsDomain: \(system)")

        let buy = errorEnvelopeJSON(Product.PurchaseError.invalidQuantity)
        check(buy.contains("\"domain\":\"PurchaseError\""), "purchase domain: \(buy)")
        check(buy.contains("\"name\":\"invalidQuantity\""), "purchase name: \(buy)")

        let bare = errorEnvelopeJSON(URLError(.notConnectedToInternet))
        check(bare.contains("\"domain\":\"NSURLErrorDomain\""), "bare url domain: \(bare)")
        check(bare.contains("\"code\":-1009"), "bare url code: \(bare)")

        let verification = verificationErrorOut(VerificationResult<Transaction>.VerificationError.invalidSignature)
        check(verification.code == "invalidSignature", "verification code: \(verification.code)")
        check(!verification.message.isEmpty && verification.message != "invalidSignature", "verification message: \(verification.message)")

        print("swift mapping tests passed")
    }
}

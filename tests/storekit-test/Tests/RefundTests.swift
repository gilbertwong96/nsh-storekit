import StoreKit
import StoreKitTest
import XCTest

private actor UpdateCollector {
    private var revoked: Transaction?

    func set(_ transaction: Transaction) {
        revoked = transaction
    }

    func get() -> Transaction? {
        revoked
    }
}

private func firstRevocation(
    matching productID: String,
    timeout: TimeInterval = 5
) async -> Transaction? {
    let collector = UpdateCollector()
    let updates = Task {
        for await result in Transaction.updates {
            guard case .verified(let transaction) = result,
                  transaction.productID == productID,
                  transaction.revocationDate != nil
            else { continue }
            await collector.set(transaction)
        }
    }
    defer { updates.cancel() }
    let deadline = Date().addingTimeInterval(timeout)
    while Date() < deadline {
        if let transaction = await collector.get() {
            return transaction
        }
        try? await Task.sleep(nanoseconds: 100_000_000)
    }
    return nil
}

final class RefundTests: XCTestCase {
    func testRefundEmitsRevocationAndRemovesEntitlement() async throws {
        let url = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent()
            .deletingLastPathComponent()
            .appendingPathComponent("Fixtures/refund.storekit")
        let session = try SKTestSession(contentsOf: url)
        session.disableDialogs = true
        session.clearTransactions()

        let collectorReady = expectation(description: "update listener ready")
        let collector = UpdateCollector()
        let updates = Task {
            collectorReady.fulfill()
            for await result in Transaction.updates {
                guard case .verified(let transaction) = result,
                      transaction.productID == "pro_unlock",
                      transaction.revocationDate != nil
                else { continue }
                await collector.set(transaction)
            }
        }
        XCTAssertEqual(XCTWaiter().wait(for: [collectorReady], timeout: 1), .completed)
        defer { updates.cancel() }

        let transaction = try await session.buyProduct(identifier: "pro_unlock")
        XCTAssertEqual(transaction.productID, "pro_unlock")
        XCTAssertNil(transaction.revocationDate)

        try session.refundTransaction(identifier: UInt(transaction.id))

        var revoked: Transaction?
        let deadline = Date().addingTimeInterval(5)
        while Date() < deadline {
            revoked = await collector.get()
            if revoked != nil { break }
            try await Task.sleep(nanoseconds: 100_000_000)
        }
        let refunded = try XCTUnwrap(revoked, "refund did not deliver a revoked transaction")
        XCTAssertNotNil(refunded.revocationDate)

        let mapped = transactionOut(refunded)
        XCTAssertNotNil(mapped.revocationDateMs)
        XCTAssertEqual(mapped.revocationReason, "other")

        let verification = transactionVerification(VerificationResult<Transaction>.verified(refunded))
        XCTAssertTrue(verification.verified)
        XCTAssertNotNil(verification.payload.revocationDateMs)
        XCTAssertEqual(verification.payload.revocationReason, "other")

        var current: [UInt64] = []
        for await entitlement in Transaction.currentEntitlements {
            if case .verified(let item) = entitlement {
                current.append(item.id)
            }
        }
        XCTAssertFalse(current.contains(transaction.id))

        var latestRevoked = false
        for await result in Transaction.all {
            if case .verified(let item) = result,
               item.id == transaction.id,
               item.revocationDate != nil {
                latestRevoked = true
                break
            }
        }
        XCTAssertTrue(latestRevoked, "refunded transaction should stay in Transaction.all with revocationDate")
    }
}

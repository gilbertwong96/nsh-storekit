import Darwin
import Foundation
import StoreKit

public typealias NshStoreKitCallback = @convention(c) (UnsafeMutableRawPointer?, Int32, UnsafePointer<CChar>?) -> Void
public typealias NshStoreKitEvent = @convention(c) (UnsafePointer<CChar>?) -> Void

final class Reply: @unchecked Sendable {
    private let context: UnsafeMutableRawPointer?
    private let callback: NshStoreKitCallback

    init(context: UnsafeMutableRawPointer?, callback: NshStoreKitCallback) {
        self.context = context
        self.callback = callback
    }

    func send(ok: Bool, json: String) {
        let code: Int32 = ok ? 1 : 0
        json.withCString { pointer in
            callback(context, code, pointer)
        }
    }
}

@_cdecl("nsh_storekit_available")
public func nsh_storekit_available() -> Int32 {
    1
}

@_cdecl("nsh_storekit_can_make_payments")
public func nsh_storekit_can_make_payments() -> Int32 {
    AppStore.canMakePayments ? 1 : 0
}

@_cdecl("nsh_storekit_device_verification_id")
public func nsh_storekit_device_verification_id() -> UnsafeMutablePointer<CChar>? {
    guard let id = AppStore.deviceVerificationID else { return nil }
    return strdup(id.uuidString)
}

@_cdecl("nsh_storekit_free_string")
public func nsh_storekit_free_string(_ pointer: UnsafeMutablePointer<CChar>?) {
    guard let pointer else { return }
    free(pointer)
}

@_cdecl("nsh_storekit_call")
public func nsh_storekit_call(
    _ method: UnsafePointer<CChar>?,
    _ request: UnsafePointer<CChar>?,
    _ callback: NshStoreKitCallback?,
    _ context: UnsafeMutableRawPointer?
) {
    guard let callback else { return }
    let methodName = method.map { String(cString: $0) } ?? ""
    let requestJSON = request.map { String(cString: $0) } ?? ""
    let reply = Reply(context: context, callback: callback)
    StoreKitBridge.handle(method: methodName, request: requestJSON, reply: reply)
}

private let updatesLock = NSLock()
private var updatesStarted = false

@_cdecl("nsh_storekit_start_updates")
public func nsh_storekit_start_updates(_ callback: NshStoreKitEvent?) {
    guard let callback else { return }
    updatesLock.lock()
    let start = !updatesStarted
    if start {
        updatesStarted = true
    }
    updatesLock.unlock()
    guard start else { return }

    Task.detached {
        for await result in Transaction.updates {
            storeKitTransactionCache.store(result.unsafePayloadValue)
            let update = TransactionUpdateOut(transaction: transactionVerification(result))
            guard let json = try? encodeJSON(update) else { continue }
            json.withCString { pointer in
                callback(pointer)
            }
        }
    }
}

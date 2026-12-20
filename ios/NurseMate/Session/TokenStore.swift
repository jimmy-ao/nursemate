import Foundation
import Security

@MainActor
protocol TokenStore {
    func load() -> String?
    func save(_ token: String) throws
    func clear()
}

/// Keeps the session token in this device's Keychain. It is never synced to
/// iCloud or restored to another device.
struct KeychainTokenStore: TokenStore {
    struct SaveError: Error {}

    private var query: [CFString: Any] {
        [
            kSecClass: kSecClassGenericPassword,
            kSecAttrService: "com.archnops.nursemate.session",
            kSecAttrAccount: "token",
            kSecAttrSynchronizable: false
        ]
    }

    func load() -> String? {
        var lookup = query
        lookup[kSecReturnData] = true
        var result: CFTypeRef?
        guard SecItemCopyMatching(lookup as CFDictionary, &result) == errSecSuccess,
              let data = result as? Data
        else { return nil }
        return String(data: data, encoding: .utf8)
    }

    func save(_ token: String) throws {
        clear()
        var item = query
        item[kSecValueData] = Data(token.utf8)
        item[kSecAttrAccessible] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        guard SecItemAdd(item as CFDictionary, nil) == errSecSuccess else { throw SaveError() }
    }

    func clear() {
        SecItemDelete(query as CFDictionary)
    }
}

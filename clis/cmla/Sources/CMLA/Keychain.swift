import Foundation
import Security

enum KeychainStore {
    private static var item: [String: Any] {
        [kSecClass as String: kSecClassGenericPassword,
         kSecAttrService as String: "com.pangyo.cmla",
         kSecAttrAccount as String: "rca-device"]
    }

    static func load() -> IngestClient? {
        var query = item
        query[kSecReturnData as String] = true
        var result: CFTypeRef?
        guard SecItemCopyMatching(query as CFDictionary, &result) == errSecSuccess,
              let data = result as? Data else { return nil }
        return try? JSONDecoder().decode(IngestClient.self, from: data)
    }

    static func save(_ device: IngestClient?) throws {
        guard let device else {
            let status = SecItemDelete(item as CFDictionary)
            guard status == errSecSuccess || status == errSecItemNotFound else { throw IngestClient.Failure.invalid }
            return
        }
        let data = try JSONEncoder().encode(device)
        let update = [kSecValueData as String: data]
        var status = SecItemUpdate(item as CFDictionary, update as CFDictionary)
        if status == errSecItemNotFound {
            status = SecItemAdd(item.merging(update) { _, value in value } as CFDictionary, nil)
        }
        guard status == errSecSuccess else { throw IngestClient.Failure.invalid }
    }
}

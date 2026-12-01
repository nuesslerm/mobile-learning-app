import Foundation
import SystemConfiguration

struct ProxyError: LocalizedError {
    let reason: String
    var errorDescription: String? { reason }
    init(_ reason: String) { self.reason = reason }
}

let proxyKeys = [
    kSCPropNetProxiesHTTPEnable as String, kSCPropNetProxiesHTTPProxy as String,
    kSCPropNetProxiesHTTPPort as String, kSCPropNetProxiesHTTPSEnable as String,
    kSCPropNetProxiesHTTPSProxy as String, kSCPropNetProxiesHTTPSPort as String,
]

func networkProxy(serviceName: String, next: [String: Any]?) throws -> [String: Any] {
    guard let prefs = SCPreferencesCreate(nil, "wf ios proxy" as CFString, nil) else {
        throw ProxyError("Cannot open macOS network preferences: \(SCError())")
    }
    if next != nil, !SCPreferencesLock(prefs, true) {
        throw ProxyError("Cannot lock macOS network preferences: \(SCError())")
    }
    defer {
        if next != nil { SCPreferencesUnlock(prefs) }
    }
    SCPreferencesSynchronize(prefs)
    guard let services = SCNetworkServiceCopyAll(prefs) as? [SCNetworkService] else {
        throw ProxyError("Cannot read macOS network services: \(SCError())")
    }
    let targets = services.filter { service in
        (SCNetworkServiceGetName(service) as String?)?.caseInsensitiveCompare(serviceName) == .orderedSame
    }
    guard targets.count == 1, let service = targets.first,
          let proxies = SCNetworkServiceCopyProtocol(service, kSCNetworkProtocolTypeProxies) else {
        throw ProxyError("Expected one Mac network service named \(serviceName) with a Proxies configuration")
    }
    var config = (SCNetworkProtocolGetConfiguration(proxies) as? [String: Any]) ?? [:]
    if let next {
        for key in proxyKeys { config[key] = next[key] }
        guard SCNetworkProtocolSetConfiguration(proxies, config as CFDictionary),
              SCPreferencesCommitChanges(prefs), SCPreferencesApplyChanges(prefs) else {
            let status = SCError()
            throw ProxyError("Cannot apply macOS proxy changes: \(status) (\(String(cString: SCErrorString(status))))")
        }
    }
    return config.filter { proxyKeys.contains($0.key) }
}

do {
    let args = CommandLine.arguments
    let data = FileHandle.standardInput.readDataToEndOfFile()
    let next = data.isEmpty ? nil : try JSONSerialization.jsonObject(with: data) as? [String: Any]
    guard data.isEmpty || next != nil else { throw ProxyError("Invalid Mac proxy snapshot") }
    let result = try networkProxy(serviceName: args[1], next: next)
    let body = try JSONSerialization.data(withJSONObject: result, options: [.sortedKeys])
    print(String(decoding: body, as: UTF8.self))
} catch {
    FileHandle.standardError.write(Data("\(error.localizedDescription)\n".utf8))
    exit(1)
}

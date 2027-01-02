import AppKit

if CommandLine.arguments.dropFirst().first == "--pair-stdin" {
    guard CommandLine.arguments.count == 3, let password = readLine(), !password.isEmpty else { exit(2) }
    Task {
        do {
            let client = try await IngestClient.pair(CommandLine.arguments[2], credential: password, password: true)
            _ = try await client.destination()
            try KeychainStore.save(client)
            exit(0)
        } catch {
            FileHandle.standardError.write(Data("Could not verify or store Reader credentials.\n".utf8))
            exit(1)
        }
    }
    dispatchMain()
}

let app = NSApplication.shared
let delegate = AppDelegate()
app.delegate = delegate
app.setActivationPolicy(.accessory)
app.run()

import Foundation

enum SettingsStore {
    private static let defaults = UserDefaults.standard

    private enum Key {
        static let shortcut = "shortcutCombo"
        static let includeAX = "includeFrontmostAppText"
        static let ingestEndpoint = "ingestEndpoint"
        static let didPromptScreenRecording = "didPromptScreenRecording"
    }

    static func loadShortcut() -> KeyCombo {
        guard
            let data = defaults.data(forKey: Key.shortcut),
            let combo = try? JSONDecoder().decode(KeyCombo.self, from: data)
        else {
            return .default
        }
        return combo
    }

    static func saveShortcut(_ combo: KeyCombo) {
        if let data = try? JSONEncoder().encode(combo) {
            defaults.set(data, forKey: Key.shortcut)
        }
    }

    static var includeAX: Bool {
        get { defaults.bool(forKey: Key.includeAX) }
        set { defaults.set(newValue, forKey: Key.includeAX) }
    }

    static var ingestEndpoint: String {
        get { defaults.string(forKey: Key.ingestEndpoint) ?? "" }
        set { defaults.set(newValue, forKey: Key.ingestEndpoint) }
    }

    static var didPromptScreenRecording: Bool {
        get { defaults.bool(forKey: Key.didPromptScreenRecording) }
        set { defaults.set(newValue, forKey: Key.didPromptScreenRecording) }
    }
}

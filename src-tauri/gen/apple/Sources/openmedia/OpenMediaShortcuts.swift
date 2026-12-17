import AppIntents
import Foundation

// Siri, Shortcuts and Spotlight. The shell publishes the saved favorites and focus modes (ids and
// short names only) into the shared container; these intents list them and hand the choice back by
// leaving a short-lived note there, which only this app and its own intents can write, so another app
// cannot ask for anything by opening a link. The intent brings the app to the front and the shell picks
// the note up. What the settings lock protects stays protected: the shell applies a mode through the
// same write the settings screen makes and reports what the lock refused.

private let shortcutGroupID = "group.surf.openmedia.widgets"

private struct ShortcutEntry: Decodable {
    let id: String
    let name: String
}

private struct ShortcutList: Decodable {
    let favorites: [ShortcutEntry]
    let focusModes: [ShortcutEntry]
}

private func container() -> URL? {
    FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: shortcutGroupID)
}

private func publishedList() -> ShortcutList {
    guard
        let url = container()?.appendingPathComponent("shortcuts.json"),
        let data = try? Data(contentsOf: url),
        let list = try? JSONDecoder().decode(ShortcutList.self, from: data)
    else {
        return ShortcutList(favorites: [], focusModes: [])
    }
    return list
}

private enum ShortcutFailure: Error, CustomLocalizedStringResourceConvertible {
    case unavailable

    var localizedStringResource: LocalizedStringResource {
        "OpenMedia could not pass this on to the app."
    }
}

private func leaveNote(kind: String, id: String) throws {
    guard let url = container()?.appendingPathComponent("pending-shortcut.json") else {
        throw ShortcutFailure.unavailable
    }
    let note: [String: Any] = ["kind": kind, "id": id, "at": Date().timeIntervalSince1970]
    try JSONSerialization.data(withJSONObject: note).write(to: url, options: .atomic)
    // If the app is already open, tell it now instead of leaving it to find the note later.
    NotificationCenter.default.post(name: Notification.Name("surf.openmedia.shortcut-note"), object: nil)
}

struct FavoriteEntity: AppEntity {
    static let typeDisplayRepresentation = TypeDisplayRepresentation(name: "Favorite")
    static let defaultQuery = FavoriteQuery()
    let id: String
    let name: String
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(name)") }
}

struct FavoriteQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [FavoriteEntity] {
        publishedList().favorites
            .filter { identifiers.contains($0.id) }
            .map { FavoriteEntity(id: $0.id, name: $0.name) }
    }

    func suggestedEntities() async throws -> [FavoriteEntity] {
        publishedList().favorites.map { FavoriteEntity(id: $0.id, name: $0.name) }
    }
}

struct FocusModeEntity: AppEntity {
    static let typeDisplayRepresentation = TypeDisplayRepresentation(name: "Focus mode")
    static let defaultQuery = FocusModeQuery()
    let id: String
    let name: String
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(name)") }
}

struct FocusModeQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [FocusModeEntity] {
        publishedList().focusModes
            .filter { identifiers.contains($0.id) }
            .map { FocusModeEntity(id: $0.id, name: $0.name) }
    }

    func suggestedEntities() async throws -> [FocusModeEntity] {
        publishedList().focusModes.map { FocusModeEntity(id: $0.id, name: $0.name) }
    }
}

struct OpenFavoriteIntent: AppIntent {
    static let title: LocalizedStringResource = "Open favorite"
    static let description = IntentDescription("Opens one of your saved favorites in OpenMedia.")
    static let openAppWhenRun = true

    @Parameter(title: "Favorite")
    var favorite: FavoriteEntity

    func perform() async throws -> some IntentResult {
        try leaveNote(kind: "favorite", id: favorite.id)
        return .result()
    }
}

struct ApplyFocusModeIntent: AppIntent {
    static let title: LocalizedStringResource = "Apply focus mode"
    static let description = IntentDescription(
        "Applies one of your focus modes. Settings your usage lock protects stay as they are.")
    static let openAppWhenRun = true

    @Parameter(title: "Focus mode")
    var mode: FocusModeEntity

    func perform() async throws -> some IntentResult {
        try leaveNote(kind: "focus", id: mode.id)
        return .result()
    }
}

struct OpenMediaShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: OpenFavoriteIntent(),
            phrases: ["Open a favorite in \(.applicationName)"],
            shortTitle: "Open favorite",
            systemImageName: "star"
        )
        AppShortcut(
            intent: ApplyFocusModeIntent(),
            phrases: ["Apply a focus mode in \(.applicationName)"],
            shortTitle: "Apply focus mode",
            systemImageName: "moon"
        )
    }
}

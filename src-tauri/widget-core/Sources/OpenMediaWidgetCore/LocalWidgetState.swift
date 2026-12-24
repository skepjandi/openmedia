import Foundation

/// What a tap on a local widget does. The same three operations the app's reducer has
/// (`LocalWidgetAction` in `local_widgets.rs`); `shared/widget-state-vectors.json` holds the cases
/// every platform must agree on.
public enum LocalWidgetAction: Equatable, Sendable {
    case increment(counterId: String)
    case decrement(counterId: String)
    case toggle(itemId: String)
    case reset
}

public enum LocalWidgetError: Error, Equatable {
    /// The id is not one of the widget's, or the action does not fit its kind.
    case refused
}

/// One widget's action state, as `widgets-state.json` keeps it.
public struct LocalWidgetState: Codable, Equatable, Sendable {
    public var counters: [String: Int64]
    public var checked: [String]
    public var periodKey: String?

    public init(counters: [String: Int64] = [:], checked: [String] = [], periodKey: String? = nil) {
        self.counters = counters
        self.checked = checked.sorted()
        self.periodKey = periodKey
    }

    public init(from decoder: Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        counters = try values.decodeIfPresent([String: Int64].self, forKey: .counters) ?? [:]
        checked = (try values.decodeIfPresent([String].self, forKey: .checked) ?? []).sorted()
        periodKey = try values.decodeIfPresent(String.self, forKey: .periodKey)
    }
}

public struct WidgetsStateFile: Codable, Equatable, Sendable {
    public var schema: Int
    public var widgets: [String: LocalWidgetState]

    public init(schema: Int = 1, widgets: [String: LocalWidgetState] = [:]) {
        self.schema = schema
        self.widgets = widgets
    }
}

/// The part of a local widget the reducer needs. The home-screen side has no widget definition,
/// only the snapshot entry, so it is built from that (`init(entry:)`).
public struct LocalWidgetSpec: Equatable, Sendable {
    public enum Kind: Equatable, Sendable { case counter, checklist, countdown }

    public var kind: Kind
    public var counterSteps: [String: Int64]
    public var itemIds: Set<String>
    public var resetEvery: String

    public init(kind: Kind, counterSteps: [String: Int64] = [:], itemIds: Set<String> = [], resetEvery: String = "never") {
        self.kind = kind
        self.counterSteps = counterSteps
        self.itemIds = itemIds
        self.resetEvery = resetEvery
    }

    public init?(entry: Widget) {
        guard entry.collectorId == "local" else { return nil }
        switch entry.template {
        case "counter":
            var steps: [String: Int64] = [:]
            for tile in entry.tiles ?? [] { if let id = tile.id { steps[id] = tile.step ?? 1 } }
            self.init(kind: .counter, counterSteps: steps, resetEvery: entry.resetEvery ?? "never")
        case "checklist":
            self.init(kind: .checklist, itemIds: Set((entry.rows ?? []).compactMap(\.id)), resetEvery: entry.resetEvery ?? "never")
        default:
            return nil
        }
    }
}

public enum LocalWidgetReducer {
    /// The seconds a clock on the wall shows at `date`, so a day or week ends at local midnight.
    public static func localSeconds(at date: Date, in zone: TimeZone = .current) -> Int64 {
        Int64(date.timeIntervalSince1970.rounded(.down)) + Int64(zone.secondsFromGMT(for: date))
    }

    /// The key of the period `now` (`localSeconds`) is in, as the app computes it.
    public static func resetKey(_ resetEvery: String, now: Int64) -> String {
        let day = floorDiv(now, 86_400)
        switch resetEvery {
        case "day": return "day:\(day)"
        case "week": return "week:\(floorDiv(day + 3, 7))"
        default: return ""
        }
    }

    /// What the widget shows now: state from an earlier period reads as empty.
    public static func effective(_ state: LocalWidgetState?, spec: LocalWidgetSpec, now: Int64) -> LocalWidgetState {
        let state = state ?? LocalWidgetState()
        if spec.resetEvery != "never", spec.kind != .countdown, state.periodKey != resetKey(spec.resetEvery, now: now) {
            return LocalWidgetState()
        }
        return state
    }

    public static func apply(
        _ file: inout WidgetsStateFile,
        widgetId: String,
        spec: LocalWidgetSpec,
        action: LocalWidgetAction,
        now: Int64
    ) throws {
        guard spec.kind != .countdown else { throw LocalWidgetError.refused }
        var state = file.widgets[widgetId] ?? LocalWidgetState()
        let key = resetKey(spec.resetEvery, now: now)
        if spec.resetEvery != "never", state.periodKey != key {
            state = LocalWidgetState(periodKey: key)
        }
        switch (spec.kind, action) {
        case (.counter, .increment(let id)), (.counter, .decrement(let id)):
            guard let step = spec.counterSteps[id] else { throw LocalWidgetError.refused }
            var delta = step
            if case .decrement = action { delta = step == Int64.min ? Int64.max : -step }
            let current = state.counters[id] ?? 0
            let (sum, overflow) = current.addingReportingOverflow(delta)
            state.counters[id] = overflow ? (delta < 0 ? Int64.min : Int64.max) : sum
        case (.checklist, .toggle(let id)):
            guard spec.itemIds.contains(id) else { throw LocalWidgetError.refused }
            var checked = Set(state.checked)
            if checked.remove(id) == nil { checked.insert(id) }
            state.checked = checked.sorted()
        case (.counter, .reset), (.checklist, .reset):
            state = LocalWidgetState(periodKey: key)
        default:
            throw LocalWidgetError.refused
        }
        file.schema = 1
        file.widgets[widgetId] = state
    }

    private static func floorDiv(_ value: Int64, _ divisor: Int64) -> Int64 {
        let quotient = value / divisor
        return (value % divisor != 0 && (value < 0) != (divisor < 0)) ? quotient - 1 : quotient
    }
}

extension WidgetSnapshot {
    /// Rewrites one local widget's numbers and ticks from `state`, the way the app's snapshot
    /// builder would, so a tap with the app closed shows at once and the next app run agrees.
    public mutating func applyLocalState(widgetId: String, file: WidgetsStateFile, now: Int64) {
        guard let index = widgets.firstIndex(where: { $0.collectorId == "local" && $0.widgetId == widgetId }),
              let spec = LocalWidgetSpec(entry: widgets[index]) else { return }
        let state = LocalWidgetReducer.effective(file.widgets[widgetId], spec: spec, now: now)
        var entry = widgets[index]
        if spec.kind == .counter {
            entry.tiles = entry.tiles?.map { tile in
                var tile = tile
                tile.value = String(tile.id.flatMap { state.counters[$0] } ?? 0)
                return tile
            }
        } else {
            let checked = Set(state.checked)
            entry.rows = entry.rows?.map { row in
                var row = row
                let isChecked = row.id.map(checked.contains) ?? false
                row.checked = isChecked
                row.value = isChecked ? "Done" : "Open"
                return row
            }
        }
        widgets[index] = entry
    }
}

import Foundation

public struct WidgetSnapshot: Codable, Sendable {
    public struct Choice: Codable, Hashable, Sendable {
        public let collectorId: String
        public let widgetId: String

        public init(collectorId: String, widgetId: String) {
            self.collectorId = collectorId
            self.widgetId = widgetId
        }
    }

    public let schema: Int
    public let generatedAt: Int64
    public let `default`: Choice?
    public internal(set) var widgets: [Widget]

    public func selection(_ choice: Choice?) -> Widget? {
        guard let choice = choice ?? `default` else { return nil }
        return widgets.first { $0.collectorId == choice.collectorId && $0.widgetId == choice.widgetId }
    }
}

public struct Widget: Codable, Identifiable, Sendable {
    public struct Delta: Codable, Sendable {
        public let text: String
        public let tone: String
    }

    public struct Headline: Codable, Sendable {
        public let label: String
        public let value: String
        public let unit: String?
        public let delta: Delta?
    }

    /// The look the widget asked for, every part filled in by the Rust side: an accent name
    /// (`auto` or one of `WidgetAccents`), `comfortable` or `compact`, `default` or `transparent`.
    public struct Theme: Codable, Sendable {
        public let accent: String
        public let density: String
        public let background: String
    }

    /// `progress`: how full the gauge is (0 to 1) and whether it is drawn as a `bar` or a `ring`.
    public struct Gauge: Codable, Sendable {
        public let fraction: Double
        public let style: String
    }

    public struct Tile: Codable, Sendable {
        public let id: String?
        public let label: String
        public internal(set) var value: String
        public let unit: String?
        public let delta: Delta?
        public let goal: Int64?
        /// A counter's step: what one tap adds.
        public let step: Int64?
    }

    public struct Row: Codable, Sendable {
        public let id: String?
        public let title: String
        public let subtitle: String?
        public internal(set) var value: String?
        public let delta: Delta?
        public internal(set) var checked: Bool?
        public let openTarget: String?
    }

    public let collectorId: String
    public let collectorName: String
    public let widgetId: String
    public let name: String
    public let template: String
    public let status: String
    public let updatedAt: Int64?
    public let nextRunAt: Int64?
    public let headline: Headline?
    public let spark: [Double]?
    public internal(set) var tiles: [Tile]?
    public internal(set) var rows: [Row]?
    public let gauge: Gauge?
    /// `status`: the tone of the headline value.
    public let tone: String?
    public let theme: Theme?
    /// Local counters and checklists: buttons on the widget (false is display-only).
    public let interactive: Bool?
    /// Local counters and checklists: `never`, `day` or `week`.
    public let resetEvery: String?
    public let target: String?
    public let showDays: Bool?
    public let showTime: Bool?
    public let openTarget: String?

    public var id: String { "\(collectorId):\(widgetId)" }
}

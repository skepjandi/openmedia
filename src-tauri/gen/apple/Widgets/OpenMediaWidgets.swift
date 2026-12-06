import AppIntents
import SwiftUI
import WidgetKit
import OpenMediaWidgetCore

private let groupID = "group.surf.openmedia.widgets"
private let snapshotName = "collectors-widget.json"

struct WidgetChoice: AppEntity, Hashable, Sendable {
    static let typeDisplayRepresentation = TypeDisplayRepresentation(name: "Collector widget")
    static let defaultQuery = WidgetChoiceQuery()

    let id: String
    let title: String
    let choice: WidgetSnapshot.Choice?

    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(title)") }
}

struct WidgetChoiceQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [WidgetChoice] {
        choices().filter { identifiers.contains($0.id) }
    }

    func suggestedEntities() async throws -> [WidgetChoice] { choices() }

    func defaultResult() async -> WidgetChoice? {
        let snapshot = readSnapshot()
        let selected = snapshot?.default
        return choices().first { $0.choice == selected } ?? choices().first
    }

    private func choices() -> [WidgetChoice] {
        let defaultChoice = WidgetChoice(id: "default", title: "App default", choice: nil)
        guard let snapshot = readSnapshot() else { return [defaultChoice] }
        let widgets = snapshot.widgets.map {
            WidgetChoice(
                id: "\($0.collectorId):\($0.widgetId)",
                title: "\($0.collectorName) — \($0.name)",
                choice: .init(collectorId: $0.collectorId, widgetId: $0.widgetId)
            )
        }
        return [defaultChoice] + widgets
    }
}

struct CollectorWidgetIntent: WidgetConfigurationIntent {
    static let title: LocalizedStringResource = "Collector widget"
    @Parameter(title: "Widget") var widget: WidgetChoice?
}

private struct Entry: TimelineEntry {
    let date: Date
    let widget: OpenMediaWidgetCore.Widget?
}

private func readSnapshot() -> WidgetSnapshot? {
    guard let url = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: groupID)?.appendingPathComponent(snapshotName),
          let data = try? Data(contentsOf: url),
          let snapshot = try? JSONDecoder().decode(WidgetSnapshot.self, from: data), snapshot.schema == 2 else { return nil }
    return snapshot
}

private struct Provider: AppIntentTimelineProvider {
    func placeholder(in context: Context) -> Entry { Entry(date: .now, widget: nil) }

    func snapshot(for configuration: CollectorWidgetIntent, in context: Context) async -> Entry {
        Entry(date: .now, widget: readSnapshot()?.selection(configuration.widget?.choice))
    }

    func timeline(for configuration: CollectorWidgetIntent, in context: Context) async -> Timeline<Entry> {
        let now = Date()
        let entry = Entry(date: now, widget: readSnapshot()?.selection(configuration.widget?.choice))
        return Timeline(entries: [entry], policy: .after(now.addingTimeInterval(30 * 60)))
    }
}

private struct WidgetView: View {
    @Environment(\.widgetFamily) private var family
    let widget: OpenMediaWidgetCore.Widget?

    var body: some View {
        Group {
            if family == .accessoryRectangular {
                accessoryContent
            } else {
                systemContent
                    .containerBackground(.background, for: .widget)
            }
        }
        .widgetURL(URL(string: "openmedia://collectors"))
    }

    private var systemContent: some View {
        VStack(alignment: .leading, spacing: family == .systemSmall ? 4 : 7) {
            if let widget {
                Text(widget.name)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                if widget.updatedAt == nil {
                    Text(statusMessage(widget.status) ?? "Open OpenMedia to refresh this widget.")
                        .font(.caption)
                        .fixedSize(horizontal: false, vertical: true)
                } else {
                    if let message = statusMessage(widget.status) {
                        Text(message)
                            .font(.caption2)
                            .foregroundStyle(widget.status == "stale" ? .orange : .secondary)
                            .fixedSize(horizontal: false, vertical: true)
                            .lineLimit(family == .systemSmall ? 2 : 3)
                    }
                    if widget.status == "off" || widget.status == "error" || widget.status == "empty" {
                        Spacer(minLength: 0)
                    } else {
                        templateContent(widget, family: family)
                        Spacer(minLength: 0)
                    }
                    if let age = age(widget.updatedAt) {
                        Text(age).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
                    }
                }
            } else {
                Text("Open OpenMedia to choose a collector widget.")
                    .font(.headline)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .padding(family == .systemSmall ? 12 : 16)
    }
    private var accessoryContent: some View {
        VStack(alignment: .leading, spacing: 2) {
            if let widget {
                Text(widget.name).font(.caption2).lineLimit(1)
                if widget.updatedAt == nil {
                    Text(statusMessage(widget.status) ?? "Open OpenMedia to refresh this widget.").font(.caption2).lineLimit(2)
                } else if let message = statusMessage(widget.status) {
                    Text(message).font(.caption2).lineLimit(2)
                } else {
                    accessoryValue(widget)
                }
                if let age = age(widget.updatedAt) {
                    Text(age).font(.caption2).lineLimit(1)
                }
            } else {
                Text("Open OpenMedia to choose a widget.").font(.caption2).lineLimit(2)
            }
        }
    }

    @ViewBuilder
    private func templateContent(_ widget: OpenMediaWidgetCore.Widget, family: WidgetFamily) -> some View {
        switch widget.template {
        case "metrics":
            metrics(widget.tiles ?? [], limit: family == .systemSmall ? 2 : 4, small: family == .systemSmall)
        case "list", "watchlist":
            rows(widget.rows ?? [], limit: family == .systemSmall ? 3 : family == .systemMedium ? 4 : 5)
        default:
            if let headline = widget.headline {
                VStack(alignment: .leading, spacing: 3) {
                    Text(headline.label).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
                    Text(value(headline.value, headline.unit))
                        .font(.system(family == .systemSmall ? .title2 : .largeTitle, design: .rounded, weight: .bold))
                        .lineLimit(1)
                        .minimumScaleFactor(0.65)
                    delta(headline.delta, context: true)
                    if widget.template == "spark", let values = widget.spark, values.count > 1 {
                        Sparkline(values: values).frame(height: family == .systemSmall ? 25 : 40)
                            .accessibilityLabel("Recent collector values")
                    }
                }
            } else {
                Text("Open OpenMedia to view this collector.").font(.caption)
            }
        }
    }

    @ViewBuilder
    private func metrics(_ tiles: [OpenMediaWidgetCore.Widget.Tile], limit: Int, small: Bool) -> some View {
        let visible = Array(tiles.prefix(limit).enumerated())
        if small {
            VStack(alignment: .leading, spacing: 3) {
                ForEach(visible, id: \.offset) { _, tile in
                    HStack(alignment: .firstTextBaseline, spacing: 4) {
                        Text(tile.label).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
                        Spacer(minLength: 0)
                        Text(value(tile.value, tile.unit)).font(.caption.weight(.semibold)).lineLimit(1).minimumScaleFactor(0.7)
                    }
                    delta(tile.delta)
                }
            }
        } else {
            LazyVGrid(columns: [GridItem(.flexible(), alignment: .leading), GridItem(.flexible(), alignment: .leading)], alignment: .leading, spacing: 10) {
                ForEach(visible, id: \.offset) { _, tile in
                    VStack(alignment: .leading, spacing: 2) {
                        Text(tile.label).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
                        Text(value(tile.value, tile.unit)).font(.headline).lineLimit(1).minimumScaleFactor(0.7)
                        delta(tile.delta)
                    }
                }
            }
        }
    }

    private func rows(_ rows: [OpenMediaWidgetCore.Widget.Row], limit: Int) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            ForEach(Array(rows.prefix(limit).enumerated()), id: \.offset) { _, row in
                HStack(spacing: 4) {
                    VStack(alignment: .leading, spacing: 1) {
                        Text(row.title).font(.caption).lineLimit(1)
                        if let subtitle = row.subtitle, !subtitle.isEmpty {
                            Text(subtitle).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
                        }
                    }
                    Spacer(minLength: 2)
                    VStack(alignment: .trailing, spacing: 1) {
                        if let value = row.value { Text(value).font(.caption.weight(.semibold)).lineLimit(1) }
                        delta(row.delta)
                    }
                }
            }
        }
    }

    @ViewBuilder
    private func delta(_ value: OpenMediaWidgetCore.Widget.Delta?, context: Bool = false) -> some View {
        if let value {
            Text(context ? "\(value.text) vs previous run" : value.text)
                .font(.caption2)
                .foregroundStyle(value.tone == "good" ? Color.green : value.tone == "bad" ? Color.red : Color.secondary)
                .lineLimit(1)
        }
    }

    @ViewBuilder
    private func accessoryValue(_ widget: OpenMediaWidgetCore.Widget) -> some View {
        if let headline = widget.headline {
            Text("\(headline.label): \(value(headline.value, headline.unit))").font(.caption2).lineLimit(2)
            if let delta = headline.delta { Text(delta.text).font(.caption2).lineLimit(1) }
        } else if let first = widget.rows?.first {
            Text("\(first.title) \(first.value ?? "")").font(.caption2).lineLimit(2)
        } else if let first = widget.tiles?.first {
            Text("\(first.label): \(value(first.value, first.unit))").font(.caption2).lineLimit(2)
        } else {
            Text("Open OpenMedia to view this collector.").font(.caption2).lineLimit(2)
        }
    }

    private func statusMessage(_ status: String) -> String? {
        switch status {
        case "stale": "Data is stale. Open OpenMedia to run it."
        case "off": "Collector is off. Open OpenMedia to turn it on."
        case "error": "Collector needs attention. Open OpenMedia to check it."
        case "empty": "No data yet. Open OpenMedia to run the collector."
        default: nil
        }
    }

    private func value(_ value: String, _ unit: String?) -> String {
        guard let unit, !unit.isEmpty else { return value }
        return "\(value) \(unit)"
    }

    private func age(_ timestamp: Int64?) -> String? {

        guard let timestamp else { return nil }
        let seconds = max(0, Int(Date().timeIntervalSince1970) - Int(timestamp))
        return switch seconds {
        case ..<60: "Updated just now"
        case ..<3600: "Updated \(seconds / 60) min ago"
        case ..<86400: "Updated \(seconds / 3600) h ago"
        default: "Updated \(seconds / 86400) d ago"
        }
    }
}

private struct Sparkline: View {
    let values: [Double]

    var body: some View {
        GeometryReader { geometry in
            let low = values.min() ?? 0
            let span = (values.max() ?? low) - low
            Path { path in
                for (index, value) in values.enumerated() {
                    let x = CGFloat(index) * geometry.size.width / CGFloat(max(1, values.count - 1))
                    let y = geometry.size.height * (1 - CGFloat(span == 0 ? 0.5 : (value - low) / span))
                    let point = CGPoint(x: x, y: y)
                    if index == 0 { path.move(to: point) } else { path.addLine(to: point) }
                }
            }
            .stroke(Color.accentColor, style: StrokeStyle(lineWidth: 2, lineCap: .round, lineJoin: .round))
        }
    }
}

@main
struct OpenMediaWidgets: SwiftUI.Widget {
    var body: some WidgetConfiguration {
        AppIntentConfiguration(kind: "CollectorWidget", intent: CollectorWidgetIntent.self, provider: Provider()) { entry in
            WidgetView(widget: entry.widget)
        }
        .configurationDisplayName("OpenMedia collectors")
        .description("Your latest collector data")
        .supportedFamilies([.systemSmall, .systemMedium, .systemLarge, .accessoryRectangular])
    }
}

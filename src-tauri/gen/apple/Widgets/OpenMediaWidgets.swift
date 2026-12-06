import AppIntents
import SwiftUI
import WidgetKit
import OpenMediaWidgetCore

private let groupID = "group.surf.openmedia.widgets"
private let snapshotName = "collectors-widget.json"

struct WidgetChoice: AppEntity, Hashable {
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
  private func choices() -> [WidgetChoice] {
    guard let snapshot = readSnapshot() else { return [WidgetChoice(id: "default", title: "App default", choice: nil)] }
    return [WidgetChoice(id: "default", title: "App default", choice: nil)] + snapshot.widgets.map {
      WidgetChoice(id: $0.id, title: "\($0.collectorName) — \($0.name)", choice: .init(collectorId: $0.collectorId, widgetId: $0.widgetId))
    }
  }
}

struct CollectorWidgetIntent: WidgetConfigurationIntent {
  static let title: LocalizedStringResource = "Collector widget"
  @Parameter(title: "Widget") var widget: WidgetChoice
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
    Entry(date: .now, widget: readSnapshot()?.selection(configuration.widget.choice))
  }
  func timeline(for configuration: CollectorWidgetIntent, in context: Context) async -> Timeline<Entry> {
    let now = Date()
    let entry = Entry(date: now, widget: readSnapshot()?.selection(configuration.widget.choice))
    return Timeline(entries: [entry], policy: .after(now.addingTimeInterval(30 * 60)))
  }
}

private struct WidgetView: View {
  let widget: OpenMediaWidgetCore.Widget?
  var body: some View {
    VStack(alignment: .leading, spacing: 6) {
      if let widget {
        Text(widget.name).font(.caption).foregroundStyle(.secondary).lineLimit(1)
        status(widget.status)
        switch widget.template {
        case "metrics": ForEach(Array((widget.tiles ?? []).prefix(4).enumerated()), id: \.offset) { _, tile in VStack(alignment: .leading) { Text(tile.label).font(.caption2).foregroundStyle(.secondary); Text(tile.value).font(.headline); delta(tile.delta) } }
        case "list", "watchlist": ForEach(Array((widget.rows ?? []).prefix(5).enumerated()), id: \.offset) { _, row in HStack { Text(row.title).lineLimit(1); Spacer(minLength: 4); Text(row.value ?? "").lineLimit(1); delta(row.delta) }.font(.caption2) }
        default:
          if let headline = widget.headline {
            Text(headline.value + (headline.unit.map { " \($0)" } ?? "")).font(.system(.title, design: .rounded, weight: .bold)).lineLimit(1).minimumScaleFactor(0.65)
            HStack { Text(headline.label).font(.caption2).lineLimit(1); delta(headline.delta) }
          }
          if widget.template == "spark", let values = widget.spark { Sparkline(values: values).frame(height: 30) }
        }
        Spacer(minLength: 0)
        Text(age(widget.updatedAt)).font(.caption2).foregroundStyle(.secondary)
      } else {
        Text("Open OpenMedia").font(.headline)
      }
    }.padding().containerBackground(.background, for: .widget)
      .widgetURL(URL(string: "openmedia://collectors"))
  }
  @ViewBuilder private func delta(_ value: OpenMediaWidgetCore.Widget.Delta?) -> some View {
    if let value { Text(value.text).foregroundStyle(value.tone == "good" ? .green : value.tone == "bad" ? .red : .secondary).font(.caption2) }
  }
  @ViewBuilder private func status(_ value: String) -> some View {
    if value != "ok" { Text(value == "stale" ? "Stale data" : value == "off" ? "Collector is off" : value == "error" ? "Collector needs attention" : "No data yet").font(.caption2).foregroundStyle(.secondary) }
  }
  private func age(_ timestamp: Int64?) -> String {
    guard let timestamp else { return "" }
    let hours = max(0, Int(Date().timeIntervalSince1970 - Double(timestamp)) / 3600)
    return hours == 0 ? "Updated just now" : "Updated \(hours) h ago"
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
          let point = CGPoint(x: CGFloat(index) * geometry.size.width / CGFloat(max(1, values.count - 1)), y: geometry.size.height * (1 - CGFloat(span == 0 ? 0.5 : (value - low) / span)))
          if index == 0 { path.move(to: point) } else { path.addLine(to: point) }
        }
      }.stroke(.blue, lineWidth: 2)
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

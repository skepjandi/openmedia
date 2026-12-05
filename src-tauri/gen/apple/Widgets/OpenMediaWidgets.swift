import AppIntents
import OpenMediaWidgetCore
import SwiftUI
import WidgetKit

private let groupID = "group.surf.openmedia.widgets"
private let snapshotName = "collectors-widget.json"


private struct Collector: Decodable, Identifiable {
  let id: String
  let name: String
  let enabled: Bool
  let available: Bool
  let source: Source
  let extract: [Extract]
  let fields: [Field]
}

private struct Source: Decodable {
  let kind: String
  let url: URL?
  let format: String?
}

private struct Extract: Decodable {
  let name: String
  let from: CollectorExtract.Source
  let parse: CollectorExtract.Parse
}

private struct Field: Decodable {
  struct Sample: Decodable {
    let field: String
    let at: TimeInterval
    let value: Value
  }
  struct Point: Decodable {
    let at: TimeInterval
    let value: Value
  }
  let name: String
  let label: String
  let unit: String?
  let parse: CollectorExtract.Parse
  let latest: Sample?
  let history: [Point]
}

private enum Value: Decodable {
  case number(Double)
  case text(String)
  init(from decoder: Decoder) throws {
    let container = try decoder.singleValueContainer()
    if let number = try? container.decode(Double.self) { self = .number(number) }
    else { self = .text(try container.decode(String.self)) }
  }
  var text: String {
    switch self {
    case .number(let number): return number.formatted(.number.precision(.fractionLength(0...4)))
    case .text(let text): return text
    }
  }
  var number: Double? {
    if case .number(let number) = self { return number }
    return nil
  }
}

private struct CollectorEntity: AppEntity, Identifiable {
  static var typeDisplayRepresentation = TypeDisplayRepresentation(name: "Collector")
  static var defaultQuery = CollectorQuery()
  var id: String
  var name: String
  var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(name)") }
}

private struct CollectorQuery: EntityQuery {
  func entities(for identifiers: [String]) async throws -> [CollectorEntity] {
    try loadSnapshot().collectors.filter { identifiers.contains($0.id) }.map { .init(id: $0.id, name: $0.name) }
  }
  func suggestedEntities() async throws -> [CollectorEntity] {
    try loadSnapshot().collectors.filter(\.enabled).map { .init(id: $0.id, name: $0.name) }
  }
}

private struct FieldEntity: AppEntity, Identifiable {
  static var typeDisplayRepresentation = TypeDisplayRepresentation(name: "Field")
  static var defaultQuery = FieldQuery()
  var id: String
  var name: String
  var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(name)") }
}

private struct FieldQuery: EntityQuery {
  @IntentParameterDependency<CollectorWidgetIntent>(\.$collector) private var intent
  func entities(for identifiers: [String]) async throws -> [FieldEntity] {
    try fields().filter { identifiers.contains($0.id) }
  }
  func suggestedEntities() async throws -> [FieldEntity] { try fields() }
  private func fields() throws -> [FieldEntity] {
    guard let intent else { return [] }
    let selectedCollector = intent.collector
    let id = selectedCollector.id
    let collector = try loadSnapshot().collectors.first { $0.id == id }
    return collector?.fields.map { FieldEntity(id: "\(id).\($0.name)", name: $0.label) } ?? []
  }
}

private enum WidgetTemplate: String, AppEnum {
  case value, sparkline, list
  static var typeDisplayRepresentation = TypeDisplayRepresentation(name: "Template")
  static var caseDisplayRepresentations: [WidgetTemplate: DisplayRepresentation] = [
    .value: "Value", .sparkline: "Value + sparkline", .list: "Small list"
  ]
}

private struct CollectorWidgetIntent: WidgetConfigurationIntent {
  static var title: LocalizedStringResource = "Collector Widget"
  static var description = IntentDescription("Choose a collector, fields and a native display template.")
  @Parameter(title: "Collector") var collector: CollectorEntity?
  @Parameter(title: "Fields") var fields: [FieldEntity]
  @Parameter(title: "Template") var template: WidgetTemplate
}

private struct CollectorEntry: TimelineEntry {
  let date: Date
  let collector: Collector?
  let fields: [Field]
  let template: WidgetTemplate
  let unavailable: Bool
}

private struct CollectorProvider: AppIntentTimelineProvider {
  func placeholder(in context: Context) -> CollectorEntry {
    CollectorEntry(date: .now, collector: nil, fields: [], template: .value, unavailable: true)
  }
  func snapshot(for configuration: CollectorWidgetIntent, in context: Context) async -> CollectorEntry {
    await entry(for: configuration)
  }
  func timeline(for configuration: CollectorWidgetIntent, in context: Context) async -> Timeline<CollectorEntry> {
    let entry = await entry(for: configuration)
    return Timeline(entries: [entry], policy: .after(Date.now.addingTimeInterval(TimeInterval(Int.random(in: 15...30) * 60))))
  }
  private func entry(for configuration: CollectorWidgetIntent) async -> CollectorEntry {
    do {
      let snapshot = try loadSnapshot()
      guard let id = configuration.collector?.id,
            let index = snapshot.collectors.firstIndex(where: { $0.id == id }) else {
        return CollectorEntry(date: .now, collector: nil, fields: [], template: configuration.template, unavailable: true)
      }
      var collector = snapshot.collectors[index]
      if collector.enabled && collector.available && collector.source.kind == "http" {
        collector = await refresh(collector)
      }
      guard collector.enabled && collector.available else {
        return CollectorEntry(date: .now, collector: collector, fields: [], template: configuration.template, unavailable: true)
      }
      let requested = Set(configuration.fields.map { $0.id.components(separatedBy: ".").last ?? "" })
      let fields = collector.fields.filter { requested.isEmpty || requested.contains($0.name) }
      return CollectorEntry(date: .now, collector: collector, fields: fields, template: configuration.template, unavailable: fields.isEmpty)
    } catch {
      return CollectorEntry(date: .now, collector: nil, fields: [], template: configuration.template, unavailable: true)
    }
  }
}

private struct WidgetSnapshot: Decodable {
  let schema: Int
  let generatedAt: TimeInterval
  var collectors: [Collector]
}

private func loadSnapshot() throws -> WidgetSnapshot {
  guard let url = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: groupID)?.appendingPathComponent(snapshotName) else {
    throw URLError(.fileDoesNotExist)
  }
  let snapshot = try JSONDecoder().decode(WidgetSnapshot.self, from: Data(contentsOf: url))
  guard snapshot.schema == 1 else { throw URLError(.cannotDecodeContentData) }
  return snapshot
}

private func refresh(_ collector: Collector) async -> Collector {
  guard let url = collector.source.url, url.scheme?.lowercased() == "https" else { return collector }
  var request = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 15)
  request.httpMethod = "GET"
  request.httpShouldHandleCookies = false
  request.setValue(nil, forHTTPHeaderField: "Referer")
  let configuration = URLSessionConfiguration.ephemeral
  configuration.httpCookieStorage = nil
  configuration.httpShouldSetCookies = false
  configuration.urlCache = nil
  configuration.timeoutIntervalForRequest = 15
  configuration.timeoutIntervalForResource = 15
  let delegate = HTTPSRedirectDelegate()
  let session = URLSession(configuration: configuration, delegate: delegate, delegateQueue: nil)
  defer { session.invalidateAndCancel() }
  do {
    let (bytes, response) = try await session.bytes(for: request)
    guard (200..<300).contains((response as? HTTPURLResponse)?.statusCode ?? 0) else { return collector }
    var data = Data()
    for try await byte in bytes {
      guard data.count < 1_048_576 else { return collector }
      data.append(byte)
    }
    guard let body = String(data: data, encoding: .utf8) else { return collector }
    let definitions = collector.extract
    var fields = collector.fields
    for definition in definitions {
      guard let index = fields.firstIndex(where: { $0.name == definition.name }),
            let value = try? CollectorExtract.value(body: body, source: definition.from, parse: definition.parse) else { continue }
      let extracted: Value
      if let number = value as? Double { extracted = .number(number) }
      else if let text = value as? String { extracted = .text(text) }
      else { continue }
      let sampledAt = Date.now.timeIntervalSince1970
      let point = Field.Point(at: sampledAt, value: extracted)
      fields[index] = Field(name: fields[index].name, label: fields[index].label, unit: fields[index].unit,
        parse: fields[index].parse,
        latest: Field.Sample(field: definition.name, at: sampledAt, value: extracted),
        history: Array((fields[index].history + [point]).suffix(30)))
    }
    return Collector(id: collector.id, name: collector.name, enabled: collector.enabled, available: collector.available,
      source: collector.source, extract: collector.extract, fields: fields)
  } catch { return collector }
}

private final class HTTPSRedirectDelegate: NSObject, URLSessionTaskDelegate {
  private var redirects = 0
  func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                  newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
    redirects += 1
    completionHandler(redirects <= 3 && request.url?.scheme?.lowercased() == "https" ? request : nil)
  }
}

private struct CollectorWidgetView: View {
  let entry: CollectorEntry
  var body: some View {
    VStack(alignment: .leading, spacing: 6) {
      if entry.unavailable {
        Image(systemName: "arrow.up.forward.app").font(.title2)
        Text("Open OpenMedia").font(.headline)
        Text("Enable this collector to show its data.").font(.caption).foregroundStyle(.secondary)
      } else if let collector = entry.collector {
        Text(collector.name).font(.caption).foregroundStyle(.secondary).lineLimit(1)
        if entry.template == .list {
          ForEach(entry.fields.prefix(3), id: \.name) { field in
            HStack { Text(field.label).lineLimit(1); Spacer(); Text(field.latest?.value.text ?? "—").bold() }
              .font(.caption2)
          }
        } else if let field = entry.fields.first {
          Text(field.latest?.value.text ?? "—").font(.system(size: 28, weight: .semibold)).lineLimit(1).minimumScaleFactor(0.6)
          Text([field.label, field.unit].compactMap { $0 }.joined(separator: " · ")).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
          if entry.template == .sparkline { Sparkline(points: field.history.suffix(30).compactMap { $0.value.number }) .frame(height: 28) }
          if let latest = field.latest {
            Text("Updated \(Date(timeIntervalSince1970: latest.at), style: .relative) ago").font(.caption2).foregroundStyle(.secondary)
          }
        }
      }
      Spacer(minLength: 0)
    }
    .padding()
    .containerBackground(.background, for: .widget)
  }
}

private struct Sparkline: View {
  let points: [Double]
  var body: some View {
    GeometryReader { proxy in
      Path { path in
        guard let minValue = points.min(), let maxValue = points.max(), !points.isEmpty else { return }
        let range = max(maxValue - minValue, .ulpOfOne)
        for (index, value) in points.enumerated() {
          let point = CGPoint(x: proxy.size.width * CGFloat(index) / CGFloat(max(points.count - 1, 1)),
            y: proxy.size.height * (1 - CGFloat((value - minValue) / range)))
          if index == 0 { path.move(to: point) } else { path.addLine(to: point) }
        }
      }.stroke(.tint, style: StrokeStyle(lineWidth: 2, lineCap: .round, lineJoin: .round))
    }
  }
}

@main
struct OpenMediaWidgets: Widget {
  var body: some WidgetConfiguration {
    AppIntentConfiguration(kind: "OpenMediaCollectorWidget", intent: CollectorWidgetIntent.self, provider: CollectorProvider()) { entry in
      CollectorWidgetView(entry: entry)
    }
    .configurationDisplayName("Collector")
    .description("Show a collector value, sparkline or small list.")
    .supportedFamilies([.systemSmall, .systemMedium])
  }
}

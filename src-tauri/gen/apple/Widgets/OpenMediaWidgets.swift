import AppIntents
import SwiftUI
import WidgetKit
import OpenMediaWidgetCore

private let groupID = "group.surf.openmedia.widgets"
private let snapshotName = "collectors-widget.json"
private let stateName = "widgets-state.json"

enum LocalWidgetActionError: Error {
    case unavailable
    case refused
}

/// Applies a tap on a local widget: updates `widgets-state.json` (the same coordinated file the
/// app writes), then the snapshot the widgets read, so the new number or tick shows at once and
/// the app agrees on its next run. Nothing is shown before it is saved, so a failed write leaves
/// the widget truthful. No network, no key.
enum LocalWidgetActions {
    static func run(widgetId: String, action: LocalWidgetAction) throws {
        guard let container = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: groupID) else {
            throw LocalWidgetActionError.unavailable
        }
        let snapshotURL = container.appendingPathComponent(snapshotName)
        var snapshot = try JSONDecoder().decode(WidgetSnapshot.self, from: Data(contentsOf: snapshotURL))
        guard let entry = snapshot.widgets.first(where: { $0.collectorId == "local" && $0.widgetId == widgetId }),
              entry.interactive != false,
              let spec = LocalWidgetSpec(entry: entry) else { throw LocalWidgetActionError.refused }
        let now = LocalWidgetReducer.localSeconds(at: Date())
        let stateURL = container.appendingPathComponent(stateName)
        var saved: WidgetsStateFile?
        var failure: Error?
        var coordinationError: NSError?
        NSFileCoordinator(filePresenter: nil).coordinate(writingItemAt: stateURL, options: .forReplacing, error: &coordinationError) { url in
            do {
                var file = (try? Data(contentsOf: url)).flatMap { try? JSONDecoder().decode(WidgetsStateFile.self, from: $0) }
                    ?? WidgetsStateFile()
                guard file.schema == 1 else { throw LocalWidgetActionError.refused }
                try LocalWidgetReducer.apply(&file, widgetId: widgetId, spec: spec, action: action, now: now)
                let encoder = JSONEncoder()
                encoder.outputFormatting = [.sortedKeys]
                try encoder.encode(file).write(to: url, options: .atomic)
                saved = file
            } catch {
                failure = error
            }
        }
        if let coordinationError { throw coordinationError }
        if let failure { throw failure }
        guard let saved else { throw LocalWidgetActionError.unavailable }
        snapshot.applyLocalState(widgetId: widgetId, file: saved, now: now)
        try JSONEncoder().encode(snapshot).write(to: snapshotURL, options: .atomic)
    }
}

struct LocalCounterIntent: AppIntent {
    static let title: LocalizedStringResource = "Change a counter"
    static let isDiscoverable = false

    @Parameter(title: "Widget") var widgetId: String
    @Parameter(title: "Counter") var counterId: String
    @Parameter(title: "Subtract") var subtract: Bool

    init() {}
    init(widgetId: String, counterId: String, subtract: Bool) {
        self.widgetId = widgetId
        self.counterId = counterId
        self.subtract = subtract
    }

    func perform() async throws -> some IntentResult {
        try LocalWidgetActions.run(
            widgetId: widgetId,
            action: subtract ? .decrement(counterId: counterId) : .increment(counterId: counterId))
        return .result()
    }
}

struct LocalChecklistIntent: AppIntent {
    static let title: LocalizedStringResource = "Tick an item"
    static let isDiscoverable = false

    @Parameter(title: "Widget") var widgetId: String
    @Parameter(title: "Item") var itemId: String

    init() {}
    init(widgetId: String, itemId: String) {
        self.widgetId = widgetId
        self.itemId = itemId
    }

    func perform() async throws -> some IntentResult {
        try LocalWidgetActions.run(widgetId: widgetId, action: .toggle(itemId: itemId))
        return .result()
    }
}

struct WidgetChoice: AppEntity, Hashable, Sendable {
    static let typeDisplayRepresentation = TypeDisplayRepresentation(name: "widget.widget")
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
        let defaultChoice = WidgetChoice(id: "default", title: String(localized: "widget.default"), choice: nil)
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
    static let title: LocalizedStringResource = "widget.title"
    @Parameter(title: "widget.widget") var widget: WidgetChoice?
}

private struct Entry: TimelineEntry {
    let date: Date
    let widget: OpenMediaWidgetCore.Widget?
}

private func readSnapshot() -> WidgetSnapshot? {
    guard let url = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: groupID)?.appendingPathComponent(snapshotName),
          let data = try? Data(contentsOf: url),
          let snapshot = try? JSONDecoder().decode(WidgetSnapshot.self, from: data),
          (2...3).contains(snapshot.schema) else { return nil }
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

private struct Palette {
    let background: Color
    let glow: Color
    let tile: Color
    let hairline: Color
    let primary: Color
    let secondary: Color
    let good: Color
    let bad: Color
    let warn: Color
    let accent: Color

    static let dark = Palette(
        background: Color(hex: 0x131D2A), glow: Color(hex: 0x06AFF8), tile: Color(hex: 0x1C2A3B),
        hairline: Color(hex: 0xBEDCFF), primary: Color(hex: 0xEEF3FA), secondary: Color(hex: 0x9FB0C6),
        good: Color(hex: 0x4ADE80), bad: Color(hex: 0xF87171), warn: Color(hex: 0xFBBF24), accent: Color(hex: 0x06AFF8)
    )
    static let light = Palette(
        background: Color(hex: 0xF4F7FC), glow: Color(hex: 0x0A7FC2), tile: Color(hex: 0xE4EBF4),
        hairline: Color(hex: 0x0B1220), primary: Color(hex: 0x0B1220), secondary: Color(hex: 0x4B5B73),
        good: Color(hex: 0x047857), bad: Color(hex: 0xB91C1C), warn: Color(hex: 0xB45309), accent: Color(hex: 0x0A7FC2)
    )

    func with(accent: Color) -> Palette {
        Palette(
            background: background, glow: accent, tile: tile, hairline: hairline, primary: primary,
            secondary: secondary, good: good, bad: bad, warn: warn, accent: accent
        )
    }

    func tone(_ tone: String) -> Color {
        switch tone {
        case "good": good
        case "bad": bad
        default: secondary
        }
    }
}

private extension Color {
    init(hex: UInt32) {
        self.init(
            red: Double((hex >> 16) & 0xFF) / 255,
            green: Double((hex >> 8) & 0xFF) / 255,
            blue: Double(hex & 0xFF) / 255
        )
    }
}

/// The named widget accents (`shared/widget-theme.json`). `auto` is the app's own blue.
private enum WidgetAccents {
    static func color(_ name: String?, dark: Bool) -> Color? {
        let hex: (dark: UInt32, light: UInt32)
        switch name {
        case "blue": hex = (0x06AFF8, 0x0A7FC2)
        case "green": hex = (0x4ADE80, 0x047857)
        case "orange": hex = (0xFB923C, 0xB45309)
        case "purple": hex = (0xA78BFA, 0x6D28D9)
        case "pink": hex = (0xF472B6, 0xBE185D)
        case "teal": hex = (0x2DD4BF, 0x0F766E)
        default: return nil
        }
        return Color(hex: dark ? hex.dark : hex.light)
    }
}

private struct WidgetView: View {
    @Environment(\.widgetFamily) private var family
    @Environment(\.colorScheme) private var scheme
    @Environment(\.widgetRenderingMode) private var renderingMode
    let widget: OpenMediaWidgetCore.Widget?

    private var palette: Palette {
        let base: Palette = scheme == .dark ? .dark : .light
        guard let accent = WidgetAccents.color(widget?.theme?.accent, dark: scheme == .dark) else { return base }
        return base.with(accent: accent)
    }
    private var compact: Bool { widget?.theme?.density == "compact" }
    private var transparent: Bool { widget?.theme?.background == "transparent" }
    private var valueScale: CGFloat { compact ? 0.8 : 1 }
    private var small: Bool { family == .systemSmall }

    var body: some View {
        Group {
            if family == .accessoryRectangular {
                accessoryContent
            } else {
                systemContent
                    .containerBackground(for: .widget) {
                        // Behind a transparent widget: enough scrim to keep text readable on a
                        // busy wallpaper. In the tinted and clear looks the system draws its own.
                        if transparent { palette.background.opacity(0.2) } else { background }
                    }
            }
        }
        .widgetURL(widget?.openTarget.flatMap(URL.init(string:)) ?? URL(string: "openmedia://collectors"))
    }

    private var background: some View {
        ZStack {
            palette.background
            RadialGradient(
                colors: [palette.glow.opacity(0.14), .clear],
                center: .topLeading,
                startRadius: 0,
                endRadius: 260
            )
        }
    }

    private var systemContent: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let widget {
                header(widget)
                if hasData(widget) {
                    templateContent(widget)
                } else {
                    stateView(widget)
                }
            } else {
                stateView(nil)
            }
        }
        .foregroundStyle(palette.primary)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .padding(small ? 12 : 16)
    }

    private func header(_ widget: OpenMediaWidgetCore.Widget) -> some View {
        HStack(spacing: 6) {
            Circle()
                .fill(widget.status == "error" ? palette.bad : widget.status == "stale" ? palette.warn : palette.accent)
                .frame(width: 6, height: 6)
                .widgetAccentable()
            Text(widget.name)
                .font(.caption2.weight(.semibold))
                .foregroundStyle(palette.secondary)
                .lineLimit(1)
            Spacer(minLength: 4)
            if let updated = updatedDate(widget.updatedAt) {
                Text(updated, style: .relative)
                    .font(.caption2.monospacedDigit())
                    .foregroundStyle(widget.status == "stale" ? palette.warn : palette.secondary)
                    .lineLimit(1)
            }
        }
    }

    private func hasData(_ widget: OpenMediaWidgetCore.Widget) -> Bool {
        guard widget.status == "ok" || widget.status == "stale" else { return false }
        switch widget.template {
        case "countdown": return widget.target != nil
        case "counter": return !(widget.tiles ?? []).isEmpty
        case "checklist": return !(widget.rows ?? []).isEmpty
        default:
            guard widget.updatedAt != nil else { return false }
            switch widget.template {
            case "metrics": return !(widget.tiles ?? []).isEmpty
            case "list", "watchlist": return !(widget.rows ?? []).isEmpty
            default: return widget.headline != nil
            }
        }
    }

    private func stateView(_ widget: OpenMediaWidgetCore.Widget?) -> some View {
        let status = widget.map { $0.status == "ok" || $0.status == "stale" ? "empty" : $0.status } ?? "none"
        let color = status == "error" ? palette.bad : palette.secondary
        return HStack(spacing: 10) {
            Image(systemName: status == "off" ? "power" : status == "error" ? "exclamationmark" : "minus")
                .font(.system(size: 14, weight: .bold))
                .foregroundStyle(color)
                .frame(width: 32, height: 32)
                .background(color.opacity(0.16), in: Circle())
            VStack(alignment: .leading, spacing: 2) {
                Text(statusTitle(status)).font(.footnote.weight(.semibold)).lineLimit(2)
                if !small {
                    Text(statusMessage(status))
                        .font(.caption2)
                        .foregroundStyle(palette.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
        .frame(maxHeight: .infinity)
    }

    private var accessoryContent: some View {
        VStack(alignment: .leading, spacing: 2) {
            if let widget {
                Text(widget.name).font(.caption2).lineLimit(1)
                if !hasData(widget) {
                    Text(statusMessage(widget.status == "ok" || widget.status == "stale" ? "empty" : widget.status))
                        .font(.caption2)
                        .lineLimit(2)
                } else {
                    accessoryValue(widget)
                }
                if let updated = updatedDate(widget.updatedAt) {
                    Text(updated, style: .relative).font(.caption2).lineLimit(1)
                }
            } else {
                Text("widget.choose").font(.caption2).lineLimit(2)
            }
        }
    }

    @ViewBuilder
    private func templateContent(_ widget: OpenMediaWidgetCore.Widget) -> some View {
        switch widget.template {
        case "metrics", "counter":
            metrics(widget.tiles ?? [])
        case "list", "watchlist", "checklist":
            rows(widget.rows ?? [], ranked: widget.template == "list")
        case "countdown":
            countdown(widget)
        default:
            if let headline = widget.headline {
                headlineView(headline, spark: widget.template == "spark" ? widget.spark ?? [] : [], gauge: widget.gauge, tone: widget.tone)
            }
        }
    }

    @ViewBuilder
    private func countdown(_ widget: OpenMediaWidgetCore.Widget) -> some View {
        if let target = widget.target.flatMap({ CountdownTarget.date(from: $0) }) {
            VStack(alignment: .leading, spacing: 4) {
                Spacer(minLength: 0)
                Text(widget.headline?.label ?? widget.name)
                    .font(.caption2)
                    .foregroundStyle(palette.secondary)
                    .lineLimit(1)
                Text(target, style: widget.showTime == true ? .timer : .relative)
                    .font(.system(size: small ? 28 : family == .systemMedium ? 40 : 56, weight: .bold, design: .rounded))
                    .monospacedDigit()
                    .lineLimit(1)
                    .minimumScaleFactor(0.5)
            }
        }
    }

    private func headlineView(
        _ headline: OpenMediaWidgetCore.Widget.Headline,
        spark: [Double],
        gauge: OpenMediaWidgetCore.Widget.Gauge? = nil,
        tone: String? = nil
    ) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Spacer(minLength: 0)
            Text(headline.label).font(.caption2).foregroundStyle(palette.secondary).lineLimit(1)
            Text(value(headline.value, headline.unit))
                .font(.system(size: (small ? 28 : family == .systemMedium ? 40 : 56) * valueScale, weight: .bold, design: .rounded))
                .widgetAccentable()
                .monospacedDigit()
                .lineLimit(1)
                .minimumScaleFactor(0.5)
                .foregroundStyle(tone.map { palette.tone($0) } ?? palette.primary)
            if let gauge {
                GaugeView(fraction: min(1, max(0, gauge.fraction)), ring: gauge.style == "ring", color: palette.accent)
                    .widgetAccentable()
                    .frame(height: small ? 24 : family == .systemMedium ? 36 : 64)
                    .padding(.top, 6)
                    .accessibilityLabel(Text(String(
                        format: String(localized: "widget.gauge"),
                        min(1, max(0, gauge.fraction)).formatted(.percent.precision(.fractionLength(0))))))
            }
            if let delta = headline.delta {
                HStack(spacing: 8) {
                    pill(delta)
                    if !small {
                        Text("widget.vs_previous").font(.caption2).foregroundStyle(palette.secondary).lineLimit(1)
                    }
                }
                .padding(.top, 2)
            }
            if spark.count > 1 {
                Sparkline(values: spark, color: palette.accent)
                    .widgetAccentable()
                    .frame(height: small ? 32 : family == .systemMedium ? 52 : 96)
                    .padding(.top, 6)
                    .accessibilityLabel(Text("widget.sparkline"))
            }
        }
    }

    @ViewBuilder
    private func metrics(_ tiles: [OpenMediaWidgetCore.Widget.Tile]) -> some View {
        let visible = Array(tiles.prefix(small ? 2 : 4))
        if small {
            VStack(spacing: 8) {
                ForEach(Array(visible.enumerated()), id: \.offset) { _, tile in metricTile(tile) }
            }
        } else {
            VStack(spacing: 8) {
                ForEach(Array(stride(from: 0, to: visible.count, by: 2)), id: \.self) { start in
                    HStack(spacing: 8) {
                        ForEach(Array(visible[start..<min(start + 2, visible.count)].enumerated()), id: \.offset) { _, tile in
                            metricTile(tile)
                        }
                        if start + 1 >= visible.count { Color.clear.frame(maxWidth: .infinity) }
                    }
                }
            }
        }
    }

    /// Buttons on a local widget: medium and large only, where a tap target can be 44 pt.
    private var tappable: Bool { widget?.collectorId == "local" && widget?.interactive != false && !small }

    private func metricTile(_ tile: OpenMediaWidgetCore.Widget.Tile) -> some View {
        if tappable, widget?.template == "counter", let widgetId = widget?.widgetId, let counterId = tile.id {
            return AnyView(counterTile(tile, widgetId: widgetId, counterId: counterId))
        }
        return AnyView(plainMetricTile(tile))
    }

    private func counterTile(_ tile: OpenMediaWidgetCore.Widget.Tile, widgetId: String, counterId: String) -> some View {
        HStack(spacing: 4) {
            Button(intent: LocalCounterIntent(widgetId: widgetId, counterId: counterId, subtract: true)) {
                Image(systemName: "minus").frame(width: 44, height: 44)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(Text(String(format: String(localized: "widget.subtract"), tile.label)))
            VStack(spacing: 1) {
                Text(tile.label).font(.system(size: 10)).foregroundStyle(palette.secondary).lineLimit(1)
                Text(value(tile.value, tile.unit))
                    .font(.system(size: family == .systemLarge ? 24 : 18, weight: .bold, design: .rounded))
                    .monospacedDigit()
                    .lineLimit(1)
                    .minimumScaleFactor(0.6)
            }
            .frame(maxWidth: .infinity)
            Button(intent: LocalCounterIntent(widgetId: widgetId, counterId: counterId, subtract: false)) {
                Image(systemName: "plus").frame(width: 44, height: 44)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(Text(String(format: String(localized: "widget.add"), tile.label)))
        }
        .font(.system(size: 16, weight: .semibold))
        .foregroundStyle(palette.accent)
        .padding(.horizontal, 2)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(palette.tile, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }

    private func plainMetricTile(_ tile: OpenMediaWidgetCore.Widget.Tile) -> some View {
        VStack(alignment: .leading, spacing: 1) {
            Text(tile.label).font(.system(size: 10)).foregroundStyle(palette.secondary).lineLimit(1)
            HStack(alignment: .firstTextBaseline, spacing: 4) {
                Text(value(tile.value, tile.unit))
                    .font(.system(size: family == .systemLarge ? 24 : 16, weight: .bold, design: .rounded))
                    .monospacedDigit()
                    .lineLimit(1)
                    .minimumScaleFactor(0.6)
                Spacer(minLength: 0)
                if let delta = tile.delta {
                    Text("\(arrow(delta.text)) \(delta.text)".trimmingCharacters(in: .whitespaces))
                        .font(.system(size: 11, weight: .semibold))
                        .monospacedDigit()
                        .foregroundStyle(palette.tone(delta.tone))
                        .lineLimit(1)
                }
            }
        }
        .padding(.horizontal, 10)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        .background(palette.tile, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }

    private func rows(_ rows: [OpenMediaWidgetCore.Widget.Row], ranked: Bool) -> some View {
        let checklist = tappable && widget?.template == "checklist"
        // A tick target is 44 pt high, so a medium widget fits three rows.
        let limit = small ? 3 : family == .systemMedium ? (checklist ? 3 : 4) : 5
        return VStack(spacing: 0) {
            ForEach(Array(rows.prefix(limit).enumerated()), id: \.offset) { index, row in
                Group {
                    if checklist, let widgetId = widget?.widgetId, let itemId = row.id {
                        Button(intent: LocalChecklistIntent(widgetId: widgetId, itemId: itemId)) {
                            HStack(spacing: 8) {
                                Image(systemName: row.checked == true ? "checkmark.circle.fill" : "circle")
                                    .foregroundStyle(row.checked == true ? palette.accent : palette.secondary)
                                    .font(.system(size: 20))
                                rowContent(index: index, row: row, ranked: false)
                            }
                            .frame(minHeight: 44)
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(Text(verbatim: "\(row.title), \(rowValue(row) ?? "")"))
                    } else if let url = row.openTarget.flatMap(URL.init(string:)) {
                        Link(destination: url) { rowContent(index: index, row: row, ranked: ranked) }
                    } else {
                        rowContent(index: index, row: row, ranked: ranked)
                    }
                }
            }
        }
    }

    private func rowContent(index: Int, row: OpenMediaWidgetCore.Widget.Row, ranked: Bool) -> some View {
        HStack(spacing: 8) {
            if ranked && !small {
                Text("\(index + 1)")
                    .font(.system(size: 10, weight: .bold))
                    .monospacedDigit()
                    .foregroundStyle(palette.accent)
                    .frame(width: 20, height: 20)
                    .background(palette.accent.opacity(0.16), in: Circle())
            }
            VStack(alignment: .leading, spacing: 1) {
                Text(row.title).font(.system(size: small ? 12 : 13, weight: .semibold)).lineLimit(1)
                if !small, let subtitle = row.subtitle, !subtitle.isEmpty {
                    Text(subtitle).font(.caption2).foregroundStyle(palette.secondary).lineLimit(1)
                }
            }
            Spacer(minLength: 4)
            VStack(alignment: .trailing, spacing: 2) {
                if let value = rowValue(row), !small || row.delta == nil {
                    Text(value).font(.system(size: small ? 12 : 13, weight: .bold)).monospacedDigit().lineLimit(1)
                }
                if let delta = row.delta { pill(delta) }
            }
        }
        .frame(maxHeight: .infinity)
    }

    private func pill(_ delta: OpenMediaWidgetCore.Widget.Delta) -> some View {
        let color = palette.tone(delta.tone)
        return HStack(spacing: 3) {
            if !arrow(delta.text).isEmpty { Text(arrow(delta.text)).font(.system(size: 7)) }
            Text(delta.text).font(.system(size: 11, weight: .semibold)).monospacedDigit()
        }
        .foregroundStyle(color)
        .padding(.horizontal, 6)
        .padding(.vertical, 1.5)
        .background(color.opacity(0.16), in: Capsule())
        .lineLimit(1)
    }

    @ViewBuilder
    private func accessoryValue(_ widget: OpenMediaWidgetCore.Widget) -> some View {
        if let headline = widget.headline {
            Text(verbatim: "\(headline.label): \(value(headline.value, headline.unit))").font(.caption2).lineLimit(2)
            if let delta = headline.delta { Text(verbatim: "\(arrow(delta.text)) \(delta.text)").font(.caption2).lineLimit(1) }
        } else if let first = widget.rows?.first {
            Text(verbatim: "\(first.title) \(rowValue(first) ?? "")").font(.caption2).lineLimit(2)
        } else if let first = widget.tiles?.first {
            Text(verbatim: "\(first.label): \(value(first.value, first.unit))").font(.caption2).lineLimit(2)
        } else {
            Text("widget.open_app").font(.caption2).lineLimit(2)
        }
    }

    private func statusTitle(_ status: String) -> LocalizedStringKey {
        switch status {
        case "off": "widget.off"
        case "error": "widget.error"
        case "empty": "widget.empty"
        default: "widget.choose"
        }
    }

    /// A checklist row says done or not from `checked`: the stored `value` is always English.
    private func rowValue(_ row: OpenMediaWidgetCore.Widget.Row) -> String? {
        guard let checked = row.checked else { return row.value }
        return checked ? String(localized: "widget.done") : String(localized: "widget.open")
    }

    private func statusMessage(_ status: String) -> LocalizedStringKey {
        switch status {
        case "off": "widget.off_hint"
        case "error": "widget.error_hint"
        case "empty": "widget.empty_hint"
        default: "widget.open_app"
        }
    }

    private func arrow(_ text: String) -> String {
        switch text.trimmingCharacters(in: .whitespaces).first {
        case "+": "▲"
        case "-", "\u{2212}": "▼"
        default: ""
        }
    }

    private func value(_ value: String, _ unit: String?) -> String {
        guard let unit, !unit.isEmpty else { return value }
        return "\(value) \(unit)"
    }

    /// A date a `Text(_, style: .relative)` counts from by itself, so "updated 12 minutes ago"
    /// stays right between timeline reloads, which iOS rations.
    private func updatedDate(_ timestamp: Int64?) -> Date? {
        guard let timestamp else { return nil }
        return Date(timeIntervalSince1970: TimeInterval(timestamp))
    }
}

private struct GaugeView: View {
    let fraction: Double
    let ring: Bool
    let color: Color

    var body: some View {
        if ring {
            ZStack {
                Circle().stroke(color.opacity(0.2), lineWidth: 6)
                Circle()
                    .trim(from: 0, to: fraction)
                    .stroke(color, style: StrokeStyle(lineWidth: 6, lineCap: .round))
                    .rotationEffect(.degrees(-90))
            }
            .aspectRatio(1, contentMode: .fit)
            .frame(maxWidth: .infinity)
        } else {
            GeometryReader { proxy in
                ZStack(alignment: .leading) {
                    Capsule().fill(color.opacity(0.2))
                    Capsule().fill(color).frame(width: fraction > 0 ? max(proxy.size.height * 0.3, proxy.size.width * fraction) : 0)
                }
                .frame(height: min(proxy.size.height, 10))
                .frame(maxHeight: .infinity, alignment: .center)
            }
        }
    }
}

private struct Sparkline: View {
    let values: [Double]
    let color: Color

    var body: some View {
        GeometryReader { geometry in
            let low = values.min() ?? 0
            let span = (values.max() ?? low) - low
            let points = values.enumerated().map { index, value in
                CGPoint(
                    x: CGFloat(index) * geometry.size.width / CGFloat(max(1, values.count - 1)),
                    y: geometry.size.height * (1 - CGFloat(span == 0 ? 0.5 : (value - low) / span))
                )
            }
            ZStack {
                Path { path in
                    guard let first = points.first, let last = points.last else { return }
                    path.move(to: CGPoint(x: first.x, y: geometry.size.height))
                    points.forEach { path.addLine(to: $0) }
                    path.addLine(to: CGPoint(x: last.x, y: geometry.size.height))
                    path.closeSubpath()
                }
                .fill(LinearGradient(colors: [color.opacity(0.32), color.opacity(0)], startPoint: .top, endPoint: .bottom))
                Path { path in
                    for (index, point) in points.enumerated() {
                        if index == 0 { path.move(to: point) } else { path.addLine(to: point) }
                    }
                }
                .stroke(color, style: StrokeStyle(lineWidth: 2, lineCap: .round, lineJoin: .round))
                if let last = points.last {
                    Circle().fill(color).frame(width: 8, height: 8)
                        .overlay(Circle().stroke(color.opacity(0.25), lineWidth: 3))
                        .position(last)
                }
            }
        }
    }
}

@main
struct OpenMediaWidgets: SwiftUI.Widget {
    var body: some WidgetConfiguration {
        AppIntentConfiguration(kind: "CollectorWidget", intent: CollectorWidgetIntent.self, provider: Provider()) { entry in
            WidgetView(widget: entry.widget)
        }
        .configurationDisplayName(Text("widget.title"))
        .description(Text("widget.description"))
        .supportedFamilies([.systemSmall, .systemMedium, .systemLarge, .accessoryRectangular])
        .contentMarginsDisabled()
    }
}

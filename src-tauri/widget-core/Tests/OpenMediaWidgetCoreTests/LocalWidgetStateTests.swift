import Foundation
import XCTest
@testable import OpenMediaWidgetCore

/// Runs `shared/widget-state-vectors.json`, the cases the Rust and Kotlin reducers also pass.
final class LocalWidgetStateTests: XCTestCase {
    private struct Vectors: Decodable {
        struct Case: Decodable {
            struct Widget: Decodable {
                struct Counter: Decodable { let id: String; let step: Int64? }
                struct Item: Decodable { let id: String }
                let kind: String
                let id: String
                let counters: [Counter]?
                let items: [Item]?
                let resetEvery: String?
            }
            struct Action: Decodable {
                let kind: String
                let counterId: String?
                let itemId: String?
            }
            let name: String
            let widget: Widget
            let now: Int64
            let before: WidgetsStateFile
            let action: Action
            let after: WidgetsStateFile?
        }
        let cases: [Case]
    }

    func testSharedOperationVectors() throws {
        let url = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent()
            .appendingPathComponent("../../../../shared/widget-state-vectors.json")
            .standardizedFileURL
        let vectors = try JSONDecoder().decode(Vectors.self, from: Data(contentsOf: url))
        XCTAssertGreaterThanOrEqual(vectors.cases.count, 19)
        for item in vectors.cases {
            let spec: LocalWidgetSpec
            switch item.widget.kind {
            case "counter":
                var steps: [String: Int64] = [:]
                for counter in item.widget.counters ?? [] { steps[counter.id] = counter.step ?? 1 }
                spec = LocalWidgetSpec(kind: .counter, counterSteps: steps, resetEvery: item.widget.resetEvery ?? "never")
            case "checklist":
                spec = LocalWidgetSpec(
                    kind: .checklist,
                    itemIds: Set((item.widget.items ?? []).map(\.id)),
                    resetEvery: item.widget.resetEvery ?? "never")
            default:
                spec = LocalWidgetSpec(kind: .countdown)
            }
            let action: LocalWidgetAction
            switch item.action.kind {
            case "increment": action = .increment(counterId: item.action.counterId ?? "")
            case "decrement": action = .decrement(counterId: item.action.counterId ?? "")
            case "toggle": action = .toggle(itemId: item.action.itemId ?? "")
            default: action = .reset
            }
            var file = item.before
            do {
                try LocalWidgetReducer.apply(&file, widgetId: item.widget.id, spec: spec, action: action, now: item.now)
                XCTAssertEqual(file, item.after, item.name)
            } catch {
                XCTAssertNil(item.after, "\(item.name): refused but the vector expects a result")
            }
        }
    }

    func testPatchingASnapshotShowsTheTapAndAStaleDayReadsAsEmpty() throws {
        let json = """
        {"schema":3,"generatedAt":1,"default":null,"widgets":[
          {"collectorId":"local","collectorName":"Local","widgetId":"steps","name":"Steps","template":"counter",
           "status":"ok","updatedAt":null,"nextRunAt":null,"headline":null,"spark":null,
           "tiles":[{"id":"a","label":"A","value":"0","unit":null,"delta":null,"goal":null,"step":2}],
           "rows":null,"interactive":true,"resetEvery":"day"},
          {"collectorId":"local","collectorName":"Local","widgetId":"todo","name":"Todo","template":"checklist",
           "status":"ok","updatedAt":null,"nextRunAt":null,"headline":null,"spark":null,"tiles":null,
           "rows":[{"id":"x","title":"X","subtitle":null,"value":"Open","delta":null,"checked":false,"openTarget":null}],
           "interactive":true,"resetEvery":"never"}]}
        """
        var snapshot = try JSONDecoder().decode(WidgetSnapshot.self, from: Data(json.utf8))
        let now: Int64 = 1_789_000_000
        var file = WidgetsStateFile()
        let counter = try XCTUnwrap(LocalWidgetSpec(entry: snapshot.widgets[0]))
        try LocalWidgetReducer.apply(&file, widgetId: "steps", spec: counter, action: .increment(counterId: "a"), now: now)
        try LocalWidgetReducer.apply(&file, widgetId: "steps", spec: counter, action: .increment(counterId: "a"), now: now)
        snapshot.applyLocalState(widgetId: "steps", file: file, now: now)
        XCTAssertEqual(snapshot.widgets[0].tiles?.first?.value, "4")
        snapshot.applyLocalState(widgetId: "steps", file: file, now: now + 86_400)
        XCTAssertEqual(snapshot.widgets[0].tiles?.first?.value, "0", "yesterday's count is gone today")
        let list = try XCTUnwrap(LocalWidgetSpec(entry: snapshot.widgets[1]))
        try LocalWidgetReducer.apply(&file, widgetId: "todo", spec: list, action: .toggle(itemId: "x"), now: now)
        snapshot.applyLocalState(widgetId: "todo", file: file, now: now)
        XCTAssertEqual(snapshot.widgets[1].rows?.first?.checked, true)
        XCTAssertEqual(snapshot.widgets[1].rows?.first?.value, "Done")
    }

    func testADayEndsAtLocalMidnightNotAtMidnightUTC() throws {
        let colombo = try XCTUnwrap(TimeZone(identifier: "Asia/Colombo"))
        let key = { (iso: String) throws -> String in
            let date = try XCTUnwrap(ISO8601DateFormatter().date(from: iso))
            return LocalWidgetReducer.resetKey("day", now: LocalWidgetReducer.localSeconds(at: date, in: colombo))
        }
        XCTAssertNotEqual(try key("2026-12-24T17:30:00Z"), try key("2026-12-24T22:30:00Z"), "23:00 and 04:00 local")
        XCTAssertEqual(try key("2026-12-24T22:30:00Z"), try key("2026-12-25T01:30:00Z"), "04:00 and 07:00 local")
    }
}

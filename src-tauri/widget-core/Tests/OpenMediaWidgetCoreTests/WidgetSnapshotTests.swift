import Foundation
import XCTest
@testable import OpenMediaWidgetCore

final class WidgetSnapshotTests: XCTestCase {
    func testSharedSnapshotDecodesAndSelectionFallsBackToDefault() throws {
        let url = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent()
            .appendingPathComponent("../../../../shared/widget-snapshot.sample.json")
            .standardizedFileURL
        let snapshot = try JSONDecoder().decode(WidgetSnapshot.self, from: Data(contentsOf: url))
        XCTAssertEqual(snapshot.schema, 2)
        XCTAssertEqual(snapshot.widgets.count, 7)
        XCTAssertEqual(snapshot.selection(nil)?.widgetId, "drops")
        XCTAssertNil(snapshot.selection(.init(collectorId: "missing", widgetId: "missing")))
        XCTAssertEqual(snapshot.selection(.init(collectorId: "market.official.nanotek-lk", widgetId: "avg"))?.status, "stale")
    }
}

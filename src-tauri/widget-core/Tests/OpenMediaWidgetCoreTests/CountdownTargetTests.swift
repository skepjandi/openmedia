import XCTest
@testable import OpenMediaWidgetCore

final class CountdownTargetTests: XCTestCase {
    func testEveryTargetTheAppAcceptsIsRead() throws {
        let colombo = try XCTUnwrap(TimeZone(identifier: "Asia/Colombo"))
        let expected = [
            "2027-01-14": "2027-01-13T18:30:00Z",
            "2027-01-14T12:30": "2027-01-14T07:00:00Z",
            "2027-01-14T12:30:45": "2027-01-14T07:00:45Z",
            "2027-01-14T12:30Z": "2027-01-14T12:30:00Z",
            "2027-01-14T12:30:45.123Z": "2027-01-14T12:30:45Z",
            "2027-01-14T12:30:45+01:00": "2027-01-14T11:30:45Z",
        ]
        for (target, moment) in expected {
            let date = try XCTUnwrap(CountdownTarget.date(from: target, in: colombo), target)
            XCTAssertEqual(date, ISO8601DateFormatter().date(from: moment), target)
        }
        XCTAssertNil(CountdownTarget.date(from: "soon"))
    }
}

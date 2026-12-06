import Foundation
import XCTest
@testable import OpenMediaWidgetCore

final class CollectorExtractTests: XCTestCase {
    func testSharedVectors() throws {
        let url = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent()
            .appendingPathComponent("../../../../shared/collector-extract-vectors.json")
            .standardizedFileURL
        let fixture = try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as! [String: Any]
        let cases = fixture["cases"] as! [[String: Any]]
        let decoder = JSONDecoder()
        for item in cases {
            let name = item["name"] as! String
            let body = item["body"] as! String
            let source = try decoder.decode(CollectorExtract.Source.self, from: JSONSerialization.data(withJSONObject: item["from"]!))
            let parse = try decoder.decode(CollectorExtract.Parse.self, from: JSONSerialization.data(withJSONObject: item["parse"]!))
            if item["failure"] as? Bool == true {
                XCTAssertThrowsError(try CollectorExtract.value(body: body, source: source, parse: parse), name)
            } else {
                let value = try CollectorExtract.value(body: body, source: source, parse: parse)
                if let expected = item["expected"] as? String {
                    XCTAssertEqual(value as? String, expected, name)
                } else if let expected = item["expected"] as? NSNumber {
                    guard let actual = value as? Double else {
                        XCTFail("Expected number for \(name)")
                        continue
                    }
                    XCTAssertEqual(actual, expected.doubleValue, accuracy: 0.000_001, name)
                } else {
                    XCTFail("Missing expected value for \(name)")
                }
            }
        }
    }
}

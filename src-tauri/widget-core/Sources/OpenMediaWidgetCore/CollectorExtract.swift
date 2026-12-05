import Foundation

public enum CollectorExtract {
    public enum Failure: Error, Equatable {
        case invalidJSON
        case missingPath
        case invalidValue
        case invalidPattern
        case noMatch
        case outOfRange
    }

    public enum Source: Decodable {
        case body
        case path(String)

        private enum Keys: String, CodingKey { case kind, path }

        public init(from decoder: Decoder) throws {
            let values = try decoder.container(keyedBy: Keys.self)
            switch try values.decode(String.self, forKey: .kind) {
            case "body": self = .body
            case "path": self = .path(try values.decode(String.self, forKey: .path))
            default: throw DecodingError.dataCorruptedError(forKey: .kind, in: values, debugDescription: "Unsupported source")
            }
        }
    }

    public struct Parse: Decodable {
        public enum Kind: String, Decodable { case number, text, regex }
        public let kind: Kind
        public let min: Double?
        public let max: Double?
        public let decimal: String?
        public let maxChars: Int?
        public let pattern: String?
        public let group: Int?
        public let number: Bool?
    }

    public static func value(body: String, source: Source, parse: Parse) throws -> Any {
        let raw: String
        switch source {
        case .body: raw = body
        case .path(let path): raw = try jsonText(body: body, path: path)
        }
        switch parse.kind {
        case .number:
            let number = try numberValue(raw, decimal: parse.decimal == "comma" ? "," : ".")
            guard parse.min.map({ number >= $0 }) ?? true,
                  parse.max.map({ number <= $0 }) ?? true else { throw Failure.outOfRange }
            return number
        case .text:
            let text = raw.split(whereSeparator: \.isWhitespace).joined(separator: " ")
            guard !text.isEmpty, text.count <= (parse.maxChars ?? 500) else { throw Failure.invalidValue }
            return text
        case .regex:
            guard let pattern = parse.pattern, let regex = try? NSRegularExpression(pattern: pattern) else {
                throw Failure.invalidPattern
            }
            let ns = raw as NSString
            let group = parse.group ?? 1
            guard let match = regex.firstMatch(in: raw, range: NSRange(location: 0, length: ns.length)),
                  group < match.numberOfRanges else { throw Failure.noMatch }
            let matchRange = match.range(at: group)
            guard matchRange.location != NSNotFound, let range = Range(matchRange, in: raw) else { throw Failure.noMatch }
            let captured = String(raw[range]).trimmingCharacters(in: .whitespacesAndNewlines)
            guard !captured.isEmpty else { throw Failure.noMatch }
            if parse.number == true { return try numberValue(captured, decimal: ".") }
            return String(captured.prefix(500))
        }
    }

    public static func jsonText(body: String, path: String) throws -> String {
        guard let data = body.data(using: .utf8), let root = try? JSONSerialization.jsonObject(with: data) else {
            throw Failure.invalidJSON
        }
        var current: Any = root
        for segment in path.split(separator: ".", omittingEmptySubsequences: false) {
            guard !segment.isEmpty else { throw Failure.missingPath }
            let key = String(segment.prefix { $0 != "[" })
            if !key.isEmpty {
                guard let object = current as? [String: Any], let next = object[key] else { throw Failure.missingPath }
                current = next
            }
            var suffix = key.isEmpty ? String(segment) : String(segment.dropFirst(key.count))
            while !suffix.isEmpty {
                guard suffix.first == "[", let close = suffix.firstIndex(of: "]") else { throw Failure.missingPath }
                let digits = suffix[suffix.index(after: suffix.startIndex)..<close]
                guard !digits.isEmpty, digits.allSatisfy(\.isNumber), let index = Int(digits),
                      let array = current as? [Any], array.indices.contains(index) else { throw Failure.missingPath }
                current = array[index]
                suffix = String(suffix[suffix.index(after: close)...])
            }
        }
        if let text = current as? String { return text }
        if let number = current as? NSNumber, CFGetTypeID(number) != CFBooleanGetTypeID() { return number.stringValue }
        throw Failure.invalidValue
    }

    private static func numberValue(_ raw: String, decimal: Character) throws -> Double {
        let group: Character = decimal == "." ? "," : "."
        var cleaned = ""
        let chars = Array(raw.trimmingCharacters(in: .whitespacesAndNewlines))
        var index = 0
        while index < chars.count {
            let char = chars[index]
            let started = cleaned.contains(where: \.isNumber)
            if char.isASCII && char.isNumber || char == "-" && cleaned.isEmpty {
                cleaned.append(char)
            } else if char == decimal && started {
                guard !cleaned.contains(".") else { throw Failure.invalidValue }
                cleaned.append(".")
            } else if char == decimal && chars.dropFirst(index + 1).first?.isNumber == true {
                cleaned.append("0.")
            } else if started && (char == group || char.isWhitespace || char == "'") {
                // Thousands separators are discarded.
            } else if started {
                break
            } else {
                cleaned = ""
            }
            index += 1
        }
        guard let number = Double(cleaned), number.isFinite else { throw Failure.invalidValue }
        return number
    }
}

import CoreFoundation

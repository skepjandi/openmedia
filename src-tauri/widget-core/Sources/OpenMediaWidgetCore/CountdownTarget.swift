import Foundation

/// The moment a countdown counts to. Rust accepts a date, or a date and time with optional seconds,
/// fraction and zone (`valid_target` in `collectors/local_widgets.rs`); every one of them has to
/// read here, or the widget is blank. Without a zone it is the reader's own time.
public enum CountdownTarget {
    public static func date(from value: String, in zone: TimeZone = .current) -> Date? {
        let text = value.replacingOccurrences(of: #"\.\d+"#, with: "", options: .regularExpression)
        let formatter = DateFormatter()
        formatter.calendar = Calendar(identifier: .gregorian)
        // A fixed format: the reader's own 12-hour clock or digits must not change how it is read.
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = zone
        for format in [
            "yyyy-MM-dd", "yyyy-MM-dd'T'HH:mm", "yyyy-MM-dd'T'HH:mm:ss",
            "yyyy-MM-dd'T'HH:mmXXXXX", "yyyy-MM-dd'T'HH:mm:ssXXXXX",
        ] {
            formatter.dateFormat = format
            if let date = formatter.date(from: text) { return date }
        }
        return nil
    }
}

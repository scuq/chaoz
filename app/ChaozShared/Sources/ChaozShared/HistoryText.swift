import Foundation
import ChaozCore

/// The texts of the history window, apart from the views for the tests (F034).
@MainActor
public enum HistoryText {
    /// The first line of a row: the time and the author, with a mark for an agent.
    public static func title(_ v: VersionEntry, calendar: Calendar = .current, now: Date = Date()) -> String {
        let at = Date(timeIntervalSince1970: Double(v.atMs) / 1000)
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.timeZone = calendar.timeZone
        f.dateFormat = calendar.isDate(at, inSameDayAs: now) ? "HH:mm" : "yyyy-MM-dd HH:mm"
        let who = v.author.isEmpty ? "before the history" : v.author
        return "\(f.string(from: at))  ·  \(who)\(v.agent ? " (agent)" : "")"
    }
}

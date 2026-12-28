import Foundation
import ChaozCore
import UserNotifications

/// The plan of the reminders of the tasks (F106, ADR-047), with no system call, so that the tests
/// can check it. A reminder has an id from its note, its time, and its text.
public struct ReminderPlan: Equatable {
    public struct Entry: Equatable {
        public let id: String
        public let note: String
        /// The item with the task: a row of an outline, or the note for a task line of a text.
        public let item: String
        public let date: Date
        public let text: String
        public let at: String
    }

    /// macOS and iOS keep at most 64 pending notifications of an app.
    public static let maxPending = 60
    /// At most this many missed reminders show at once.
    public static let maxMissed = 5
    /// A missed reminder older than this does not show.
    public static let missedWindow: TimeInterval = 7 * 86400

    /// The reminders to schedule, the earliest first.
    public var schedule: [Entry] = []
    /// The reminders that are due and were never scheduled: they show now.
    public var now: [Entry] = []
    /// The ids that are scheduled or shown, for the next plan.
    public var known: Set<String> = []

    /// The local time of "YYYY-MM-DD HH:MM".
    public static func date(_ at: String, calendar: Calendar = .current) -> Date? {
        let p = at.split(whereSeparator: { $0 == "-" || $0 == " " || $0 == ":" }).compactMap { Int($0) }
        guard p.count == 5 else { return nil }
        return calendar.date(from: DateComponents(year: p[0], month: p[1], day: p[2], hour: p[3], minute: p[4]))
    }

    public static func entries(_ rows: [Reminder], calendar: Calendar = .current) -> [Entry] {
        rows.compactMap { r in
            date(r.at, calendar: calendar).map { Entry(id: "chaoz.reminder|\(r.note)|\(r.at)|\(r.text)", note: r.note, item: r.item, date: $0, text: r.text, at: r.at) }
        }
    }

    /// `known` nil: the first start of the app; the reminders of the past do not show.
    public static func make(_ entries: [Entry], known: Set<String>?, now: Date) -> ReminderPlan {
        var plan = ReminderPlan()
        let past = entries.filter { $0.date <= now }
        let future = entries.filter { $0.date > now }
        if let known {
            plan.now = Array(past.filter { !known.contains($0.id) && now.timeIntervalSince($0.date) < missedWindow }.suffix(maxMissed))
        }
        plan.schedule = Array(future.prefix(maxPending))
        plan.known = Set(past.map(\.id)).union(plan.schedule.map(\.id))
        return plan
    }
}

/// The task of a reminder that the user clicked or tapped.
public struct ReminderTarget: Equatable {
    public let note: String
    /// The item with the task: a row of an outline, or the note for a task line of a text.
    public let item: String
    /// The text of the task, to find its line in a text note.
    public let text: String

    public init(note: String, item: String, text: String) {
        self.note = note
        self.item = item
        self.text = text
    }
}

/// Shows the reminders of the tasks as notifications of macOS and iOS (F106, F115). A scheduled
/// notification shows also when the app does not run; a reminder that came by sync while the app
/// did not run shows at the next start. A click or a tap opens the note at the task.
@MainActor
public final class Reminders: NSObject, UNUserNotificationCenterDelegate {
    private static let knownKey = "chaoz.reminders.known"
    private var last: [ReminderPlan.Entry]?
    /// No notification before start: the snapshot mode and the benchmarks never start it.
    private var started = false
    public var onOpen: ((ReminderTarget) -> Void)?

    /// Notifications need an app bundle: `swift run` and the tests have none.
    private var center: UNUserNotificationCenter? {
        Bundle.main.bundleIdentifier == nil ? nil : UNUserNotificationCenter.current()
    }

    public func start() {
        guard let center else { return }
        started = true
        center.delegate = self
        center.requestAuthorization(options: [.alert, .sound]) { _, _ in }
    }

    /// Plans the notifications again if the reminders changed.
    public func update(_ store: ChaozStore) {
        guard started, let center, let rows = try? store.reminders() else { return }
        let entries = ReminderPlan.entries(rows)
        guard entries != last else { return }
        last = entries
        let d = UserDefaults.standard
        let known = (d.array(forKey: Self.knownKey) as? [String]).map(Set.init)
        let plan = ReminderPlan.make(entries, known: known, now: Date())
        d.set(Array(plan.known), forKey: Self.knownKey)
        let wanted = Set(plan.schedule.map(\.id))
        center.getPendingNotificationRequests { pending in
            let mine = pending.map(\.identifier).filter { $0.hasPrefix("chaoz.reminder|") }
            let gone = mine.filter { !wanted.contains($0) }
            if !gone.isEmpty { center.removePendingNotificationRequests(withIdentifiers: gone) }
            let have = Set(mine)
            for e in plan.schedule where !have.contains(e.id) {
                let parts = Calendar.current.dateComponents([.year, .month, .day, .hour, .minute], from: e.date)
                center.add(Self.request(e, trigger: UNCalendarNotificationTrigger(dateMatching: parts, repeats: false)))
            }
            for e in plan.now {
                center.add(Self.request(e, trigger: nil))
            }
        }
    }

    /// The 8-bit chime of a reminder (F107), in the resources of the app bundle (on iOS from
    /// scripts/ios-project.py). scripts/chime-wav.mjs makes it; the notification settings of the
    /// system turn it off.
    public nonisolated static let soundFile = "Reminder.wav"

    nonisolated static func request(_ e: ReminderPlan.Entry, trigger: UNNotificationTrigger?, bundle: Bundle = .main) -> UNNotificationRequest {
        let c = UNMutableNotificationContent()
        c.title = e.text.isEmpty ? "Reminder" : e.text
        c.body = e.at
        c.sound = bundle.url(forResource: soundFile, withExtension: nil) == nil
            ? .default : UNNotificationSound(named: UNNotificationSoundName(soundFile))
        c.userInfo = ["note": e.note, "item": e.item, "text": e.text]
        return UNNotificationRequest(identifier: e.id, content: c, trigger: trigger)
    }

    /// The task of the user info of a notification. A notification of an older version has only the note.
    nonisolated static func target(_ info: [AnyHashable: Any]) -> ReminderTarget? {
        guard let note = info["note"] as? String else { return nil }
        return ReminderTarget(note: note, item: info["item"] as? String ?? note, text: info["text"] as? String ?? "")
    }

    public nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification,
                                            withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void) {
        completionHandler([.banner, .sound, .list])
    }

    public nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
                                            withCompletionHandler completionHandler: @escaping () -> Void) {
        let target = Self.target(response.notification.request.content.userInfo)
        DispatchQueue.main.async {
            MainActor.assumeIsolated {
                if let target { self.onOpen?(target) }
            }
        }
        completionHandler()
    }
}

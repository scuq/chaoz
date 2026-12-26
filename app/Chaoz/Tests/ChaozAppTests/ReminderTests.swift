import ChaozCore
import Foundation
import Testing
@testable import ChaozApp

/// F106: the plan of the notifications of the reminders of tasks.
@Suite struct ReminderTests {
    var cal: Calendar {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = TimeZone(identifier: "Europe/Vienna")!
        return c
    }

    func entries(_ ats: [String]) -> [ReminderPlan.Entry] {
        ReminderPlan.entries(ats.map { Reminder(note: "n", item: "n", at: $0, text: "call \($0)") }, calendar: cal)
    }

    @Test func aMarkIsALocalTime() {
        let d = ReminderPlan.date("2026-12-22 14:30", calendar: cal)!
        #expect(cal.dateComponents([.year, .month, .day, .hour, .minute], from: d) == DateComponents(year: 2026, month: 12, day: 22, hour: 14, minute: 30))
        #expect(ReminderPlan.date("2026-12-22", calendar: cal) == nil)
    }

    @Test func theFutureIsScheduledAndTheMissedShowOnce() {
        let now = ReminderPlan.date("2026-12-21 12:00", calendar: cal)!
        let e = entries(["2026-12-21 08:00", "2026-12-21 13:00", "2026-12-22 09:00"])
        // The first start: nothing of the past shows.
        let first = ReminderPlan.make(e, known: nil, now: now)
        #expect(first.now.isEmpty)
        #expect(first.schedule.map(\.at) == ["2026-12-21 13:00", "2026-12-22 09:00"])
        // A reminder that came by sync for a time in the past shows once.
        let synced = entries(["2026-12-21 10:00"]) + e
        let next = ReminderPlan.make(synced, known: first.known, now: now)
        #expect(next.now.map(\.at) == ["2026-12-21 10:00"])
        #expect(ReminderPlan.make(synced, known: next.known, now: now).now.isEmpty)
        // A scheduled reminder does not show a second time when its time passed.
        let later = ReminderPlan.date("2026-12-21 14:00", calendar: cal)!
        #expect(ReminderPlan.make(synced, known: next.known, now: later).now.isEmpty)
    }
}

/// F107: the chime of a reminder is in the resources that scripts/build-app.sh copies.
@Suite struct ReminderSoundTests {
    @Test func theChimeIsAShortWav() throws {
        let url = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("Resources").appendingPathComponent(Reminders.soundFile)
        let data = try Data(contentsOf: url)
        #expect(data.prefix(4) == Data("RIFF".utf8))
        #expect(data.count < 22050 * 2 * 30, "macOS plays a notification sound of at most 30 seconds")
    }
}

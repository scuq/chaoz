import ChaozCore
import Foundation
import Testing
@testable import ChaozShared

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

    /// F115: the notification has the chime, and its user info finds the task again.
    @Test func theNotificationHasTheChimeAndFindsTheTask() throws {
        let e = ReminderPlan.entries([Reminder(note: "n", item: "row", at: "2027-01-02 09:30", text: "call the bank")], calendar: cal)[0]
        let r = Reminders.request(e, trigger: nil)
        #expect(r.identifier == e.id)
        #expect(r.content.title == "call the bank")
        #expect(r.content.body == "2027-01-02 09:30")
        #expect(r.content.sound != nil)
        #expect(Reminders.target(r.content.userInfo) == ReminderTarget(note: "n", item: "row", text: "call the bank"))
        #expect(Reminders.target(["note": "old"]) == ReminderTarget(note: "old", item: "old", text: ""), "a notification of an older version")
        #expect(Reminders.target([:]) == nil)
    }
}

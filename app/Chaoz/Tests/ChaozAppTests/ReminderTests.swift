import ChaozCore
import Foundation
import Testing
@testable import ChaozApp
import ChaozShared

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

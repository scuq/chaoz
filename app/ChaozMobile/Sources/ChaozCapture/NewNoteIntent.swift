import AppIntents
import Foundation

/// New Note (F114, principle 2): opens the app with a new note and the keyboard up. The widget,
/// the Control Center control, the Action button, and Shortcuts run it.
public struct NewNoteIntent: AppIntent {
    public static let title: LocalizedStringResource = "New Note"
    public static let description = IntentDescription("Opens chaoz with a new note and the keyboard up.")
    public static let openAppWhenRun = true

    public init() {}

    @MainActor
    public func perform() async throws -> some IntentResult {
        CaptureRequests.requestNewNote()
        return .result()
    }
}

/// A request of an intent to the app. The intent can run before the window of the app exists,
/// so the request waits until the app takes it.
@MainActor
public enum CaptureRequests {
    public static let newNote = Notification.Name("at.73c.chaoz.newNote")
    private static var pending = false

    public static func requestNewNote() {
        pending = true
        NotificationCenter.default.post(name: newNote, object: nil)
    }

    /// True once after each request.
    public static func take() -> Bool {
        defer { pending = false }
        return pending
    }
}

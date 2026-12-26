import Foundation

/// The location of the store that the app and the command-line tool share (ADR-016).
public enum StoreLocation {
    /// The bundle identifier of the app.
    public static let bundleIdentifier = "at.73c.chaoz"
    /// The store file, relative to the home folder of the user.
    public static let relativePath = "Library/Application Support/chaoz/chaoz.db"

    /// The App Group of the iOS app and its extensions, in the iOS form (ADR-048).
    public static let iosAppGroup = "group.at.73c.chaoz"

    #if os(iOS)
    /// chaoz.db in the App Group container that the app, the share extension, and the widget share.
    /// With no App Group in the signature (a test or the Simulator with no team), the store is in
    /// the Application Support folder of the program.
    public static func defaultStore() -> URL {
        let dir = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: iosAppGroup)
            ?? FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("chaoz")
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir.appendingPathComponent("chaoz.db")
    }
    #else
    /// ~/Library/Application Support/chaoz/chaoz.db in the real home folder. In the sandbox,
    /// the home folder of Foundation is the container of the app, so the path comes from the
    /// user database. The app reaches the folder with a file exception in its entitlements.
    public static func defaultStore() -> URL {
        let db = realHome().appendingPathComponent(relativePath)
        try? FileManager.default.createDirectory(at: db.deletingLastPathComponent(), withIntermediateDirectories: true)
        return db
    }

    /// The home folder of the user, also in the sandbox.
    public static func realHome() -> URL {
        if let pw = getpwuid(getuid()), let dir = pw.pointee.pw_dir {
            return URL(fileURLWithPath: String(cString: dir), isDirectory: true)
        }
        return FileManager.default.homeDirectoryForCurrentUser
    }
    #endif
}

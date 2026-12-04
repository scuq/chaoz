import Foundation

/// The location of the store that the app and the command-line tool share (ADR-016).
public enum StoreLocation {
    /// The bundle identifier of the app.
    public static let bundleIdentifier = "at.73c.chaoz"
    /// The store file, relative to the home folder of the user.
    public static let relativePath = "Library/Application Support/chaoz/chaoz.db"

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
}

import Foundation

/// The location of the store that the app and the command-line tool share (ADR-007).
public enum StoreLocation {
    /// The App Group of chaoz.
    public static let appGroup = "group.6X9SR4MVJ7.at.73c.chaoz"
    /// The bundle identifier of the app.
    public static let bundleIdentifier = "at.73c.chaoz"

    /// The store file. A build signed with the App Group uses the group container. macOS
    /// gives the path of the container also to a build with no signature, but refuses to make
    /// files in it, so such a build uses Application Support/chaoz, as the command-line tool does.
    public static func defaultStore() -> URL {
        let fm = FileManager.default
        if let group = fm.containerURL(forSecurityApplicationGroupIdentifier: appGroup) {
            try? fm.createDirectory(at: group, withIntermediateDirectories: true)
            let db = group.appendingPathComponent("chaoz.db")
            if fm.isWritableFile(atPath: db.path) || fm.createFile(atPath: db.path, contents: nil) { return db }
        }
        let dir = fm.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support/chaoz")
        try? fm.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir.appendingPathComponent("chaoz.db")
    }
}

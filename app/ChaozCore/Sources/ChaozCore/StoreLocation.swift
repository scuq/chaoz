import Foundation

/// The location of the store that the app and the command-line tool share (ADR-007).
public enum StoreLocation {
    /// The App Group of chaoz.
    public static let appGroup = "group.6X9SR4MVJ7.at.73c.chaoz"
    /// The bundle identifier of the app.
    public static let bundleIdentifier = "at.73c.chaoz"

    /// The store file in the App Group container, or nil if the process has no access to the group.
    public static func defaultStore() -> URL? {
        FileManager.default
            .containerURL(forSecurityApplicationGroupIdentifier: appGroup)?
            .appendingPathComponent("chaoz.db")
    }
}

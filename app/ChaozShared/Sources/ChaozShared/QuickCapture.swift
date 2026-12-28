import ChaozCore
import Foundation

/// Quick capture from outside the app (F114, principle 2): the share extension of iOS gives
/// text, web addresses, and images, and each capture becomes one new note at the top of All
/// Notes, with no title, folder, or tag to choose. The extension and the app write to the same
/// store at the same time: the store waits for the other writer (WAL, busy timeout).
public enum QuickCapture {
    /// An image of a capture: the bytes and a name for the Markdown label.
    public struct Image {
        public var data: Data
        public var name: String

        public init(data: Data, name: String) {
            self.data = data
            self.name = name
        }
    }

    /// The text of the note: the text first, then each address that the text does not have
    /// yet, each on its own line, then the images. Empty if the capture has nothing.
    public static func text(text: String?, urls: [URL], images: [String]) -> String {
        var lines: [String] = []
        let body = (text ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        if !body.isEmpty { lines.append(body) }
        for u in urls where !body.contains(u.absoluteString) {
            lines.append(u.absoluteString)
        }
        lines.append(contentsOf: images)
        return lines.joined(separator: "\n")
    }

    /// Keeps the images as attachments and writes one new note at the top. Gives the id of the
    /// note, or nil if the capture has nothing.
    @discardableResult
    public static func save(text: String?, urls: [URL], images: [Image], in store: ChaozStore) throws -> String? {
        let refs = try images.map { i -> String in
            let a = try store.putAttachment(data: i.data)
            let label = i.name.replacingOccurrences(of: "[", with: "").replacingOccurrences(of: "]", with: "")
            return a.mime.hasPrefix("image/") ? "![\(label)](att:\(a.hash))" : "[\(label)](att:\(a.hash))"
        }
        let note = Self.text(text: text, urls: urls, images: refs)
        guard !note.isEmpty else { return nil }
        return try store.create(position: .firstIn(parent: rootId()), text: note)
    }
}

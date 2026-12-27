import Foundation
import ChaozCore

/// The texts and the checks of Settings › AI Endpoints, apart from the views for the tests (F035).
public enum EndpointText {
    public static let scopes = ["All Notes", "Notes with a Tag", "The Open Note"]

    /// The items of the scope menu. An endpoint with selected notes gets a fourth item that keeps them.
    public static func scopeItems(keeping notes: [String]) -> [String] {
        notes.isEmpty ? scopes : scopes + [notes.count == 1 ? "Its 1 note" : "Its \(notes.count) notes"]
    }

    /// The item of the scope menu for an endpoint: All Notes, Notes with a Tag, or Its Notes.
    public static func scopeIndex(_ s: EndpointSpec) -> Int {
        switch s.scope {
        case "tag": 1
        case "notes": 3
        default: 0
        }
    }

    public static func scope(_ s: EndpointSpec) -> String {
        let base: String
        switch s.scope {
        case "tag": base = "#\(s.tag)"
        case "notes": base = s.notes.count == 1 ? "1 note" : "\(s.notes.count) notes"
        default: base = "All notes"
        }
        return s.shared ? base + " + shared" : base
    }

    public static func rights(_ s: EndpointSpec) -> String {
        (["read"] + (s.write ? ["write"] : []) + (s.create ? ["create"] : [])).joined(separator: ", ")
            + (s.mark.isEmpty ? "" : ", marks #\(s.mark)")
    }

    /// The endpoint of the form, or the reason why the form is not complete. `keptNotes` are the
    /// notes of the endpoint that the form changes, for the scope item Its Notes.
    public static func spec(name: String, scopeIndex: Int, tag: String, openNote: String?, keptNotes: [String] = [], shared: Bool, write: Bool, create: Bool,
                     ends: Date?, mark: String = "") -> Result<EndpointSpec, EndpointFormError> {
        let n = name.trimmingCharacters(in: .whitespaces)
        if n.isEmpty { return .failure(.init(text: "Type a name for the endpoint.")) }
        let m = mark.trimmingCharacters(in: .whitespaces).trimmingCharacters(in: CharacterSet(charactersIn: "#"))
        if m.contains(where: { $0.isWhitespace || $0 == "#" }) { return .failure(.init(text: "The mark tag is one word with no space.")) }
        var scope = "all", t = "", notes: [String] = []
        switch scopeIndex {
        case 1:
            t = tag.trimmingCharacters(in: .whitespaces).trimmingCharacters(in: CharacterSet(charactersIn: "#"))
            if t.isEmpty { return .failure(.init(text: "Type the tag of the notes.")) }
            scope = "tag"
        case 2:
            guard let openNote else { return .failure(.init(text: "Open a note first.")) }
            scope = "notes"
            notes = [openNote]
        case 3:
            if keptNotes.isEmpty { return .failure(.init(text: "Open a note first.")) }
            scope = "notes"
            notes = keptNotes
        default: break
        }
        let endsMs = ends.map { UInt64(max(0, $0.timeIntervalSince1970) * 1000) } ?? 0
        return .success(EndpointSpec(name: n, scope: scope, tag: t, notes: notes, shared: shared, write: write, create: create, endsMs: endsMs, mark: m))
    }

    public static func call(_ c: EndpointCall, title: (String) -> String?) -> String {
        let f = DateFormatter()
        f.dateFormat = "yyyy-MM-dd HH:mm:ss"
        let at = f.string(from: Date(timeIntervalSince1970: Double(c.atMs) / 1000))
        let note = c.note.isEmpty ? "" : "  " + (title(c.note) ?? c.note)
        return "\(at)  \(c.tool)\(note)"
    }
}

public struct EndpointFormError: Error, Equatable {
    public let text: String
    public init(text: String) { self.text = text }
}

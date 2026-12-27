import Foundation
import ChaozCore

/// The texts of a help request (F036), apart from the views so that a test reads them.
public enum HelpText {
    /// The line of the bar over the note. Empty for no request or a canceled request: the bar hides.
    public static func bar(_ r: HelpRequest?) -> String {
        guard let r else { return "" }
        let asked = "“\(r.text)”"
        let agent = r.agent.isEmpty ? "An agent" : r.agent
        switch r.state {
        case .open: return "Ask AI: \(asked). No agent took the request yet."
        case .taken: return "\(agent) works on the request \(asked)."
        case .done: return r.answer.isEmpty ? "\(agent) finished the request \(asked)." : "\(agent): \(r.answer)"
        case .canceled: return ""
        }
    }

    /// The mark in the note list. Empty if the note has no request that the user must see.
    public static func mark(_ s: RequestState?) -> String {
        switch s {
        case .open: "Ask AI"
        case .taken: "AI works"
        case .done: "AI answered"
        default: ""
        }
    }

    /// The title of Edit › Undo AI Change, with the name of the agent if there is a change.
    public static func undoTitle(_ agent: String?) -> String {
        guard let agent, !agent.isEmpty else { return "Undo AI Change" }
        return "Undo Change of \(agent)"
    }

    /// The title of the button that ends the request.
    public static func endTitle(_ s: RequestState) -> String { s == .done ? "Dismiss" : "Cancel Request" }

    /// The versions that Show Changes opens: the versions of the agent, the newest first.
    public static func changes(_ r: HelpRequest?) -> [UInt64] {
        guard let r, r.state == .done else { return [] }
        return r.versions.reversed()
    }
}

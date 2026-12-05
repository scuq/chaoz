import Foundation

/// The letter commands of the command mode (F013): the keys of vi, and families of two letters.
/// The first letter names the family: d delete, y copy, m move, z fold, f focus, g go.
enum LetterCommand: String, CaseIterable {
    case down = "j", up = "k", extendDown = "J", extendUp = "K"
    case collapseOrParent = "h", expand = "l"
    case first = "gg", last = "G", openAsNote = "go"
    case editStart = "i", editEnd = "a", edit = "ee"
    case addBelow = "o", addAbove = "O"
    case trash = "dd", copy = "yy", indent = ">>", outdent = "<<", task = "tt"
    case moveDown = "mj", moveUp = "mk", moveToTop = "mt", moveToEnd = "mb"
    case collapse = "zc", expandBranch = "zo", collapseAll = "zM", expandAll = "zR", hideDone = "zd"
    case focusBranch = "ff", focusParent = "fu"
    case undo = "u", duplicate = "yp", paste = "p"

    static let byKeys = Dictionary(uniqueKeysWithValues: allCases.map { ($0.rawValue, $0) })

    /// True if a command starts with the keys and has more of them.
    static func isPrefix(_ keys: String) -> Bool {
        allCases.contains { $0.rawValue.count > keys.count && $0.rawValue.hasPrefix(keys) }
    }
}

extension Outliner {
    /// A letter of the command mode: it runs a command, or waits for the next letter of a
    /// family. A wait longer than 1.5 s starts again.
    func letterKey(_ c: String) -> Bool {
        if let t = pendingSince, Date().timeIntervalSince(t) > 1.5 { pendingKeys = "" }
        var keys = pendingKeys + c
        if LetterCommand.byKeys[keys] == nil, !LetterCommand.isPrefix(keys) { keys = c }
        if let cmd = LetterCommand.byKeys[keys] {
            pendingKeys = ""
            timed(cmd.rawValue) { run(cmd) }
            return true
        }
        if LetterCommand.isPrefix(keys) {
            let since = Date()
            pendingKeys = keys
            pendingSince = since
            // The status line does not show the letters after the wait is over.
            DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { [weak self] in
                if let self, self.pendingSince == since { self.pendingKeys = "" }
            }
            return true
        }
        pendingKeys = ""
        return false
    }

    func run(_ cmd: LetterCommand) {
        let nodes = list.selectedNodes
        let n = nodes.last
        switch cmd {
        case .down, .up, .extendDown, .extendUp:
            list.moveSelection(by: cmd == .down || cmd == .extendDown ? 1 : -1, extend: cmd == .extendDown || cmd == .extendUp)
        case .collapseOrParent: list.collapseOrParent()
        case .expand: list.expandCurrent()
        case .first: list.selectEdge(last: false)
        case .last: list.selectEdge(last: true)
        case .openAsNote: openAsNote()
        case .editStart: if let f = nodes.first { beginEdit(f, at: 0) }
        case .editEnd, .edit: if let f = nodes.first { beginEdit(f) }
        case .addBelow, .addAbove: startAdding(cmd == .addBelow ? .below : .above, to: n ?? note)
        case .trash: trash(nodes)
        case .copy: copyItems()
        case .indent: indent(nodes, caret: nil)
        case .outdent: outdent(nodes, caret: nil)
        case .task: toggleTask(nodes)
        case .moveDown, .moveUp: if let f = nodes.first { step(f, down: cmd == .moveDown, caret: nil) }
        case .moveToTop, .moveToEnd: if let f = nodes.first { moveToEdge(f, down: cmd == .moveToEnd, caret: nil) }
        case .collapse: if let n, n.expanded, !n.children.isEmpty { list.toggle(n) }
        case .expandBranch: if let n, !n.expanded, !n.children.isEmpty { list.toggle(n) }
        case .collapseAll: collapse(toDepth: 1)
        case .expandAll: expandAll()
        case .hideDone: hidesDone.toggle()
        case .focusBranch: focusBranch()
        case .focusParent: focusParent()
        case .undo: undo()
        case .duplicate: duplicate(nodes)
        case .paste: pasteItems()
        }
    }
}

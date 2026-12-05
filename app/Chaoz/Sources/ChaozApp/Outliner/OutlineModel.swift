import ChaozCore
import ChaozEditor
import Foundation

/// One item of the outline, a copy of the item in the store (F011 spike, ADR-008).
final class OutlineNode {
    let id: String
    var text: String
    weak var parent: OutlineNode?
    var children: [OutlineNode] = []
    /// The measured height of the row; nil until the row was on the screen.
    var height: Double?
    /// The height from the length of the text, until the row is measured.
    var estimate: Double?
    /// The children show.
    var expanded = true
    /// Not a task, an open task, or a done task (F016).
    var state: TaskState

    init(id: String, text: String, state: TaskState = .none) {
        self.id = id
        self.text = text
        self.state = state
    }

    var index: Int { parent?.children.firstIndex { $0 === self } ?? 0 }
    var previousSibling: OutlineNode? { index > 0 ? parent?.children[index - 1] : nil }
    var nextSibling: OutlineNode? {
        guard let p = parent else { return nil }
        let i = index
        return i + 1 < p.children.count ? p.children[i + 1] : nil
    }
    /// 0 for a top-level item.
    var depth: Int { parent.map { $0.depth + 1 } ?? -1 }
    var count: Int { 1 + children.reduce(0) { $0 + $1.count } }
}

/// A place in the outline: the parent and the index among its children.
struct OutlinePlace: Equatable {
    let parent: OutlineNode
    let index: Int
    static func == (a: OutlinePlace, b: OutlinePlace) -> Bool { a.parent === b.parent && a.index == b.index }
}

/// The outline of a note (F018): the note is the first row, and its children follow. The
/// commands never move an item out of the note and never add an item next to it, which would
/// make a new note. Each
/// command changes the store first, then the copy, and gives the view what moved.
@MainActor
final class OutlineModel {
    let store: ChaozStore
    /// The note: the first row. Its children are the outline.
    let note: OutlineNode
    /// Holds the note as its only child, for the list of rows; not an item of the store.
    let container = OutlineNode(id: "", text: "")
    private(set) var byId: [String: OutlineNode] = [:]
    /// The note text after its first line, with the line break before it (ADR-023). The outline
    /// shows only the first line, the title; an edit of the title keeps this text after it.
    private(set) var noteRest = ""
    /// The whole text of the note.
    var noteText: String { note.text + noteRest }

    /// Loads the note and all items below it with one call of the core.
    init(store: ChaozStore, note id: String) throws {
        self.store = store
        let item = id == rootId() ? nil : try store.get(id: id)
        let text = item?.text ?? ""
        let nl = (text as NSString).range(of: "\n").location
        let title = nl == NSNotFound ? text : (text as NSString).substring(to: nl)
        noteRest = nl == NSNotFound ? "" : (text as NSString).substring(from: nl)
        note = OutlineNode(id: id, text: title, state: item?.state ?? .none)
        note.parent = container
        container.children = [note]
        byId[id] = note
        for t in try store.subtree(id: id) {
            let n = OutlineNode(id: t.id, text: t.text, state: t.state)
            guard let p = byId[t.parent] else { continue }
            n.parent = p
            p.children.append(n)
            byId[t.id] = n
        }
    }

    // MARK: Structure commands

    /// The item becomes the last child of the sibling above it. Nil if there is no sibling above.
    func indent(_ n: OutlineNode) throws -> (from: OutlinePlace, to: OutlinePlace)? {
        guard n !== note, let p = n.previousSibling, let old = n.parent else { return nil }
        try store.moveItem(id: n.id, position: .lastIn(parent: p.id))
        let from = OutlinePlace(parent: old, index: n.index)
        old.children.remove(at: from.index)
        p.children.append(n)
        n.parent = p
        return (from, OutlinePlace(parent: p, index: p.children.count - 1))
    }

    /// The item moves after its parent. Nil for a top-level item.
    func outdent(_ n: OutlineNode) throws -> (from: OutlinePlace, to: OutlinePlace)? {
        guard let q = n.parent, q !== note, let g = q.parent else { return nil }
        try store.moveItem(id: n.id, position: .after(sibling: q.id))
        let from = OutlinePlace(parent: q, index: n.index)
        q.children.remove(at: from.index)
        let to = OutlinePlace(parent: g, index: q.index + 1)
        g.children.insert(n, at: to.index)
        n.parent = g
        return (from, to)
    }

    /// The item and its branch move one place up or down among the siblings.
    func move(_ n: OutlineNode, down: Bool) throws -> (from: OutlinePlace, to: OutlinePlace)? {
        guard n !== note, let p = n.parent, let other = down ? n.nextSibling : n.previousSibling else { return nil }
        try store.moveItem(id: n.id, position: down ? .after(sibling: other.id) : .before(sibling: other.id))
        let from = OutlinePlace(parent: p, index: n.index)
        p.children.remove(at: from.index)
        let to = OutlinePlace(parent: p, index: from.index + (down ? 1 : -1))
        p.children.insert(n, at: to.index)
        return (from, to)
    }

    enum AddPlace { case below, above, child }

    /// A new empty item below or above the item, or as its first child; with no item, the last
    /// child of the note. Below or above the note is its first child. One create operation.
    func add(_ place: AddPlace, to n: OutlineNode?) throws -> OutlineNode {
        let place = n === note ? .child : place
        let position: Position
        let parent: OutlineNode, index: Int
        switch (place, n) {
        case (_, nil):
            position = .lastIn(parent: note.id); parent = note; index = note.children.count
        case (.below, let n?):
            position = .after(sibling: n.id); parent = n.parent!; index = n.index + 1
        case (.above, let n?):
            position = .before(sibling: n.id); parent = n.parent!; index = n.index
        case (.child, let n?):
            position = .firstIn(parent: n.id); parent = n; index = 0
        }
        let id = try store.create(position: position, text: "")
        let new = OutlineNode(id: id, text: "")
        byId[id] = new
        new.parent = parent
        parent.children.insert(new, at: index)
        return new
    }

    /// One step up or down at the same depth: past the sibling above or below, or at the edge of
    /// the level into the end of the parent above or the start of the parent below. One move
    /// operation. Nil at the top or the end of the outline.
    func step(_ n: OutlineNode, down: Bool) throws -> Bool {
        guard n !== note else { return false }
        if (down ? n.nextSibling : n.previousSibling) != nil { return try move(n, down: down) != nil }
        guard let p = n.parent, p !== note, let target = down ? p.nextSibling : p.previousSibling else { return false }
        try store.moveItem(id: n.id, position: down ? .firstIn(parent: target.id) : .lastIn(parent: target.id))
        p.children.remove(at: n.index)
        if down { target.children.insert(n, at: 0) } else { target.children.append(n) }
        n.parent = target
        return true
    }

    /// To the top or the end of its level. One move operation; false if it is there already.
    func moveToEdge(_ n: OutlineNode, down: Bool) throws -> Bool {
        guard n !== note, let p = n.parent, (down ? n.nextSibling : n.previousSibling) != nil else { return false }
        try store.moveItem(id: n.id, position: down ? .lastIn(parent: p.id) : .firstIn(parent: p.id))
        p.children.remove(at: n.index)
        if down { p.children.append(n) } else { p.children.insert(n, at: 0) }
        return true
    }

    /// Splits the item at `at` (UTF-16). The text after it becomes a new item: the first child if
    /// the item shows children, else the next sibling.
    func split(_ n: OutlineNode, at: Int, intoChildren: Bool) throws -> (node: OutlineNode, place: OutlinePlace) {
        let intoChildren = intoChildren || n === note
        let s = n.text as NSString
        let head = s.substring(to: at), tail = s.substring(from: at)
        if !tail.isEmpty {
            try store.saveText(id: n.id, change: .splice(at: UInt32(at), delete: UInt32(s.length - at), insert: ""))
        }
        let position: Position = intoChildren ? .firstIn(parent: n.id) : .after(sibling: n.id)
        let id = try store.create(position: position, text: tail)
        n.text = head
        let new = OutlineNode(id: id, text: tail)
        byId[id] = new
        let place = intoChildren ? OutlinePlace(parent: n, index: 0) : OutlinePlace(parent: n.parent!, index: n.index + 1)
        new.parent = place.parent
        place.parent.children.insert(new, at: place.index)
        return (new, place)
    }

    /// Merges the item into `target`, the item above it: the text joins the text of the target, and
    /// the children move to the end of the children of the target. The item goes to the trash.
    /// Returns where the item was, and the length of the target text before the merge.
    func merge(_ n: OutlineNode, into target: OutlineNode) throws -> (removed: OutlinePlace, caret: Int) {
        let caret = (target.text as NSString).length
        if !n.text.isEmpty {
            try store.saveText(id: target.id, change: .splice(at: UInt32(caret), delete: 0, insert: n.text))
        }
        for c in n.children {
            try store.moveItem(id: c.id, position: .lastIn(parent: target.id))
        }
        try store.delete(id: n.id)
        target.text += n.text
        let removed = OutlinePlace(parent: n.parent!, index: n.index)
        removed.parent.children.remove(at: removed.index)
        for c in n.children { c.parent = target }
        target.children += n.children
        n.children = []
        byId[n.id] = nil
        return (removed, caret)
    }

    /// Lines to Items: each line of the note text after the first becomes an item, before the
    /// children that are there. The indentation (a tab or two spaces for each level) gives the
    /// hierarchy, and a list marker (-, *, +) goes away. The note keeps its first line. Gives the
    /// new items; none if the note has one line.
    @discardableResult
    func linesToItems() throws -> [OutlineNode] {
        let lines = noteText.components(separatedBy: "\n")
        guard lines.count > 1 else { return [] }
        var made: [OutlineNode] = []
        // The open items of each level, with the width of their indentation.
        var stack: [(width: Int, node: OutlineNode)] = []
        var lastTop: OutlineNode?
        for line in lines.dropFirst() {
            var width = 0
            var rest = Substring(line)
            while let c = rest.first, c == " " || c == "\t" {
                width += c == "\t" ? 2 : 1
                rest = rest.dropFirst()
            }
            for marker in ["- ", "* ", "+ "] where rest.hasPrefix(marker) {
                rest = rest.dropFirst(marker.count)
                break
            }
            let text = String(rest).trimmingCharacters(in: .whitespaces)
            guard !text.isEmpty else { continue }
            while let top = stack.last, top.width >= width { stack.removeLast() }
            let parent = stack.last?.node ?? note
            let position: Position
            let index: Int
            if parent === note {
                position = lastTop.map { .after(sibling: $0.id) } ?? .firstIn(parent: note.id)
                index = lastTop.map { $0.index + 1 } ?? 0
            } else {
                position = .lastIn(parent: parent.id)
                index = parent.children.count
            }
            let id = try store.create(position: position, text: text)
            let n = OutlineNode(id: id, text: text)
            byId[id] = n
            n.parent = parent
            parent.children.insert(n, at: index)
            if parent === note { lastTop = n }
            stack.append((width, n))
            made.append(n)
        }
        let first = lines[0]
        try store.saveText(id: note.id, change: .replace(text: first))
        note.text = first
        noteRest = ""
        return made
    }

    /// Items to Text (ADR-023): the items become Markdown list lines after the note text, and go
    /// to the trash. Gives the new text of the note.
    @discardableResult
    func itemsToText() throws -> String {
        guard !note.children.isEmpty else { return noteText }
        let list = OutlineExport.list(note.children)
        let text = noteText.isEmpty ? list : noteText.trimmingCharacters(in: .newlines) + "\n\n" + list
        try store.saveText(id: note.id, change: .replace(text: text))
        for c in note.children { try store.delete(id: c.id) }
        for c in note.children { forgetTree(c) }
        note.children = []
        note.text = text
        noteRest = ""
        return text
    }

    private func forgetTree(_ x: OutlineNode) { byId[x.id] = nil; x.children.forEach(forgetTree) }

    /// The task state of the item: one operation of the store.
    func setState(_ n: OutlineNode, _ state: TaskState) throws {
        try store.setState(id: n.id, state: state)
        n.state = state
    }

    /// The lines of pasted text as items (F017): the indentation gives the level (a tab counts as
    /// four spaces), list marks go, and [ ] and [x] give open and done tasks. Empty lines go.
    static func hierarchy(_ text: String) -> [(depth: Int, text: String, state: TaskState)] {
        var out: [(depth: Int, text: String, state: TaskState)] = []
        var widths: [Int] = []
        for line in text.components(separatedBy: .newlines) {
            var width = 0
            var rest = Substring(line)
            while let c = rest.first, c == " " || c == "\t" {
                width += c == "\t" ? 4 : 1
                rest = rest.dropFirst()
            }
            var t = rest.trimmingCharacters(in: .whitespaces)
            guard !t.isEmpty else { continue }
            if let r = t.range(of: #"^([-*+]|\d{1,9}[.)])\s+"#, options: .regularExpression) { t.removeSubrange(r) }
            var state = TaskState.none
            if let r = t.range(of: #"^\[([ xX])\]\s*"#, options: .regularExpression) {
                state = t[r].contains(" ]") || t[r].hasPrefix("[ ") ? .open : .done
                t.removeSubrange(r)
            }
            while let w = widths.last, w >= width { widths.removeLast() }
            out.append((widths.count, t, state))
            widths.append(width)
        }
        return out
    }

    /// Paste (F017): the items of the text below the item, at its level, with their hierarchy;
    /// with no item or the note, at the end of the note. Gives the new items.
    func paste(_ text: String, below anchor: OutlineNode?) throws -> [OutlineNode] {
        var last: OutlineNode? = anchor === note ? nil : anchor
        let top = last?.parent ?? note
        var stack: [OutlineNode] = []
        var made: [OutlineNode] = []
        for e in Self.hierarchy(text) {
            let depth = min(e.depth, stack.count)
            stack.removeLast(stack.count - depth)
            let parent = stack.last ?? top
            let position: Position
            let index: Int
            if depth == 0, let l = last {
                position = .after(sibling: l.id); index = l.index + 1
            } else {
                position = .lastIn(parent: parent.id); index = parent.children.count
            }
            let id = try store.create(position: position, text: e.text)
            if e.state != .none { try store.setState(id: id, state: e.state) }
            let n = OutlineNode(id: id, text: e.text, state: e.state)
            byId[id] = n
            n.parent = parent
            parent.children.insert(n, at: index)
            if depth == 0 { last = n }
            stack.append(n)
            made.append(n)
        }
        return made
    }

    /// Duplicate (F015): a copy of each item with its branch, after the item. An item inside
    /// another item of the list goes with that one. Gives the copies.
    func duplicate(_ nodes: [OutlineNode]) throws -> [OutlineNode] {
        let picked = Set(nodes.map(ObjectIdentifier.init))
        func inPicked(_ n: OutlineNode) -> Bool {
            var p = n.parent
            while let q = p { if picked.contains(ObjectIdentifier(q)) { return true }; p = q.parent }
            return false
        }
        var made: [OutlineNode] = []
        for n in nodes where n !== note && n.parent != nil && !inPicked(n) {
            made.append(try copy(n, to: .after(sibling: n.id), parent: n.parent!, index: n.index + 1))
        }
        return made
    }

    private func copy(_ n: OutlineNode, to position: Position, parent: OutlineNode, index: Int) throws -> OutlineNode {
        let id = try store.create(position: position, text: n.text)
        if n.state != .none { try store.setState(id: id, state: n.state) }
        let c = OutlineNode(id: id, text: n.text, state: n.state)
        c.expanded = n.expanded
        byId[id] = c
        c.parent = parent
        parent.children.insert(c, at: index)
        for (i, k) in n.children.enumerated() {
            _ = try copy(k, to: .lastIn(parent: id), parent: c, index: i)
        }
        return c
    }

    /// The item and its branch go to the trash. Never the note.
    func remove(_ n: OutlineNode) throws {
        guard n !== note, let p = n.parent else { return }
        try store.delete(id: n.id)
        p.children.remove(at: n.index)
        forgetTree(n)
    }

    /// The text of the item changed in the editor.
    func save(_ n: OutlineNode, _ changes: [TextSplice], text: String) throws {
        for c in changes {
            try store.saveText(id: n.id, change: .splice(at: UInt32(c.at), delete: UInt32(c.delete), insert: c.insert))
        }
        n.text = text
    }

    /// Markdown with two spaces of indentation for each level, for the copy of a selection of items.
    static func markdown(_ nodes: [OutlineNode]) -> String {
        let top = nodes.map(\.depth).min() ?? 0
        return nodes.map { String(repeating: "  ", count: $0.depth - top) + "- " + $0.text }.joined(separator: "\n")
    }

    // MARK: Test outline

    /// A note with 100 items, each with 9 children with 10 children each: 10,000 items below the
    /// note. About one item in 20 is long enough to wrap. Gives the id of the note.
    @discardableResult
    static func generate(in store: ChaozStore, topics: Int = 100, seed: UInt64 = 7) throws -> String {
        var rng = seed
        func next() -> UInt64 {
            rng = rng &* 6_364_136_223_846_793_005 &+ 1_442_695_040_888_963_407
            return rng >> 33
        }
        let words = ["order", "chaos", "note", "draft", "idea", "plan", "ticket", "graz", "milk", "review",
                     "outline", "thought", "fragment", "clarity", "noir", "city", "rain", "light", "item", "list"]
        func text() -> String {
            let n = next() % 20 == 0 ? 40 : 2 + Int(next() % 6)
            return (0..<n).map { _ in words[Int(next() % UInt64(words.count))] }.joined(separator: " ")
        }
        let note = try store.create(position: .lastIn(parent: rootId()), text: "Outline of \(topics * 100) items")
        for t in 0..<topics {
            let top = try store.create(position: .lastIn(parent: note), text: "Topic \(t + 1): " + text())
            for _ in 0..<9 {
                let mid = try store.create(position: .lastIn(parent: top), text: text())
                for _ in 0..<10 { _ = try store.create(position: .lastIn(parent: mid), text: text()) }
            }
        }
        return note
    }
}

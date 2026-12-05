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

    init(id: String, text: String) {
        self.id = id
        self.text = text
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

/// The outline of the items under the root, and its structure commands on the store. Each
/// command changes the store first, then the copy, and gives the view what moved.
@MainActor
final class OutlineModel {
    let store: ChaozStore
    let root: OutlineNode
    private(set) var byId: [String: OutlineNode] = [:]

    init(store: ChaozStore) throws {
        self.store = store
        root = OutlineNode(id: rootId(), text: "")
        try load(root)
    }

    private func load(_ node: OutlineNode) throws {
        byId[node.id] = node
        for id in try store.children(parent: node.id) {
            let child = OutlineNode(id: id, text: try store.get(id: id).text)
            child.parent = node
            node.children.append(child)
            try load(child)
        }
    }

    // MARK: Structure commands

    /// The item becomes the last child of the sibling above it. Nil if there is no sibling above.
    func indent(_ n: OutlineNode) throws -> (from: OutlinePlace, to: OutlinePlace)? {
        guard let p = n.previousSibling, let old = n.parent else { return nil }
        try store.moveItem(id: n.id, position: .lastIn(parent: p.id))
        let from = OutlinePlace(parent: old, index: n.index)
        old.children.remove(at: from.index)
        p.children.append(n)
        n.parent = p
        return (from, OutlinePlace(parent: p, index: p.children.count - 1))
    }

    /// The item moves after its parent. Nil for a top-level item.
    func outdent(_ n: OutlineNode) throws -> (from: OutlinePlace, to: OutlinePlace)? {
        guard let q = n.parent, let g = q.parent else { return nil }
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
        guard let p = n.parent, let other = down ? n.nextSibling : n.previousSibling else { return nil }
        try store.moveItem(id: n.id, position: down ? .after(sibling: other.id) : .before(sibling: other.id))
        let from = OutlinePlace(parent: p, index: n.index)
        p.children.remove(at: from.index)
        let to = OutlinePlace(parent: p, index: from.index + (down ? 1 : -1))
        p.children.insert(n, at: to.index)
        return (from, to)
    }

    /// Splits the item at `at` (UTF-16). The text after it becomes a new item: the first child if
    /// the item shows children, else the next sibling.
    func split(_ n: OutlineNode, at: Int, intoChildren: Bool) throws -> (node: OutlineNode, place: OutlinePlace) {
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

    /// 100 top-level items, each with 9 children with 10 children each: 10,000 items. About one
    /// item in 20 is long enough to wrap.
    static func generate(in store: ChaozStore, seed: UInt64 = 7) throws {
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
        for t in 0..<100 {
            let top = try store.create(position: .lastIn(parent: rootId()), text: "Topic \(t + 1): " + text())
            for _ in 0..<9 {
                let mid = try store.create(position: .lastIn(parent: top), text: text())
                for _ in 0..<10 { _ = try store.create(position: .lastIn(parent: mid), text: text()) }
            }
        }
    }
}

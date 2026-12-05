import AppKit
import ChaozCore
import ChaozEditor
import Foundation
import Testing
@testable import ChaozApp

/// F011: the structure commands of the outliner spike on 10,000 items, each inside 16 ms with the
/// layout and the display (ADR-008). CHAOZ_BENCH_SCALE multiplies the budget.
@MainActor
@Suite(.serialized) struct OutlinerSpikeTests {
    static let budget = 16.0 * (Double(ProcessInfo.processInfo.environment["CHAOZ_BENCH_SCALE"] ?? "") ?? 1)

    @Test func structureCommandsOnTenThousandItems() throws {
        _ = NSApplication.shared
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let store = try ChaozStore.open(path: dir.appendingPathComponent("o.db").path)
        try OutlineModel.generate(in: store)
        let model = try OutlineModel(store: store)
        #expect(model.byId.count == 10_001, "10,000 items and the root")
        let c = OutlineController(model: model, settings: AppSettings())
        c.window.setFrame(NSRect(x: 0, y: 0, width: 900, height: 700), display: false)
        c.window.orderFront(nil)
        defer { c.window.close() }

        var times: [String: Double] = [:]
        func run(_ name: String, _ f: () -> Void) {
            c.timed(name, f)
            times[name] = c.timings[name]
        }

        run("expand all") { c.expandAll() }
        #expect(c.list.count == 10_000)
        run("collapse to depth 1") { c.collapse(toDepth: 1) }
        #expect(c.list.count == 100)
        run("collapse to depth 2") { c.collapse(toDepth: 2) }
        #expect(c.list.count == 1_000)
        run("expand all again") { c.expandAll() }

        // Typing mode in a child of the second topic.
        let topic = model.root.children[1]
        let a = topic.children[2], b = topic.children[3]
        c.edit(b, at: 0)
        run("indent") { c.indent([b], caret: 0) }
        #expect(b.parent === a)
        #expect(try store.get(id: b.id).parent == a.id)
        run("outdent") { c.outdent([b], caret: 0) }
        #expect(b.parent === topic)

        let text = b.text
        run("split") { c.split(b, at: 3) }
        let tail = try #require(b.nextSibling?.children.isEmpty == false ? b.children.first : b.nextSibling)
        #expect(b.text + tail.text == text)
        #expect(try store.get(id: tail.id).text == tail.text)
        let row = try #require(c.list.row(of: tail))
        let above = try #require(c.list.node(at: row - 1))
        run("merge") { c.merge(tail, into: above) }
        #expect(above.text.hasSuffix(tail.text))
        #expect(try store.inTrash(id: tail.id))

        // A branch of 100 items, open, one place down and back.
        let big = model.root.children[0]
        #expect(big.count == 100)
        run("move a branch of 100 items down") { c.move(big, down: true, caret: nil) }
        #expect(model.root.children[1] === big)
        run("move a branch of 100 items up") { c.move(big, down: false, caret: nil) }
        #expect(model.root.children[0] === big)

        // Arrow from the last line of one row to the next row.
        c.edit(a, at: 0)
        let row0 = try #require(c.list.row(of: a))
        let editor = try #require(c.list.cell(at: row0)).editor
        run("arrow to the next item") { _ = c.editor(editor, leaveAt: .bottom, x: 10) }
        #expect(c.currentNode === c.list.node(at: row0 + 1))

        // A long item has a row of more than one line.
        let long = try #require(model.byId.values.first { $0.text.count > 200 })
        c.edit(long, at: 0)
        let h = try #require(c.list.cell(of: long)).frame.height
        #expect(h >= c.list.lineHeight + c.list.lineStep - 1, "a row of more than one line: \(h)")

        // Escape starts the navigation mode with the item selected; Return types again.
        _ = c.editor(try #require(c.list.cell(of: long)).editor, didPress: .escape)
        #expect(c.window.firstResponder === c.list)
        #expect(c.list.selectedNodes.first === long)
        let enter = try #require(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: [], timestamp: 0,
                                                  windowNumber: c.window.windowNumber, context: nil, characters: "\r",
                                                  charactersIgnoringModifiers: "\r", isARepeat: false, keyCode: 36))
        c.list.keyDown(with: enter)
        #expect(c.currentNode === long)
        #expect(c.window.firstResponder is NSTextView)

        for (name, ms) in times.sorted(by: { $0.key < $1.key }) {
            print(String(format: "outliner %-34@ %6.2f ms", name as NSString, ms))
            #expect(ms < Self.budget, "\(name): \(ms) ms")
        }
    }

    @Test func copyGivesMarkdownWithIndentation() throws {
        let a = OutlineNode(id: "a", text: "one"), b = OutlineNode(id: "b", text: "two")
        let root = OutlineNode(id: "r", text: "")
        let top = OutlineNode(id: "t", text: "top")
        top.parent = root; a.parent = top; b.parent = a
        #expect(OutlineModel.markdown([top, a, b]) == "- top\n  - one\n    - two")
    }
}

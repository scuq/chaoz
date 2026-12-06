import AppKit
import Testing
@testable import ChaozEditor

/// F032: a paste or a drop of an image or a file, and the image of an attachment under its line.
@MainActor
@Suite struct AttachmentTests {
    private func pasteboard() -> NSPasteboard {
        let pb = NSPasteboard(name: .init("chaoz.test.\(UUID().uuidString)"))
        pb.clearContents()
        return pb
    }

    @Test func aPasteboardWithAnImageGivesAFileAndTextGivesNone() {
        let png = pasteboard()
        png.setData(Data([0x89, 0x50, 0x4e, 0x47]), forType: .png)
        #expect(FileTextView.files(png)?.first?.1 == "image.png")
        let text = pasteboard()
        text.setString("plain", forType: .string)
        #expect(FileTextView.files(text) == nil, "text pastes as text")
        png.releaseGlobally()
        text.releaseGlobally()
    }

    @Test func anImageLineGetsTheSpaceOfTheImage() {
        let editor = TextKit2Editor()
        let host = Host(editor)
        let hash = String(repeating: "ab", count: 32)
        let image = NSImage(size: NSSize(width: 200, height: 100), flipped: false) { r in NSColor.red.setFill(); r.fill(); return true }
        let text = "Shot\n![shot.png](att:\(hash))\nafter"
        editor.open(text, at: 0)
        editor.flush()
        let last = (text as NSString).length - 2
        let before = editor.characterFrame(at: last)?.minY ?? 0
        editor.imageProvider = { $0 == hash ? image : nil }
        editor.flush()
        let after = editor.characterFrame(at: last)?.minY ?? 0
        host.close()
        #expect(after - before >= 100, "the text after the image moves down by its height: \(before) -> \(after)")
    }
}

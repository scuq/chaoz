#if os(macOS)
import AppKit
#else
import UIKit
#endif
import ChaozEditor

/// The editor under test: the WebEditor (ADR-041).
@MainActor
func makeEditor() -> any NoteEditor { WebEditor() }

/// Runs `body` from a block of the main run loop, not from the main queue, where Swift Testing
/// runs a test on the main actor. WKWebView answers on the main queue, so the WebEditor can wait
/// for it only from the run loop. Run the tests with --no-parallel: a test in a block can start
/// inside the run loop of a different test.
@MainActor
func onRunLoop(_ body: @escaping @MainActor () -> Void) async {
    await withCheckedContinuation { (done: CheckedContinuation<Void, Never>) in
        CFRunLoopPerformBlock(CFRunLoopGetMain(), CFRunLoopMode.commonModes.rawValue) {
            MainActor.assumeIsolated { body() }
            done.resume()
        }
        CFRunLoopWakeUp(CFRunLoopGetMain())
    }
}

/// Ends the current event, as the app does between two key presses. Undo groups end with it.
@MainActor
func nextEvent() {
    RunLoop.current.run(mode: .default, before: Date())
}

#if os(macOS)
/// A window with one editor in it.
@MainActor
final class Host {
    let window: NSWindow
    let editor: any NoteEditor

    init(_ editor: (any NoteEditor)? = nil, size: NSSize = NSSize(width: 800, height: 600)) {
        _ = NSApplication.shared
        // A test runner may show no windows; WKWebView draws no frames in a window that does
        // not show (F065).
        if NSApp.activationPolicy() == .prohibited { NSApp.setActivationPolicy(.accessory) }
        let editor = editor ?? makeEditor()
        window = NSWindow(contentRect: NSRect(origin: NSPoint(x: 80, y: 80), size: size),
                          styleMask: [.titled, .resizable], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        // Over the other windows: WKWebView draws no frames in a window that does not show.
        window.level = .floating
        editor.view.frame = window.contentView!.bounds
        editor.view.autoresizingMask = [.width, .height]
        window.contentView!.addSubview(editor.view)
        window.orderFront(nil)
        self.editor = editor
        editor.flush()
    }

    func close() { window.orderOut(nil) }
}
#else
/// A window with one editor in it.
@MainActor
final class Host {
    let window: UIWindow
    let editor: any NoteEditor

    init(_ editor: (any NoteEditor)? = nil, size: CGSize = CGSize(width: 800, height: 600)) {
        let editor = editor ?? makeEditor()
        let root = UIViewController()
        // In the host app on a device (DeviceTests/), the window joins the scene of the app. The
        // test tool of the Simulator has no application and no scene.
        if let scene = Self.application?.connectedScenes.first as? UIWindowScene {
            window = UIWindow(windowScene: scene)
            window.frame = CGRect(origin: .zero, size: size)
        } else {
            window = UIWindow(frame: CGRect(origin: .zero, size: size))
        }
        window.rootViewController = root
        editor.view.frame = root.view.bounds
        editor.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        root.view.addSubview(editor.view)
        window.makeKeyAndVisible()
        self.editor = editor
        editor.flush()
    }

    func close() { window.isHidden = true }

    /// The application, if the tests run in one.
    static var application: UIApplication? {
        UIApplication.perform(NSSelectorFromString("sharedApplication"))?.takeUnretainedValue() as? UIApplication
    }
}
#endif

/// Records what the editor tells its owner, and takes the keys in `take`.
@MainActor
final class Owner: NoteEditorDelegate {
    var keys: [EditorKey] = []
    var edges: [(EditorEdge, Double)] = []
    var changed = 0
    var take: Set<EditorKey> = []

    func editorTextDidChange(_ editor: any NoteEditor) { changed += 1 }

    func editor(_ editor: any NoteEditor, leaveAt edge: EditorEdge, x: Double) -> Bool {
        edges.append((edge, x))
        return true
    }

    func editor(_ editor: any NoteEditor, didPress key: EditorKey) -> Bool {
        keys.append(key)
        return take.contains(key)
    }
}

/// The text after the splices, as the core applies them.
func apply(_ splices: [TextSplice], to text: String) -> String {
    var u = Array(text.utf16)
    for s in splices {
        u.replaceSubrange(s.at..<(s.at + s.delete), with: Array(s.insert.utf16))
    }
    return String(utf16CodeUnits: u, count: u.count)
}

/// The same test note as the editor spike of ADR-005: about `words` words of Markdown with
/// headings, lists, tasks, code blocks, quotes, and one long paragraph in the middle.
/// Returns the text and the start of the long paragraph.
func testNote(words target: Int, longParagraphWords: Int) -> (String, Int) {
    var r = Rng(seed: 42)
    let vocab: [String] = (0..<5000).map { _ in
        String((0..<(2 + r.int(8))).map { _ in Character(UnicodeScalar(97 + r.int(26))!) })
    }
    func word() -> String { vocab[min(r.int(5000), r.int(5000))] }
    func prose(_ n: Int) -> String {
        var out: [String] = []
        var i = 0
        while i < n {
            switch r.int(100) {
            case 0..<3: out.append("**\(word()) \(word())**"); i += 2
            case 3..<6: out.append("*\(word())*"); i += 1
            case 6..<8: out.append("`\(word())()`"); i += 1
            case 8..<9: out.append("[\(word()) \(word())](https://example.com/\(word()))"); i += 2
            case 9..<10: out.append("#\(word())"); i += 1
            default: out.append(word()); i += 1
            }
        }
        return out.joined(separator: " ")
    }
    var lines: [String] = []
    var count = 0
    var longAt = -1
    while count < target {
        if longAt < 0 && count > target / 2 {
            longAt = (lines.joined(separator: "\n") as NSString).length + 1
            lines.append(prose(longParagraphWords))
            lines.append("")
            count += longParagraphWords
            continue
        }
        switch r.int(100) {
        case 0..<5:
            lines.append(String(repeating: "#", count: 1 + r.int(3)) + " " + prose(3 + r.int(5)))
            lines.append("")
            count += 5
        case 5..<20:
            // The first item has no indentation: four spaces would start a code block.
            for k in 0..<(2 + r.int(6)) {
                lines.append(String(repeating: "  ", count: k == 0 ? 0 : r.int(3)) + "- " + prose(4 + r.int(12)))
                count += 10
            }
            lines.append("")
        case 20..<25:
            for _ in 0..<(2 + r.int(5)) {
                lines.append("- [\(r.int(10) < 4 ? "x" : " ")] " + prose(3 + r.int(8)))
                count += 7
            }
            lines.append("")
        case 25..<28:
            lines.append("```swift")
            for _ in 0..<(3 + r.int(10)) {
                lines.append("let \(word()) = \(word())(\(word()), \(r.int(100)))")
                count += 4
            }
            lines.append("```")
            lines.append("")
        case 28..<30:
            lines.append("> " + prose(10 + r.int(20)))
            lines.append("")
            count += 20
        default:
            let n = 30 + r.int(90)
            lines.append(prose(n))
            lines.append("")
            count += n
        }
    }
    return (lines.joined(separator: "\n"), longAt)
}

struct Rng {
    var s: UInt64
    init(seed: UInt64) { s = seed }
    mutating func next() -> UInt64 {
        s &+= 0x9E37_79B9_7F4A_7C15
        var z = s
        z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
        z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
        return z ^ (z >> 31)
    }
    mutating func int(_ n: Int) -> Int { Int(next() % UInt64(n)) }
}

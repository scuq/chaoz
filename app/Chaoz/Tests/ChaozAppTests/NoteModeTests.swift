import AppKit
import ChaozCore
import ChaozEditor
import Foundation
import Testing
@testable import ChaozApp

/// F027: a note is a text note or an outline, set by its items (ADR-023). The convert in both
/// directions is in WebOutlineTests of ChaozEditor and in the tests of the web client.
@MainActor
@Suite(.serialized) struct NoteModeTests {
    @Test func oldMarkerLinesGo() {
        let m = "<!-- outline:01a2-b_c -->"
        #expect(NoteParts.strip("one\n\(m)\ntwo") == "one\ntwo")
        #expect(NoteParts.strip("plain") == "plain")
        #expect(NoteParts.id(inLine: "<!-- outline:x y -->") == nil, "an id has no space")
        #expect(NotePreview.preview("Title\n\(m)\nmore") == "more")
    }
}

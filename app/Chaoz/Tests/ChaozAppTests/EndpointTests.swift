import ChaozCore
import Foundation
import Testing
@testable import ChaozApp

/// F035: the texts and the checks of Settings › AI Endpoints.
@MainActor
@Suite struct EndpointTests {
    @Test func theFormChecksTheScope() throws {
        let noName = EndpointText.spec(name: " ", scopeIndex: 0, tag: "", openNote: nil, shared: false, write: false, create: false, ends: nil)
        #expect(noName == .failure(EndpointFormError(text: "Type a name for the endpoint.")))
        let noTag = EndpointText.spec(name: "Claude", scopeIndex: 1, tag: "#", openNote: nil, shared: false, write: false, create: false, ends: nil)
        #expect(noTag == .failure(EndpointFormError(text: "Type the tag of the notes.")))
        let tag = try EndpointText.spec(name: "Claude", scopeIndex: 1, tag: "#work", openNote: nil, shared: true, write: true, create: false, ends: nil).get()
        #expect(tag.scope == "tag" && tag.tag == "work" && tag.endsMs == 0)
        #expect(EndpointText.scope(tag) == "#work + shared")
        #expect(EndpointText.rights(tag) == "read, write")
        let one = try EndpointText.spec(name: "GPT", scopeIndex: 2, tag: "", openNote: "abc", shared: false, write: false, create: false,
                                        ends: Date(timeIntervalSince1970: 2_000_000_000)).get()
        #expect(one.notes == ["abc"] && one.endsMs == 2_000_000_000_000)
        #expect(EndpointText.scope(one) == "1 note")
        #expect(EndpointText.rights(one) == "read")
    }

    /// F083: the form of an endpoint that the user changes, with the mark tag.
    @Test func theFormChangesAnEndpointAndItsMarkTag() throws {
        let marked = try EndpointText.spec(name: "Claude", scopeIndex: 1, tag: "ai", openNote: nil, shared: false, write: true, create: true,
                                           ends: nil, mark: " #ai-assisted ").get()
        #expect(marked.mark == "ai-assisted")
        #expect(EndpointText.rights(marked) == "read, write, create, marks #ai-assisted")
        #expect(EndpointText.scopeIndex(marked) == 1)
        let spaced = EndpointText.spec(name: "Claude", scopeIndex: 0, tag: "", openNote: nil, shared: false, write: false, create: false, ends: nil, mark: "ai assisted")
        #expect(spaced == .failure(EndpointFormError(text: "The mark tag is one word with no space.")))
        // An endpoint with selected notes keeps them with the fourth item of the scope menu.
        let kept = try EndpointText.spec(name: "GPT", scopeIndex: 3, tag: "", openNote: "other", keptNotes: ["a", "b"], shared: false, write: false, create: false, ends: nil).get()
        #expect(kept.scope == "notes" && kept.notes == ["a", "b"] && kept.mark.isEmpty)
        #expect(EndpointText.scopeIndex(kept) == 3)
        #expect(EndpointText.scopeItems(keeping: ["a", "b"]).last == "Its 2 notes")
        #expect(EndpointText.scopeItems(keeping: []) == EndpointText.scopes)
    }

    /// F083: selecting an endpoint fills the form, and New empties it.
    @Test func theWindowFillsTheFormWithTheSelectedEndpoint() {
        let w = EndpointsWindow()
        let spec = EndpointSpec(name: "claude-code-macosx", scope: "tag", tag: "ai", notes: [], shared: false, write: true, create: true, endsMs: 0, mark: "ai-assisted")
        let e = EndpointInfo(id: "e1", url: "https://example.test/mcp/e1", spec: spec, enabled: true, hasToken: false)
        w.show([e])
        w.fill(e)
        #expect(w.editing?.id == "e1")
        w.startNew()
        #expect(w.editing == nil)
    }
}

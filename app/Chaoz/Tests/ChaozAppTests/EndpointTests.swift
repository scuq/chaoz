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
}

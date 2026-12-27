import ChaozCore
import Testing
@testable import ChaozApp

/// The window of Settings › AI Endpoints (F083). The texts and checks are in EndpointTests of
/// ChaozShared.
@MainActor
@Suite struct EndpointWindowTests {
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

// swift-tools-version:6.0
// The editor of chaoz: one protocol, the Markdown styler, and the TextKit 2 adapter (ADR-006).
// The tests compare the styler with the parser of the core, so run scripts/build-swift-core.sh first.
// Run the tests in release: they include the editor benchmarks of principle 1.
//     swift test -c release --package-path app/ChaozEditor
import PackageDescription

let package = Package(
    name: "ChaozEditor",
    platforms: [.macOS("27.0"), .iOS("27.0")],
    products: [.library(name: "ChaozEditor", targets: ["ChaozEditor"])],
    dependencies: [.package(path: "../ChaozCore")],
    targets: [
        // WebEditor/ holds the page of the engine WebEditor (F065): web/app/scripts/build-mac-editor.mjs.
        .target(name: "ChaozEditor", resources: [.copy("WebEditor")], swiftSettings: [.swiftLanguageMode(.v5)]),
        .testTarget(
            name: "ChaozEditorTests",
            dependencies: ["ChaozEditor", .product(name: "ChaozCore", package: "ChaozCore")],
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
    ]
)

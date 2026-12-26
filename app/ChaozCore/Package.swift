// swift-tools-version:6.0
// The core of chaoz for the Swift apps: the Rust library and the code that UniFFI generates.
// Run scripts/build-swift-core.sh before you build this package.
import PackageDescription

let package = Package(
    name: "ChaozCore",
    platforms: [.macOS("27.0"), .iOS("27.0")],
    products: [.library(name: "ChaozCore", targets: ["ChaozCore"])],
    targets: [
        .binaryTarget(name: "chaoz_ffiFFI", path: "ChaozFFI.xcframework"),
        .target(
            name: "ChaozCore",
            dependencies: ["chaoz_ffiFFI"],
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
        .testTarget(name: "ChaozCoreTests", dependencies: ["ChaozCore"]),
    ]
)

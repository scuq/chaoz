// swift-tools-version:6.0
// The logic that the Mac app and the iOS app share, with no AppKit or UIKit (ADR-048, F111):
// the sync controller, the palette model, the sidebar entries, the reminder plan, and the texts
// of the windows. Run scripts/build-swift-core.sh before you build this package.
//     swift test --package-path app/ChaozShared
//     scripts/test-ios.sh app/ChaozShared ChaozShared
import PackageDescription

let package = Package(
    name: "ChaozShared",
    platforms: [.macOS("27.0"), .iOS("27.0")],
    products: [.library(name: "ChaozShared", targets: ["ChaozShared"])],
    dependencies: [.package(path: "../ChaozCore")],
    targets: [
        .target(
            name: "ChaozShared",
            dependencies: [.product(name: "ChaozCore", package: "ChaozCore")],
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
        .testTarget(
            name: "ChaozSharedTests",
            dependencies: ["ChaozShared", .product(name: "ChaozCore", package: "ChaozCore")],
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
    ]
)

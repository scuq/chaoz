// swift-tools-version:6.0
// The macOS app of chaoz (F009). This first build runs from the package, with no bundle,
// signature, or sandbox:
//     scripts/build-swift-core.sh && swift run -c release --package-path app/Chaoz
// The app code is the library ChaozApp, so that the tests can use it.
import PackageDescription

let core: [Target.Dependency] = [
    .product(name: "ChaozCore", package: "ChaozCore"),
    .product(name: "ChaozEditor", package: "ChaozEditor"),
    .product(name: "ChaozShared", package: "ChaozShared"),
]

let package = Package(
    name: "Chaoz",
    platforms: [.macOS("27.0")],
    dependencies: [.package(path: "../ChaozCore"), .package(path: "../ChaozEditor"), .package(path: "../ChaozShared")],
    targets: [
        .target(name: "ChaozApp", dependencies: core, swiftSettings: [.swiftLanguageMode(.v5)]),
        .executableTarget(name: "Chaoz", dependencies: ["ChaozApp"], swiftSettings: [.swiftLanguageMode(.v5)]),
        .testTarget(name: "ChaozAppTests", dependencies: ["ChaozApp"] + core, swiftSettings: [.swiftLanguageMode(.v5)]),
    ]
)

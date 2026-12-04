// swift-tools-version:6.0
// The macOS app of chaoz (F009). This first build runs from the package, with no bundle,
// signature, or sandbox:
//     scripts/build-swift-core.sh && swift run -c release --package-path app/Chaoz
import PackageDescription

let package = Package(
    name: "Chaoz",
    platforms: [.macOS("27.0")],
    dependencies: [.package(path: "../ChaozCore"), .package(path: "../ChaozEditor")],
    targets: [
        .executableTarget(
            name: "Chaoz",
            dependencies: [
                .product(name: "ChaozCore", package: "ChaozCore"),
                .product(name: "ChaozEditor", package: "ChaozEditor"),
            ],
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
    ]
)

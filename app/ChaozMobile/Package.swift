// swift-tools-version:6.0
// The iOS app of chaoz for iPhone and iPad (F112, ADR-048): the model and the views. The app
// target in ChaozMobile.xcodeproj only starts them (App/ChaozApp.swift).
// Run scripts/build-swift-core.sh and node web/app/scripts/build-mac-editor.mjs first.
//     scripts/test-ios.sh app/ChaozMobile ChaozMobile-Package -parallel-testing-enabled NO
import PackageDescription

let package = Package(
    name: "ChaozMobile",
    platforms: [.iOS("27.0")],
    products: [
        .library(name: "ChaozMobileUI", targets: ["ChaozMobileUI"]),
        // The share extension and the widget extension link only this: no WebKit (F114).
        .library(name: "ChaozCapture", targets: ["ChaozCapture"]),
    ],
    dependencies: [.package(path: "../ChaozCore"), .package(path: "../ChaozEditor"), .package(path: "../ChaozShared")],
    targets: [
        .target(
            name: "ChaozCapture",
            dependencies: [
                .product(name: "ChaozCore", package: "ChaozCore"),
                .product(name: "ChaozShared", package: "ChaozShared"),
            ],
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
        .target(
            name: "ChaozMobileUI",
            dependencies: [
                "ChaozCapture",
                .product(name: "ChaozCore", package: "ChaozCore"),
                .product(name: "ChaozEditor", package: "ChaozEditor"),
                .product(name: "ChaozShared", package: "ChaozShared"),
            ],
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
        .testTarget(
            name: "ChaozMobileUITests",
            dependencies: ["ChaozMobileUI", "ChaozCapture", .product(name: "ChaozCore", package: "ChaozCore"),
                           .product(name: "ChaozEditor", package: "ChaozEditor"), .product(name: "ChaozShared", package: "ChaozShared")],
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
    ]
)

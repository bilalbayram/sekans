// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "SekansKit",
    platforms: [
        .iOS(.v16),
        .macOS(.v13),
    ],
    products: [
        .library(
            name: "SekansKit",
            targets: ["SekansKit"]
        ),
    ],
    targets: [
        .target(
            name: "SekansKit",
            path: "packages/SekansKit/Sources/SekansKit",
            swiftSettings: [
                .swiftLanguageMode(.v6),
            ]
        ),
        .testTarget(
            name: "SekansKitTests",
            dependencies: ["SekansKit"],
            path: "packages/SekansKit/Tests/SekansKitTests",
            swiftSettings: [
                .swiftLanguageMode(.v6),
            ]
        ),
    ]
)

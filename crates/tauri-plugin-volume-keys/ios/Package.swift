// swift-tools-version:5.7
import PackageDescription

let package = Package(
    name: "tauri-plugin-volume-keys",
    platforms: [.iOS(.v14)],
    products: [
        .library(
            name: "tauri-plugin-volume-keys",
            type: .static,
            targets: ["tauri-plugin-volume-keys"]
        )
    ],
    dependencies: [
        .package(name: "Tauri", path: "../.tauri/tauri-api")
    ],
    targets: [
        .target(
            name: "tauri-plugin-volume-keys",
            dependencies: [
                .product(name: "Tauri", package: "Tauri")
            ],
            path: "Sources"
        )
    ]
)

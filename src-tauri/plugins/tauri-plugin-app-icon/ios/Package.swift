// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "tauri-plugin-app-icon",
    platforms: [
        .macOS(.v10_15),
        .iOS(.v17),
    ],
    products: [
        .library(
            name: "tauri-plugin-app-icon",
            type: .static,
            targets: ["tauri-plugin-app-icon"]),
    ],
    dependencies: [
        .package(name: "Tauri", path: "../.tauri/tauri-api"),
    ],
    targets: [
        .target(
            name: "tauri-plugin-app-icon",
            dependencies: [
                .byName(name: "Tauri"),
            ],
            path: "Sources")
    ]
)

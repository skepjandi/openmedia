// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "OpenMediaWidgetCore",
    platforms: [.macOS(.v13), .iOS(.v17)],
    products: [.library(name: "OpenMediaWidgetCore", targets: ["OpenMediaWidgetCore"])],
    targets: [
        .target(name: "OpenMediaWidgetCore"),
        .testTarget(name: "OpenMediaWidgetCoreTests", dependencies: ["OpenMediaWidgetCore"]),
    ]
)

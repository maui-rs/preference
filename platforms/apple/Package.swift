// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Mauipreference",
    platforms: [.iOS(.v15), .macOS(.v12), .tvOS(.v15), .watchOS("26.0")],
    products: [.library(name: "Mauipreference", type: .static, targets: ["Mauipreference"])],
    targets: [.target(name: "Mauipreference", path: "Sources")]
)

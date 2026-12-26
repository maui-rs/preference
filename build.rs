fn main() {
    maui_plugin::swiftpm::build(
        "Mauipreference",
        &[
            ("macos", "platforms/apple"),
            ("ios", "platforms/apple"),
            ("tvos", "platforms/apple"),
            ("watchos", "platforms/apple"),
        ],
    );
}

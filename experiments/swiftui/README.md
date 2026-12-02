# SwiftUI experiment promoted

The frontend now lives in [src/macos/swiftui](../../src/macos/swiftui/README.md)
and remains available as a native alternative to the default WebKit frontend.
The fixture harness moved to
[tests/swiftui_frontend.rs](../../tests/swiftui_frontend.rs).

Run `scripts/run-swiftui-fixtures.sh` for the isolated interactive harness, or
`cargo test --test swiftui_frontend` for hidden verification. No experimental
Cargo feature is needed.

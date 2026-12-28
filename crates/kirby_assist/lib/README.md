# imgui-smash client library

`libimgui_smash.a` is the existing static client library copied, without
modification or compilation, from your local
`smashUltimateCustomDelayMod/ssbu-online-deluxe/lib/` checkout.

SHA-256:
`0042ff0592313228b0746ee9214091249f7c70a1797e1826d990c27ca2fe0e45`

This project's `Cargo.toml` pins imgui-api 0.2.0 to
`f0692019d0affdca9521c0eca586486a59432481`, matching Online Deluxe's lockfile.
The static archive is byte-identical to Online Deluxe's current `lib/libimgui_smash.a`.
The Rust API provides declarations, the archive supplies linked client code,
and the separate `libimgui_smash.nro` provides the shared runtime host. They
are complementary dependencies, not separate GUI implementations.

`build.rs` supplies the library search path and `src/lib.rs` declares the static
link, following the upstream integration pattern. Context setup continues to use
the host callback. Matching dependencies does not establish hardware compatibility
or crash freedom.

Upstream library: https://github.com/Coolsonickirby/imgui-smash
Upstream API: https://github.com/Coolsonickirby/imgui-api
Reference integration: https://github.com/saad-script/ssbu-online-deluxe

The matching external `libimgui_smash.nro` host must already be installed on the
Switch. Reuse one matching host for all clients; do not install another renamed
copy alongside Online Deluxe's host. Nothing in this change installs a runtime
plugin or imports Deluxe's networking/performance code.

The Standard plugin includes the menu and links this archive directly from `lib/`;
there is no alternate library-directory override or headless feature variant.
See [build instructions](../docs/BUILD.md).

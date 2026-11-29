# Native renderer prerequisites and provenance

`libimgui_smash.a` is copied unchanged from the existing Kirby Assist project's `lib/` directory, with SHA-256:

```text
0042ff0592313228b0746ee9214091249f7c70a1797e1826d990c27ca2fe0e45
```

This is a **static client shim**, not the Switch renderer plugin. The upstream libraries are [imgui-smash](https://github.com/Coolsonickirby/imgui-smash) and [imgui-api](https://github.com/Coolsonickirby/imgui-api). The starter pins the same API revision as Kirby Assist: `9259902433138ec9c9ef9e4b152de01403f9456f`. Setup-callback context caching avoids importing an optional context getter missing from older hosts. The archive's original project provenance identifies ImGui **1.92.7 WIP**; pinning/copying alone is not proof of binary or console compatibility.

A matching external **libimgui_smash.nro** must already be installed once on the Switch. Do not install multiple renamed copies of the renderer. The starter uploader does not install or replace that host. `IMGUI_SMASH_LIB_DIR` can select another matching shim when building. A `--no-default-features` build removes the overlay dependency while leaving UDP enabled.

`imgui-smash-buffer-release-order.patch` is an optional **external renderer source patch**, copied unchanged from the existing project. It targets upstream reference revision `bb47b205ed0be2fb864269ee2d37fc886b81221e` and releases the buffer, then its pool, then backing allocation. It is not an NRO patch, is not applied automatically, and does not rebuild the host. Check applicability in a separately authorized host source checkout before using it. It does **not** solve all GPU synchronization/resource lifetime issues or certify crash freedom.

Before redistributing the starter with upstream binary components, obtain and preserve the upstream license notices corresponding to the exact archive/host provenance. This task did not retrieve or invent upstream license text. If you cannot establish redistribution permission, distribute your own source and instructions without the archive, and require users to supply an authorized matching shim.

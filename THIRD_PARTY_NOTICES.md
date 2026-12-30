# Third-party notices

Berry’s original contributions are covered by the [PolyForm Noncommercial License 1.0.0](LICENSE). The components below retain their own terms. Earlier license grants continue under their original terms.

| Component | License and attribution |
| --- | --- |
| [Aether](https://github.com/EyeSaberYT/Aether) | MIT, © 2026 Aether Contributors. The launcher core, provider integrations, and several data structures derive from Aether. The upstream copyright and license are retained in [LICENSE-AETHER](LICENSE-AETHER). |
| [egui-wgpu](https://github.com/emilk/egui/tree/master/crates/egui-wgpu) | MIT or Apache-2.0. Berry includes a modified 0.31.1 subtree. Upstream texts and the patch description are in [vendor/egui-wgpu](vendor/egui-wgpu). |
| [DM Sans](https://github.com/googlefonts/dm-sans) | SIL Open Font License 1.1. The bundled regular and bold fonts retain the copyright and terms in [assets/fonts/OFL.txt](assets/fonts/OFL.txt). |
| egui default fonts | The `epaint_default_fonts` dependency supplies fallback fonts under its combined code, OFL 1.1, and Ubuntu Font Licence terms. See the [upstream package](https://crates.io/crates/epaint_default_fonts). |
| [eframe and egui](https://github.com/emilk/egui), [wgpu](https://github.com/gfx-rs/wgpu), [winit](https://github.com/rust-windowing/winit) | MIT or Apache-2.0. |
| [Tokio](https://github.com/tokio-rs/tokio), [reqwest](https://github.com/seanmonstar/reqwest), [keyring](https://github.com/hwchen/keyring-rs) | MIT or MIT/Apache-2.0 per package metadata. |
| [cap-std](https://github.com/bytecodealliance/cap-std), [image](https://github.com/image-rs/image), [zip](https://github.com/zip-rs/zip2) | See the package licenses for their permissive terms and additional notices. |
| [SQLite](https://sqlite.org/copyright.html) and [rusqlite](https://github.com/rusqlite/rusqlite) | SQLite is in the public domain. The Rust bindings are MIT. |

The Berry strawberry mark, procedural fallback landscape, and Berry-specific shaders are project assets. The README screenshot depicts the optional cherry-grove artwork and supplied strawberry icon. Review their redistribution rights before using the screenshot in a public release. The standalone artwork, derived sky mask, and reference archive remain outside the repository. To supply artwork locally, point `BERRY_ART_DIR` to a directory with `berry-icon.png` at its root and `berry.jpg`, `rose.jpg`, `lilac.jpg`, `sky.jpg`, `mint.jpg`, and `grove-sky-mask.png` beneath `backgrounds/`. The background images must share dimensions with the mask.

The pinned dependency set is in [Cargo.lock](Cargo.lock). Relevant non-MIT terms in the full lockfile include MPL-2.0 (`option-ext`), CDLA-Permissive-2.0 (`webpki-roots`), Unicode-3.0 (ICU data and related crates), and BSD, ISC, Apache, Zlib, Boost, and font licenses. No additional dependency code is vendored in this repository. Before distributing binaries, generate notices for the actual target dependency graph, carry the full license texts and notices, and fulfill any component-specific source obligations.

Minecraft, Mojang, Microsoft, CurseForge and Modrinth brands belong to their respective owners. Berry does not contain Minecraft game executables, client JARs, official logos, or official game textures.

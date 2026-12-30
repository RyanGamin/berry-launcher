<div align="center">
  <img src="assets/icon.svg" alt="Berry Launcher strawberry mark" width="96" height="96">
  <h1>Berry Launcher</h1>
  <p><strong>A fresh home for your Minecraft worlds.</strong></p>
  <p>Native Rust, real-time liquid glass, and all your instances in one place.</p>
  <a href="https://www.rust-lang.org/"><img alt="Built with Rust" src="https://img.shields.io/badge/Rust-native-401A36?style=flat-square&amp;logo=rust&amp;logoColor=white"></a>
  <a href="LICENSE"><img alt="PolyForm Noncommercial 1.0.0 license" src="https://img.shields.io/badge/license-PolyForm%20Noncommercial-B32861?style=flat-square"></a>
  <img alt="Linux verified" src="https://img.shields.io/badge/Linux-verified-237255?style=flat-square&amp;logo=linux&amp;logoColor=white">
</div>

## A launcher built around your worlds

Berry is a source-available Minecraft: Java Edition launcher built on [Aether](https://github.com/EyeSaberYT/Aether). Its native GPU interface refracts the live scene through curved glass, with adjustable clarity and Day, Sunset, and Night lighting. It runs without a webview or Node runtime.

| | What you can do |
| --- | --- |
| **Make it yours** | Manage isolated instances, Java versions, memory, and loader settings for Vanilla, Fabric, Quilt, Forge, and NeoForge. |
| **Bring your worlds** | Copy compatible instances from Prism Launcher, MultiMC, CurseForge, the Modrinth App, or the official launcher. Choose what to import and keep your existing installation in place. |
| **Find something new** | Browse Modrinth and optionally CurseForge in Discover, check versions and dependencies, and install mods, packs, shaders, or resource packs. |
| **Keep the good stuff** | Manage worlds and backups, screenshots, server lists, and shareable Modrinth `.mrpack` profiles. |
| **Pick your glass** | Choose Liquid Visibility, True liquid glass, or Extra readability. Adjust accent tint, petals, parallax, and optics in Appearance. |

## Showcase

![Berry Launcher Home at sunset, with liquid glass controls over a cherry grove](docs/screenshots/home.png)

The [showcase guide](docs/showcase.md) covers capturing Discover and Appearance from a clean profile.

<a name="memory-usage"></a>

<details>
<summary>Memory usage</summary>

| Lowest | Average | Peak |
| ---: | ---: | ---: |
| 118.86 MB | 124.12 MB | 135.84 MB |

One desktop Linux session, with the Berry Launcher process’s resident memory sampled once per second over 30 seconds. This measures the launcher alone. Usage can vary by system and activity.

</details>

<a name="build-from-source"></a>

<details>
<summary>Build from source</summary>

Berry is verified on desktop Linux with Wayland and Vulkan. Windows and macOS are build targets that still need platform verification. Install Rust 1.90 or newer, a C/C++ build toolchain, and working GPU drivers. On Debian or Ubuntu, the Linux build dependencies include `build-essential`, `pkg-config`, `libwayland-dev`, and `libxkbcommon-dev`. Use an XDG desktop portal for native file dialogs and a Secret Service provider for Microsoft credential storage.

```sh
git clone https://github.com/RyanGamin/berry-launcher.git
cd berry-launcher
cargo build --release --locked
./target/release/berry
```

Run `cargo run --locked` for the development build. Berry can find an installed Java runtime or download a suitable one when the game needs it. Minecraft requires a license from Mojang or Microsoft.

| Optional setting | Purpose |
| --- | --- |
| `BERRY_MICROSOFT_CLIENT_ID` | A public-client Entra application ID approved for Minecraft Services. Enable device code flow and personal Microsoft accounts. No client secret is needed. |
| `BERRY_CURSEFORGE_API_KEY` | A CurseForge key authorized for your use. Modrinth discovery works without it. |
| `BERRY_ART_DIR` | A directory containing artwork you are authorized to use locally. The source build includes a procedural backdrop and the Berry mark. |

See [the environment template](.env.example) for variable names. Export configured values in your shell or launcher environment. Berry does not automatically read dotenv files. Online sign-in needs an approved app registration. See [Minecraft Services application review](https://aka.ms/mce-reviewappid).

</details>

<a name="under-the-hood"></a>

<details>
<summary>Under the hood</summary>

| Layer | Technology |
| --- | --- |
| Desktop UI | Rust, eframe, egui, and winit |
| Glass and lighting | wgpu and WGSL, with an ordered live backdrop capture |
| Launcher core | Tokio, reqwest, and the MIT-licensed Aether foundation |
| Account credentials | Device code sign-in and the operating system’s credential store |

Berry includes no launcher analytics, advertising, or telemetry. [Privacy](PRIVACY.md) explains what providers receive when you use online features.

</details>

<a name="transparency-report-our-use-of-ai"></a>

<details>
<summary>Transparency report: Our use of AI</summary>

Most of Berry’s design and implementation work was generated with AI, building on the existing Aether codebase. Human reviewers checked the generated work and tested the launcher in use.

</details>

<a name="contribute"></a>

<details>
<summary>Contribute</summary>

[Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Security reporting](SECURITY.md)

</details>

<a name="license-and-disclaimer"></a>

<details>
<summary>License and disclaimer</summary>

Berry’s original contributions are covered by the [PolyForm Noncommercial License 1.0.0](LICENSE). Code inherited from Aether remains under its [MIT license](LICENSE-AETHER). See the [third-party notices](THIRD_PARTY_NOTICES.md) for bundled assets and dependencies. Minecraft and its game files are subject to the [Minecraft EULA](https://www.minecraft.net/en-us/eula) and [Usage Guidelines](https://www.minecraft.net/en-us/usage-guidelines).

**NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.**

</details>

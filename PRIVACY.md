# Berry Launcher privacy notice

Berry Launcher has no analytics, advertising SDK, crash uploader, or launcher telemetry. Online features do make network requests. Providers receive the request, its IP address and timing, and the versioned Berry Launcher user agent. Their own privacy policies apply.

## What stays on your device

Berry stores launcher and instance settings, profile names and UUIDs, installed content records, downloaded files, worlds, backups, screenshots, and logs in your local data directory. You can override that directory with `AETHER_DATA_DIR`. Imports read the launcher folders you select and copy eligible content into a Berry instance.

Microsoft refresh tokens are stored in the OS credential store using Linux Secret Service, macOS Keychain, or Windows Credential Manager. Minecraft access tokens are held in memory and passed to Java when launching an online session. Java arguments may be visible to processes with access to your account or system, and game code and installed mods can access the session. Berry redacts known tokens from the launch arguments and game output it surfaces and removes the launcher’s CurseForge key from Java subprocess environments. Game and mod logs can still contain other personal information.

Older builds wrote account tokens to JSON. On first reading that data, Berry rewrites the account store without tokens and removes its former temporary account file. Online accounts from those files need a fresh sign-in. This does not erase copies already in backups, prior launcher data directories, or storage snapshots. Signing out removes Berry’s stored credential. Microsoft account settings control server-side revocation.

## When Berry contacts services

| Service | What is sent or requested |
| --- | --- |
| **Microsoft, Xbox Live, and Minecraft Services** | Device-code sign-in, session exchange and renewal, ownership/profile checks, and skin operations. If you upload a skin, the selected image is sent to Minecraft Services. Your password is entered on Microsoft’s site. |
| **Mojang, Minecraft libraries and runtime hosts, and loader providers** | Version metadata, game assets, libraries, Java runtimes, and Fabric, Quilt, Forge, or NeoForge files when needed. |
| **Modrinth** | Search terms and project/version IDs when browsing. Update and provenance checks may send hashes of installed files. Downloads and thumbnails can be served by provider CDNs. |
| **CurseForge and its authorized CDN** | Search terms, project and file IDs, and your configured API key when this integration is used. |
| **Other download hosts** | Packs and loader metadata can reference third-party HTTPS URLs. Following links opens the destination in your browser. |

Changes made by Minecraft, servers, mods, and your browser are outside this notice. Only install game content you trust. Review exported packs before sharing them because pack contents may include local configuration and worlds.

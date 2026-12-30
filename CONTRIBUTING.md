# Contributing to Berry

Use a current stable Rust toolchain with rustfmt and Clippy. See the [README](README.md) for platform dependencies. Use a temporary launcher data directory for changes involving accounts, saves, or downloads.

```sh
cargo fmt --all
cargo check --locked
cargo clippy --locked --all-targets
cargo test --locked
```

Keep pull requests focused and describe the behavior, verification, and any compatibility or privacy changes. For UI changes, include a screenshot from a clean profile if the imagery is redistributable. Record the provenance and license of bundled assets or vendored dependencies. Never attach live credentials, game binaries, or private launcher data.

Report vulnerabilities privately using [SECURITY.md](SECURITY.md). Contributions to launcher code are made under [the MIT license](LICENSE).

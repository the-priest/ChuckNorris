# Working on Chuck

- **Commit and push to `main`.** Don't make other branches or pull requests unless asked to.
- Build: `cargo build --release -p chuck`. Tests: `cargo test --workspace`. The window needs GTK 4.14+ and libadwaita 1.5+.
- [ARCHITECTURE.md](ARCHITECTURE.md) says how it is put together. Tests run real jobs against a scripted model, so nothing needs an API key.

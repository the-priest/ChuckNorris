# Working on Chuck

- **Commit and push to `main`.** Don't make other branches or pull requests unless asked to.
- **Every push to `main` that changes Chuck gets its own version**: `tools/bump.sh` for fixes, `tools/bump.sh minor` for something new. Write what changed under `## Unreleased` at the top of CHANGELOG.md first; the bump gives it its number.
- **A release** on GitHub is a version with notes: write `docs/RELEASE-<version>.md` for the number the bump will give, and CI publishes it with the builds that passed.
- Build: `cargo build --release -p chuck`. Tests: `tools/test.sh` (all of them, side by side) or `cargo test`. The window needs GTK 4.14+ and libadwaita 1.5+.
- [ARCHITECTURE.md](ARCHITECTURE.md) says how it is put together. Tests run real jobs against a scripted model, so nothing needs an API key.

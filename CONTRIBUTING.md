# Contributing

Thanks for helping. Fit is a small Windows app (Tauri 2, Rust and plain JavaScript).

1. Read [docs/developers.md](docs/developers.md) for the layout, the toolchain and how to run the app. [AGENTS.md](AGENTS.md) is the short version, for coding agents and anyone in a hurry: start, develop, release and which docs to update.
2. Run `scripts\test.ps1` before opening a pull request; CI runs the same checks.
3. Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) for titles (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `ci:`, `chore:`).
4. Add a line under **Unreleased** in [CHANGELOG.md](CHANGELOG.md) ([Keep a Changelog](https://keepachangelog.com/en/1.1.0/)) for anything a user would notice. Versions follow [SemVer](https://semver.org/).
5. Never put private data in code, tests or screenshots: IP addresses, Steam IDs, user names, emails or keys.

Security problems: see [SECURITY.md](SECURITY.md).

# Contributing

Thank you for helping. Small, focused changes are easiest to accept.

**This project is made with AI.** The code, tests, documents and translations were written by an AI assistant (Claude,
by Anthropic, through Claude Code), directed by the project owner, who set the requirements and tried the app as a user.
So please read existing code with a critical eye, and report anything that looks wrong. You may use AI tools for your
own changes too. Say so in the pull request, and test what you send.

## Fix or add a language

You do not need to install anything. You can edit the file on the GitHub website.

Each language is one text file in [lang](lang), named by its language tag, such as `lang/fr.txt`. The current
translations were made by machine, so native speakers will find things to improve.

**To fix one:** change the text to the right of the `=` sign and open a pull request. If you would rather not, open a
"Translation fix" issue and tell us the better wording.

**To add one:**

1. Copy `lang/en.txt` to `lang/<tag>.txt`.
2. Make the first line `# name: ` followed by the language's own name, for example `# name: Français`.
3. Make the second line `# search: ` followed by words people may type to find it: the English name first, then
   countries, for example `# search: French, France, Canada, Belgium`.
4. Translate the text to the right of each `=`. Keep every key, and keep `{0}` and `{1}` as they are. Keep it short,
   because most of it sits on small buttons.

The file is picked up by the next build. A test checks that every key is there and that the `{0}` marks match:

```powershell
cargo test every_language_is_complete
```

If your language is written from right to left, check that its tag is in the list in `rtl()` in `src/lang.rs`.

## Build and test

You need Windows 10 or later and:

- [Rust](https://rustup.rs) with the MSVC toolchain, which is the default on Windows
- the "Desktop development with C++" workload of the
  [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/)

```powershell
cargo test
cargo build --release --target x86_64-pc-windows-msvc

# 32-bit
rustup target add i686-pc-windows-msvc
cargo build --release --target i686-pc-windows-msvc

# ARM
rustup target add aarch64-pc-windows-msvc
cargo build --release --target aarch64-pc-windows-msvc

# Makes the release zips in dist\ from the three builds above
powershell -ExecutionPolicy Bypass -File scripts\package.ps1
```

To look at the interface without reading a real drive, for example to check a translation, make a small made-up index:

```powershell
cargo run --example demo "$env:TEMP\filewisp-demo\FileWisp"
$env:LOCALAPPDATA = "$env:TEMP\filewisp-demo"
cargo run
```

The tests do not need administrator rights. Running the app does, as described in the
[README](README.md#why-it-asks-for-administrator-permission).

## Code changes

- Run `cargo test` before you open a pull request. GitHub runs it again for x64, x86 and ARM64.
- Keep the program small. Please open an issue before you add a dependency or a large feature.
- Be extra careful in `src/svc.rs`, `src/proto.rs`, `src/ntfs.rs` and `src/setup.rs`. They run with administrator
  rights. Read [SECURITY.md](SECURITY.md) first.
- If you change dependencies, update [THIRD-PARTY.md](THIRD-PARTY.md).

## Making a release

For maintainers:

1. Set the same version in `Cargo.toml`, `assets/app.rc` and `assets/app.manifest`.
2. Add a section for it to [CHANGELOG.md](CHANGELOG.md).
3. Push a tag such as `v0.0.1`. GitHub Actions tests, builds, packages and publishes the release.

## Licence of contributions

By contributing, you agree that your work is released under the same terms as FileWisp: MIT or Unlicense, at the
user's choice. Only send work that you have the right to share.

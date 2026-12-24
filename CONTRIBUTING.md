# Contributing to docpass

Fixes and reports are welcome. You do not need to ask before opening a pull request for a bug fix.

## Before you start

- **A bug:** open an [issue](https://github.com/elfenomenokim/docpass/issues/new/choose) with the command, the output,
  `docpass --version` and your system. Do not attach a real document or a real password. A small file made for the
  report is best; the name of the program that locked the file helps too.
- **A bigger change** (a new format, a new command, a new dependency): open an issue first, so that the shape can be
  agreed before you write it.
- **A security problem:** do not open a public issue. See [SECURITY.md](SECURITY.md).
- **Guessing passwords** is not part of this tool and will not be added.

## Set up

Rust 1.89 or newer. No C compiler and no other library is needed.

```sh
git clone https://github.com/elfenomenokim/docpass
cd docpass
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --check
```

The tests make their own files. `DOCPASS_FIXTURES=DIR cargo test` also writes the old Office samples into `DIR`, so that
you can open them with another program. `DOCPASS_BIN=PATH cargo test --test cli` tests another build of the program.

## What a good patch has

- **A test** that fails without the change. For a new kind of file, make the file in the test.
- **Both languages.** Every text a person reads is in `src/text.rs`, English and Korean side by side. If you do not write
  Korean, say so in the pull request.
- **The same data in both languages.** JSON keys, `error` codes and exit codes are for programs. They do not change with
  the language, and an existing one keeps its meaning.
- **A line under Unreleased** in [CHANGELOG.md](CHANGELOG.md) when a user would notice.
- **The platforms you did not test** written in the pull request. The `tests` workflow runs on Linux, macOS and Windows.

## Review

Every pull request runs an automatic review. A finding can be wrong: say why in the pull request.
[AGENTS.md](AGENTS.md#code-review-rules) lists what counts as a defect.

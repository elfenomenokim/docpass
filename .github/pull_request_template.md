## What and why

<!-- One paragraph: the problem, and what this changes. -->

## How to check it

```sh
cargo test --locked
```

<!-- For a file from another program: which program and version locked it. Never attach a real document. -->

## Checklist

- [ ] `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings` pass
- [ ] A test fails without this change
- [ ] New texts are in `src/text.rs` in English and Korean
- [ ] `CHANGELOG.md` has a line under Unreleased
- [ ] I name the platforms I did not test (macOS, Linux, Windows)

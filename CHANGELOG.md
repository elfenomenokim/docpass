# Changelog

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Changed

- New, shorter README in English and Korean, with install commands that put the program on the `PATH`.
  Reference, formats, comparison and limits moved to `docs/`.

## [0.1.0] - 2026-12-25

First public release.

### Added

- `check`: tells for each file whether it needs a password to open, has only limits on printing or editing, or is free.
- `open`: writes an unlocked copy of a PDF, xlsx, xlsm, docx, pptx, xls or doc file, with one or several candidate passwords.
- `set`: writes a locked copy of a PDF (AES-256) or an xlsx, xlsm, docx or pptx file (AES-256, SHA-512).
- `--password-file FILE` and `--password-file -` keep a password out of the process list.
- `--json` for scripts, with stable error codes.
- English and Korean messages (`--lang`, `DOCPASS_LANG`).

[Unreleased]: https://github.com/elfenomenokim/docpass/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/elfenomenokim/docpass/releases/tag/v0.1.0

<div align="center">

<img src="https://raw.githubusercontent.com/elfenomenokim/docpass/main/docs/logo.svg" width="96" height="96" alt="A page with a keyhole">

# docpass

**Unlock and lock PDF, Excel and Word files in batches, with passwords you know.**

[한국어](https://github.com/elfenomenokim/docpass/blob/main/README.ko.md) · [First use](#first-use) · [Reference](https://github.com/elfenomenokim/docpass/blob/main/docs/commands.md) · [Comparison](https://github.com/elfenomenokim/docpass/blob/main/docs/commands.md#compared-with-other-tools)

[![crates.io](https://img.shields.io/crates/v/docpass)](https://crates.io/crates/docpass) [![license](https://img.shields.io/github/license/elfenomenokim/docpass)](https://github.com/elfenomenokim/docpass/blob/main/LICENSE)

</div>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/elfenomenokim/docpass/main/docs/demo/dark.gif">
    <img src="https://raw.githubusercontent.com/elfenomenokim/docpass/main/docs/demo/light.gif" width="800" alt="docpass finds that estimate.xlsx needs a password, writes an unlocked copy and a locked PDF, and the sources are still there">
  </picture>
</p>

Files that arrive with a password stop your scripts and make you open and re-save them one at a time. docpass unlocks and locks them from the command line, PowerPoint too. **It opens files with a password you know. It does not find or guess passwords.**

- `docpass check *`: which of these files are locked?
- `docpass open *.xlsx --password-file pw.txt`: unlock all of them; the password is one of a few.
- `docpass set contract.pdf --password-file pw.txt`: lock this before I send it.

Each file gets its own line, and one that fails does not stop the others. In PowerShell, write `(Get-ChildItem *.xlsx)` for `*.xlsx`, and `(Get-ChildItem -File)` for `*`.

## Why

- **One program for PDF and Office.** No Office, no Python, nothing else to install.
- **Your file stays as it was.** It is only read. The result is a new file, and an existing one is never replaced.
- **You can be unsure of the password.** Give several candidates and it says which one worked.
- **Nothing leaves your computer.** It makes no network connection, so no contract goes to a website.

## Install

**macOS**, Apple silicon or Intel:

```sh
curl -L https://github.com/elfenomenokim/docpass/releases/download/v0.1.0/docpass-0.1.0-macos-universal.tar.gz | tar xz
sudo mkdir -p /usr/local/bin && sudo mv docpass-0.1.0-macos-universal/docpass /usr/local/bin/
```

**Linux x64**:

```sh
curl -L https://github.com/elfenomenokim/docpass/releases/download/v0.1.0/docpass-0.1.0-linux-x64.tar.gz | tar xz
sudo mv docpass-0.1.0-linux-x64/docpass /usr/local/bin/
```

**Windows**, in PowerShell:

```powershell
irm https://github.com/elfenomenokim/docpass/releases/download/v0.1.0/docpass-0.1.0-windows-x64.zip -OutFile docpass.zip
Expand-Archive docpass.zip .
$env:Path += ";$PWD\docpass-0.1.0-windows-x64"
docpass --version
```

`docpass --version` prints `docpass 0.1.0` when it is ready. On Windows the `$env:Path` line lasts for that window; to keep the command, put `docpass.exe` in a folder on your `PATH`. With Rust 1.89 or newer, `cargo install docpass --locked` works too. Checksums of the downloads: [SHA256SUMS.txt](https://github.com/elfenomenokim/docpass/releases/download/v0.1.0/SHA256SUMS.txt).

## First use

Work in the folder that holds your files (`cd Downloads`, say); `contract.pdf` and `estimate.xlsx` stand for your own.

**1. See what is locked.**

```console
$ docpass check contract.pdf estimate.xlsx
contract.pdf: PDF, opens without a password
estimate.xlsx: Excel, needs a password to open
```

**2. Make `pw.txt`** with one line, the password of `estimate.xlsx`. Save it as plain UTF-8 text: Notepad does; in TextEdit choose Format → Make Plain Text first.

**3. Unlock, then lock.**

```console
$ docpass open estimate.xlsx --password-file pw.txt
estimate.xlsx: unlocked → ./estimate-unlocked.xlsx
$ docpass set contract.pdf --password-file pw.txt
contract.pdf: locked → ./contract-locked.pdf
```

`set` locks with what is in `pw.txt`: before you send a real file, put a new password there, not the one you were sent. `open` also takes several candidates, one per line; `set` takes exactly one. Delete the file when you are done.

## Before you use it

- `--password P` also works, but the password then shows in the process list while it runs and may stay in your shell history.
- A changed PDF loses the validity of its digital signature. Check signatures in the original.
- It reads PDF, `.xlsx`, `.xlsm`, `.docx`, `.pptx`, `.xls` and `.doc`. It cannot lock `.xls` or `.doc` (save as `.xlsx` or `.docx` first), and cannot open `.ppt`, certificate or document-security locks, or the old XOR lock. `set` writes AES-256. Protection of a sheet against editing is left as it is.
- It does not verify the checksum of encrypted Office content, so it will not notice deliberate tampering.
- We have not run the released Linux x64 program; CI tests the code on Linux x64.

[Reference and all limits](https://github.com/elfenomenokim/docpass/blob/main/docs/commands.md) · [Changes](https://github.com/elfenomenokim/docpass/blob/main/CHANGELOG.md) · [Contributing](https://github.com/elfenomenokim/docpass/blob/main/CONTRIBUTING.md) · [Security](https://github.com/elfenomenokim/docpass/blob/main/SECURITY.md)

---

If it saves you some re-saving, a star helps the next person with a folder of locked files find it. A file type it cannot open? [Open an issue](https://github.com/elfenomenokim/docpass/issues), without attaching the file.

[MIT](https://github.com/elfenomenokim/docpass/blob/main/LICENSE) · Not affiliated with Adobe or Microsoft. Excel, Word and PowerPoint are trademarks of Microsoft.

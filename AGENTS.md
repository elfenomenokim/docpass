# Agent guide

## Set up for a user

Goal: the user can check, open and lock their own files with `docpass`. No step needs an account or a permission.

1. See what is there: `docpass --version` prints `docpass 0.1.0` or newer. If it does, go to step 3.
2. Install it.
   - With Rust 1.89 or newer (`cargo --version`): `cargo install docpass --locked`.
   - Otherwise take the file for the system from the
     [latest release](https://github.com/elfenomenokim/docpass/releases/latest): `macos-universal.tar.gz`,
     `linux-x64.tar.gz` or `windows-x64.zip`. Compare its checksum with `SHA256SUMS.txt`, unpack it, and put the
     program into a folder on the user's `PATH` (`~/.local/bin`; on Windows `%LOCALAPPDATA%\Programs\docpass`, then
     add that folder to the user's `Path`).
3. Choose the language: English is the default. For a Korean user set `DOCPASS_LANG=ko` in the shell profile, or pass
   `--lang ko`. It also decides the word that is added to a file name.
4. Only the person can do this: tell you the password. Say: "Please type the password of this file. I will not store it."
   Pass it with `--password-file -` on standard input, not with `--password`, which shows in the process list.
5. Prove that it works without a file of theirs:

   ```sh
   printf '%%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Count 1/Kids[3 0 R]>>endobj\n3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 99 99]/Resources<<>>>>endobj\nxref\n0 4\n0000000000 65535 f \n0000000009 00000 n \n0000000052 00000 n \n0000000101 00000 n \ntrailer<</Size 4/Root 1 0 R>>\nstartxref\n176\n%%%%EOF\n' > try.pdf
   echo spring-1234 | docpass set try.pdf --password-file -
   docpass check try-locked.pdf
   ```

   The last line must be `try-locked.pdf: PDF, needs a password to open`. Remove `try.pdf` and `try-locked.pdf`.
6. If a file does not open:
   - `wrong_password`: ask for the password again. Check capital letters and spaces. Do not try passwords of your own.
   - `refused`: read `message`. Most often the new name is taken: use `--out DIR`, never remove the existing file.
   - `unreadable`: the format is one of those under Limits in docs/commands.md, or the file is damaged. Say which.

For a script or an agent, `--json` gives one object with a result for each file. The exit codes are in docs/commands.md.

## Layout

- `src/main.rs`: the command line, what a file is, the three jobs, output.
- `src/text.rs`: every text a person reads, English and Korean side by side.
- `src/pdf.rs`: PDF through `lopdf`. lopdf skips what it cannot read, so this module stops when an object that is used is
  missing, and reads its own result back. It also handles an encryption dictionary that stands in the trailer itself.
- `src/office.rs`: xlsx, xlsm, docx, pptx. `ms-offcrypto-writer` locks, `office-crypto` opens Office 2007 files.
- `src/agile.rs`: opens the encryption of Office 2010 and newer with every hash and key size.
- `src/old.rs`: xls and doc with RC4.
- `src/place.rs`: the name of the new file, and how it appears complete or not at all.
- `tests/cli.rs`: the built program on files made in the test.
- `docs/bench/`: the comparison with other tools. `docs/demo/`: the tapes and invented files of the GIF.

## Build and test

```sh
cargo build --release --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --check
```

## Rules

- The source file is only read. An existing file is never replaced or removed.
- A password is never printed, logged, written to a file or passed to another program.
- JSON keys, `error` codes and exit codes stay as they are, in every language.
- A new text goes into `src/text.rs` in both languages, and nowhere else.
- No password guessing, no word lists, no brute force.
- No C or C++ dependency: `cargo install` must work without a C compiler.
- Test files are made in the tests. No real document, name or password in the repository.

## Code review rules

A change is a real defect when it:

- changes, replaces or removes a file the user already has;
- leaves a partial new file, or a temporary file after an error;
- says that a file is locked or unlocked without having read the result back;
- shows a password in output, in an error or in a file;
- gives different data, error codes or exit codes in the two languages;
- crashes or loops on a damaged or crafted file;
- weakens the encryption that `set` writes (PDF AES-256 revision 6; Office AES-256 with SHA-512);
- breaks the build or the tests on macOS, Linux or Windows.

Not defects: wording, formatting, comment style, or a private helper with another name.

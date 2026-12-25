# Reference and limits

[README](https://github.com/elfenomenokim/docpass/blob/main/README.md) · [한국어](https://github.com/elfenomenokim/docpass/blob/main/docs/ko/commands.md)

## Commands

```text
docpass check FILE...
docpass open  FILE... [--password P]... [--password-file F] [--out DIR]
docpass set   FILE... (--password P | --password-file F) [--out DIR]
```

| Option | Meaning |
|---|---|
| `--password P` | A password. For `open`, repeat it to try several in order. |
| `--password-file F` | One password per line, UTF-8; `-` is standard input. |
| `--out DIR` | Write into this folder under the same name. Without it: beside the source as `NAME-unlocked.EXT` or `NAME-locked.EXT`. |
| `--json` | One JSON object instead of text. |
| `--lang en\|ko` | Language of help and messages, and of the word added to a file name. `DOCPASS_LANG` sets it too. English is the default; docpass does not look at your system's language. |

**Exit codes.** 0: done. 1: a wrong password, or refused, for example because the new name is taken. 2: a file cannot be
read, or the command is wrong. With several files each has its own result, and the highest code counts.

**JSON.** The keys and the `error` codes (`wrong_password`, `refused`, `unreadable`) are the same in every language;
only `message` is translated.

```console
$ docpass open estimate.xlsx --password autumn-1234 --out inbox --json
{"files":[{"error":"wrong_password","file":"estimate.xlsx","message":"The password is not correct.","ok":false}],"ok":false}
$ docpass open estimate.xlsx --password spring-1234 --out inbox --json
{"files":[{"file":"estimate.xlsx","kind":"xlsx","ok":true,"output":"inbox/estimate.xlsx","password_position":1,"signature_invalid":false}],"ok":true}
```

`--out DIR` needs a folder that already exists.

## Keeping the password out of sight

`--password` is the short way, but other programs on your computer can see it in the process list (`ps`, Task Manager)
while docpass runs, and your shell may keep it in its history. A password from a file or from standard input is in neither:

```sh
docpass open estimate.xlsx --password-file passwords.txt
read -rs PW && printf '%s\n' "$PW" | docpass open estimate.xlsx --password-file -
```

docpass never prints a password. With several candidates it tells the position of the one that opened the file.

## Formats

| Kind | check | open | set |
|---|:-:|---|---|
| pdf | ✓ | RC4 40 and 128 bit, AES-128, AES-256 | AES-256 (PDF 2.0, revision 6) |
| xlsx, xlsm, docx, pptx | ✓ | Office 2007 and newer: AES-128 to AES-256, SHA-1 to SHA-512 | AES-256, SHA-512, as Office 2013 and newer write it |
| xls, doc | ✓ | RC4 of Office 97 to 2003 | no: save the file as xlsx or docx first |

Some PDFs open without a password but limit printing or editing. `check` says so, `open` writes a copy without the
limits, and `set` replaces them with your password and tells you.

## Compared with other tools

A locked file stops a script. The tools that can open one know either PDF or Office, not both, and some need a C++
library or Python. docpass is one program for both, made for the everyday case: files you received with a password, and
files you send with one.

| | docpass 0.1.0 | [qpdf](https://github.com/qpdf/qpdf) 12.4.3 | [msoffcrypto-tool](https://github.com/nolze/msoffcrypto-tool) 6.1.2 |
|---|---|---|---|
| PDF | check, open, set | check, open, set | – |
| xlsx, docx, pptx | check, open, set | – | check, open, set |
| xls, doc | check, open | – | check, open |
| ppt, and xls with the old XOR lock | – | – | check, open |
| Several files and several passwords in one command | yes | one password per command | one file and one password per command |
| After a wrong password | no new file | no new file | an unusable output file stays |
| Needs | nothing else | its own C++ library | Python |

**Take qpdf** when you want more from a PDF: separate passwords for opening and for changing, limits on printing, repair
of a damaged file, splitting and merging. **Take msoffcrypto-tool** for a `.ppt`, for the XOR lock of very old Excel
files, for a check that the encrypted content was not changed, or as a Python library.

One run, start of the program included, median of 30 (Apple M5 Pro, with other work running; the tools took turns):

| | docpass | qpdf | msoffcrypto-tool |
|---|---|---|---|
| PDF, 20 KB: open | 15 ms | 31 ms | – |
| PDF, 20 KB: set | 18 ms | 32 ms | – |
| PDF, 10 MB: open | 50 ms | 129 ms | – |
| PDF, 10 MB: set | 64 ms | 123 ms | – |
| xlsx, 20 KB: open | 180 ms | – | 373 ms |
| xlsx, 20 KB: set | 130 ms | – | 340 ms |
| xlsx, 10 MB: open | 176 ms | – | 201 ms |
| xlsx, 10 MB: set | 796 ms | – | 209 ms |

docpass is slower at locking a large Office file: it writes the encrypted file more slowly, and then opens it again to
compare it with yours. The numbers, and what each tool opened, are in [docs/bench/results.json](https://github.com/elfenomenokim/docpass/blob/main/docs/bench/results.json);
[docs/bench/compare.py](https://github.com/elfenomenokim/docpass/blob/main/docs/bench/compare.py) measures again.

## How it works

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/elfenomenokim/docpass/main/docs/diagrams/how-it-works.dark.png">
    <img src="https://raw.githubusercontent.com/elfenomenokim/docpass/main/docs/diagrams/how-it-works.light.png" width="560" alt="docpass reads your file, unlocks or locks a copy, reads the result back, and writes a new file only when the result is good">
  </picture>
</p>

The new file appears complete or not at all, also on a network share. On macOS and Linux it gets the access rights of
your file.

## Limits

**Not opened**

- A PDF locked with a certificate or a document-security product.
- `.ppt`, Excel and Word files with the XOR lock of Office 95, and an old `.xls` with a pivot table.
- The protection of a sheet or workbook against editing is not an opening password. docpass leaves it as it is.

**Good to know**

- A changed PDF loses the validity of its digital signature. docpass says so; check the signature in your original.
- A PDF gets one password for opening and for changing. docpass cannot set limits on printing.
- Office files carry a checksum of the encrypted content. docpass does not verify it, so it does not notice a file that
  somebody changed on purpose.
- docpass holds the whole file in memory.
- Messages about a wrong command line (`error: unexpected argument …`) are in English in both languages.

**Windows**

- PowerShell and cmd do not expand `*.pdf` for a program. In PowerShell: `docpass check (Get-ChildItem *.pdf)`.
- Windows PowerShell 5.1 sends `?` instead of letters outside ASCII through a pipe. For such a password use a file saved
  as UTF-8, or set `$OutputEncoding = [Text.UTF8Encoding]::new()` first.

**What we ran.** The full tests on macOS (Apple silicon), Windows 11 x64 and Linux arm64; Excel on Windows opened a
workbook that docpass had locked. The Intel part of the macOS program passed the command tests under Rosetta on
Apple silicon, not on an Intel Mac. We built the Linux x64 program but did not run it; the
[tests workflow](https://github.com/elfenomenokim/docpass/blob/main/.github/workflows/tests.yml) covers Linux x64.

#!/usr/bin/env python3
"""Compares docpass with qpdf and msoffcrypto-tool on the same files: what each can check, open and lock, and the time of one run.

  DOCPASS_FIXTURES=DIR cargo test --locked --bin docpass       # old .xls and .doc samples
  python3 docs/bench/compare.py --docpass target/release/docpass --fixtures DIR [--samples DIR] [--out docs/bench/results.json]

qpdf must be on PATH, and msoffcrypto-tool too: run this with the Python of a virtual environment that has it. --samples is tests/inputs of
https://github.com/nolze/msoffcrypto-tool: files that Office itself locked. Every other file is made here.
"""
import argparse
import json
import platform
import random
import shutil
import statistics
import subprocess
import tempfile
import time
import zipfile
import zlib
from importlib import metadata
from pathlib import Path

PASSWORD, WRONG = "spring-1234", "autumn-1234"
SAMPLES = {
    "ecma376agile_sha1_password.xlsx": "xlsx, Office 2010 (AES-128, SHA-1)",
    "example_password.xlsx": "xlsx, Office 2013 (AES-256, SHA-512)",
    "example_password.docx": "docx, Office 2013 (AES-256, SHA-512)",
    "ecma376standard_password.docx": "docx, Office 2007 (AES-128)",
    "rc4cryptoapi_password.xls": "xls, RC4 CryptoAPI",
    "rc4cryptoapi_password.doc": "doc, RC4 CryptoAPI",
    "rc4cryptoapi_password.ppt": "ppt, RC4 CryptoAPI",
    "xor_password_123456789012345.xls": "xls, XOR",
}


def pdf(path, size):
    noise = zlib.compress(random.Random(7).randbytes(size))  # Packed, as in a real PDF, so that no tool spends time on it.
    text = b"BT /F1 20 Tf 50 700 Td (Estimate 2026) Tj ET"
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Extra 5 0 R"
        b" /Resources << /Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >> >>",
        b"<< /Length %d >>\nstream\n%s\nendstream" % (len(text), text),
        b"<< /Filter /FlateDecode /Length %d >>\nstream\n%s\nendstream" % (len(noise), noise),
    ]
    out, at = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n"), []
    for number, body in enumerate(objects, 1):
        at.append(len(out))
        out += b"%d 0 obj\n%s\nendobj\n" % (number, body)
    start = len(out)
    out += b"xref\n0 6\n0000000000 65535 f \n" + b"".join(b"%010d 00000 n \n" % a for a in at)
    out += b"trailer\n<< /Size 6 /Root 1 0 R /ID [<0011> <0011>] >>\nstartxref\n%d\n%%%%EOF\n" % start
    path.write_bytes(out)


def package(path, part, size):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_STORED) as target:
        target.writestr("[Content_Types].xml",
                        '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>')
        target.writestr(part, "<document/>")
        target.writestr("media/image1.bin", random.Random(8).randbytes(size))


class Tools:
    def __init__(self, docpass):
        self.docpass = str(docpass)

    def run(self, *command):
        return subprocess.run([str(c) for c in command], stdin=subprocess.DEVNULL, capture_output=True, timeout=300)

    def commands(self, tool, job, file, out, password):
        """The command for one job; None when the tool has none. qpdf and docpass write into a folder of their own."""
        is_pdf = file.suffix == ".pdf"
        if tool == "docpass":
            return {"check": [self.docpass, "check", file],
                    "open": [self.docpass, "open", file, "--password", password, "--out", out.parent],
                    "set": [self.docpass, "set", file, "--password", password, "--out", out.parent]}[job]
        if tool == "qpdf" and is_pdf:
            return {"check": ["qpdf", "--requires-password", file],
                    "open": ["qpdf", f"--password={password}", "--decrypt", file, out],
                    "set": ["qpdf", "--encrypt", password, password, "256", "--", file, out]}[job]
        if tool == "msoffcrypto-tool" and not is_pdf:
            return {"check": ["msoffcrypto-tool", "--test", file],
                    "open": ["msoffcrypto-tool", "-p", password, file, out],
                    "set": ["msoffcrypto-tool", "-e", "-p", password, file, out]}[job]
        return None

    def says_locked(self, tool, file):
        done = self.run(*self.commands(tool, "check", file, file, ""))
        if tool == "docpass":
            done = self.run(self.docpass, "check", file, "--json")
            return json.loads(done.stdout)["files"][0].get("locked")
        return {0: True, 1: False, 2: False, 3: False}.get(done.returncode)


def same(opened, plain):
    """The new file holds what the source of the locked file held; without a source, that it is no locked file any more."""
    if not opened.is_file() or not opened.stat().st_size:
        return False
    if opened.suffix == ".pdf":
        state = subprocess.run(["qpdf", "--is-encrypted", str(opened)], capture_output=True).returncode
        read = subprocess.run(["qpdf", "--qdf", str(opened), "-"], capture_output=True).stdout
        return state == 2 and b"(Estimate 2026) Tj" in read and random.Random(7).randbytes(20_000) in read
    if plain:
        return opened.read_bytes() == plain.read_bytes()
    return b"EncryptedPackage" not in opened.read_bytes().replace(b"\0", b"")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--docpass", type=Path, required=True)
    parser.add_argument("--fixtures", type=Path)
    parser.add_argument("--samples", type=Path)
    parser.add_argument("--runs", type=int, default=30)
    parser.add_argument("--out", type=Path, default=Path(__file__).with_name("results.json"))
    asked = parser.parse_args()
    tools = Tools(asked.docpass.resolve())
    names = ("docpass", "qpdf", "msoffcrypto-tool")
    with tempfile.TemporaryDirectory() as root:
        root = Path(root)
        parts = {"xlsx": "xl/workbook.xml", "docx": "word/document.xml", "pptx": "ppt/presentation.xml"}
        for label, size in (("small", 20_000), ("large", 10_000_000)):
            pdf(root / f"{label}.pdf", size)
            for kind, part in parts.items():
                package(root / f"{label}.{kind}", part, size)
        small = root / "small.pdf"
        rows = []  # label, locked file, password, source
        for label, words in {"PDF, RC4 40-bit": ["40"], "PDF, RC4 128-bit": ["128", "--use-aes=n"],
                             "PDF, AES-128": ["128", "--use-aes=y"], "PDF, AES-256": ["256"]}.items():
            target = root / (label.replace("PDF, ", "").replace(" ", "-") + ".pdf")
            subprocess.run(["qpdf", "--allow-weak-crypto", "--encrypt", PASSWORD, "owner", *words, "--", small, target], check=True)
            rows.append((label, target, PASSWORD, small))
        if asked.fixtures:
            for file in sorted(asked.fixtures.glob("old-*")):
                scheme = file.stem.removeprefix("old-").replace("97", "RC4 of Office 97").replace("2002-", "RC4 CryptoAPI, bits: ")
                rows.append((f"{file.suffix[1:]}, {scheme} (made by our tests)", file, "pw" if file.suffix == ".doc" else "비번1234", None))
        if asked.samples:
            for name, label in SAMPLES.items():
                rows.append((label + " (locked by Office)", asked.samples / name,
                             "123456789012345" if "xor" in name else "Password1234_", None))
        opens = []
        for number, (label, file, password, plain) in enumerate(rows):
            row = {"file": label}
            for tool in names:
                if tools.commands(tool, "open", file, file, "") is None:
                    row[tool] = None
                    continue
                result = {"check": tools.says_locked(tool, file)}
                for name, word in (("open", password), ("wrong_password_refused", WRONG)):
                    folder = root / f"{number}-{tool}-{name}"
                    folder.mkdir()
                    out = folder / file.name
                    code = tools.run(*tools.commands(tool, "open", file, out, word)).returncode
                    if name == "open":
                        result[name] = code in (0, 3) and same(out, plain)
                    else:
                        result[name] = code not in (0, 3)
                        result["file_left_after_wrong_password"] = out.exists()
                row[tool] = result
            opens.append(row)
        locks = []
        for kind in ("pdf", *parts):
            source, row = root / f"small.{kind}", {"file": kind}
            for tool in names:
                folder = root / f"set-{tool}-{kind}"
                folder.mkdir()
                command = tools.commands(tool, "set", source, folder / source.name, PASSWORD)
                if command is None:
                    row[tool] = None
                    continue
                code = tools.run(*command).returncode
                readers = {}
                for reader in names:
                    back = root / f"set-{tool}-{kind}-{reader}"
                    back.mkdir()
                    opening = tools.commands(reader, "open", folder / source.name, back / source.name, PASSWORD)
                    if opening:
                        tools.run(*opening)
                        readers[reader] = same(back / source.name, source)
                row[tool] = {"exit": code, "opened_by": readers}
            locks.append(row)
        times = []
        for label in ("small", "large"):
            for kind in ("pdf", "xlsx"):
                source = root / f"{label}.{kind}"
                holder = root / f"holder-{label}-{kind}"
                holder.mkdir()
                assert tools.run(*tools.commands("docpass", "set", source, holder / source.name, PASSWORD)).returncode == 0
                locked = holder / source.name
                for job in ("check", "open", "set"):
                    row = {"file": f"{label} {kind}", "bytes": source.stat().st_size, "job": job}
                    commands = [t for t in names if tools.commands(t, job, source, source, "")]
                    taken = {t: [] for t in commands}
                    for _ in range(asked.runs):  # In turn, so that a busy moment meets all of them.
                        for tool in commands:
                            folder = Path(tempfile.mkdtemp(dir=root))
                            command = tools.commands(tool, job, source if job == "set" else locked, folder / source.name, PASSWORD)
                            start = time.perf_counter()
                            code = tools.run(*command).returncode
                            taken[tool].append((time.perf_counter() - start) * 1000)
                            assert code in (0, 3), command
                            shutil.rmtree(folder)
                    row.update({t: {"median_ms": round(statistics.median(v), 1), "min_ms": round(min(v), 1)} for t, v in taken.items()})
                    times.append(row)
    version = lambda *c: (lambda d: (d.stdout + d.stderr).decode().split("\n")[0].strip())(tools.run(*c))
    cpu = version("sysctl", "-n", "machdep.cpu.brand_string") if platform.system() == "Darwin" else platform.machine()
    result = {
        "computer": f"{cpu}, {platform.system()} {platform.release()}",
        "versions": {"docpass": version(tools.docpass, "--version").split()[-1], "qpdf": version("qpdf", "--version").split()[-1],
                     "msoffcrypto-tool": metadata.version("msoffcrypto-tool"), "python": platform.python_version()},
        "runs_per_time": asked.runs, "open": opens, "set": locks, "time": times}
    asked.out.write_text(json.dumps(result, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(json.dumps(result, ensure_ascii=False))


if __name__ == "__main__":
    main()

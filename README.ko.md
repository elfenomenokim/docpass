<div align="center">

<img src="https://raw.githubusercontent.com/elfenomenokim/docpass/main/docs/logo.svg" width="96" height="96" alt="열쇠 구멍이 있는 문서">

# docpass

**암호 걸린 PDF와 엑셀, 아는 암호로 한꺼번에 풀고 겁니다.**

[English](https://github.com/elfenomenokim/docpass/blob/main/README.md) · [처음 쓰기](#처음-쓰기) · [사용법](https://github.com/elfenomenokim/docpass/blob/main/docs/ko/commands.md) · [비교](https://github.com/elfenomenokim/docpass/blob/main/docs/ko/commands.md#다른-도구와-비교)

[![crates.io](https://img.shields.io/crates/v/docpass)](https://crates.io/crates/docpass) [![라이선스](https://img.shields.io/github/license/elfenomenokim/docpass)](https://github.com/elfenomenokim/docpass/blob/main/LICENSE)

</div>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/elfenomenokim/docpass/main/docs/demo/dark-ko.gif">
    <img src="https://raw.githubusercontent.com/elfenomenokim/docpass/main/docs/demo/light-ko.gif" width="800" alt="estimate.xlsx에 암호가 있는 것을 확인하고, 암호를 푼 사본과 암호를 건 PDF를 만드는 화면. 원본은 그대로 남아 있다">
  </picture>
</p>

거래처나 회사에서 받은 파일에 암호가 걸려 있을 때, 하나씩 열어 다른 이름으로 저장하지 않아도 됩니다. 워드와 파워포인트도 됩니다. **아는 암호로 여는 도구이고, 잊은 암호를 찾아 주지는 않습니다.**

- `docpass check *`: 어느 파일에 암호가 걸려 있지?
- `docpass open *.xlsx --password-file pw.txt`: 받은 엑셀을 한 번에 풀어 줘. 암호는 몇 개 중 하나야.
- `docpass set contract.pdf --password-file pw.txt`: 보내기 전에 암호를 걸어 줘.

결과는 파일마다 한 줄씩 나오고, 하나가 실패해도 나머지는 계속합니다. PowerShell에서는 `*.xlsx` 자리에 `(Get-ChildItem *.xlsx)`, `*` 자리에 `(Get-ChildItem -File)`라고 적으세요.

## 다른 점

- **PDF와 오피스를 프로그램 하나로 다룹니다.** 엑셀이나 파이썬을 깔지 않아도 됩니다. 실행 파일 하나면 됩니다.
- **원본은 그대로입니다.** 읽기만 하고, 결과는 새 파일로 만듭니다. 같은 이름의 파일이 있으면 덮어쓰지 않고 멈춥니다.
- **암호가 헷갈려도 괜찮습니다.** 후보를 여러 개 주면 차례로 시도하고 몇 번째로 열렸는지 알려 줍니다.
- **파일이 컴퓨터 밖으로 나가지 않습니다.** 인터넷에 접속하지 않습니다. 사이트에 계약서를 올릴 필요가 없습니다.

## 설치

**맥** (Apple silicon, Intel)

```sh
curl -L https://github.com/elfenomenokim/docpass/releases/download/v0.1.0/docpass-0.1.0-macos-universal.tar.gz | tar xz
sudo mkdir -p /usr/local/bin && sudo mv docpass-0.1.0-macos-universal/docpass /usr/local/bin/
```

**리눅스 x64**

```sh
curl -L https://github.com/elfenomenokim/docpass/releases/download/v0.1.0/docpass-0.1.0-linux-x64.tar.gz | tar xz
sudo mv docpass-0.1.0-linux-x64/docpass /usr/local/bin/
```

**윈도우** (PowerShell)

```powershell
irm https://github.com/elfenomenokim/docpass/releases/download/v0.1.0/docpass-0.1.0-windows-x64.zip -OutFile docpass.zip
Expand-Archive docpass.zip .
$env:Path += ";$PWD\docpass-0.1.0-windows-x64"
docpass --version
```

`docpass --version`이 `docpass 0.1.0`을 보여 주면 끝입니다. 윈도우의 `$env:Path` 줄은 그 창에서만 적용됩니다. 계속 쓰려면 `docpass.exe`를 `PATH`에 있는 폴더로 옮기세요. Rust 1.89 이상이 있으면 `cargo install docpass --locked`도 됩니다. 내려받은 파일의 체크섬은 [SHA256SUMS.txt](https://github.com/elfenomenokim/docpass/releases/download/v0.1.0/SHA256SUMS.txt)에 있습니다.

## 처음 쓰기

터미널에서 파일이 있는 폴더로 옮겨 가서 합니다(예: `cd Downloads`). 아래의 `contract.pdf`와 `estimate.xlsx`는 예시이니 내 파일 이름으로 바꾸세요.

**1. 한국어로 바꿉니다.** 메시지는 영어가 기본입니다.

```sh
export DOCPASS_LANG=ko
```

PowerShell에서는 `$env:DOCPASS_LANG = 'ko'`를 실행합니다.

**2. 무엇이 잠겼는지 봅니다.**

```console
$ docpass check contract.pdf estimate.xlsx
contract.pdf: PDF, 열기 암호 없음
estimate.xlsx: 엑셀, 열기 암호 있음
```

**3. `pw.txt`를 만듭니다.** `estimate.xlsx`의 암호를 한 줄만 적고 UTF-8 일반 텍스트로 저장하세요. 메모장은 그대로 저장하면 되고, 맥의 텍스트 편집기는 먼저 '포맷 → 일반 텍스트 만들기'를 누르세요.

**4. 풀고, 겁니다.**

```console
$ docpass open estimate.xlsx --password-file pw.txt
estimate.xlsx: 암호를 풀었어요 → ./estimate_암호해제.xlsx
$ docpass set contract.pdf --password-file pw.txt
contract.pdf: 암호를 걸었어요 → ./contract_암호.pdf
```

`set`은 `pw.txt`에 적힌 암호를 겁니다. 실제로 보낼 파일이라면 받은 암호를 그대로 쓰지 말고 새 암호를 적으세요. 풀 때(`open`)는 후보를 한 줄에 하나씩 여러 개 적어도 되지만, 걸 때는 하나만 있어야 합니다. 끝나면 `pw.txt`를 지우세요.

## 알아 둘 것

- `--password 암호`로 바로 적을 수도 있지만, 실행되는 동안 프로세스 목록에 보이고 셸 기록에 남을 수 있습니다.
- 전자서명이 있는 PDF는 새 파일에서 서명이 무효가 됩니다. 서명 확인은 원본으로 하세요.
- PDF, `.xlsx`, `.xlsm`, `.docx`, `.pptx`, `.xls`, `.doc`을 읽습니다. `.xls`, `.doc`에는 암호를 걸지 못합니다(`.xlsx`, `.docx`로 저장한 뒤 거세요). `.ppt`, 인증서나 문서 보안 제품(DRM)으로 잠근 파일, 옛 XOR 방식으로 잠근 엑셀·워드는 열지 못합니다. 거는 암호는 AES-256이고, 시트 편집 보호는 그대로 둡니다.
- 오피스 파일은 누가 일부러 고친 내용이 있는지까지는 검사하지 않습니다.
- 배포하는 리눅스 x64 실행 파일은 직접 돌려 보지 않았습니다. 코드는 리눅스 x64 자동 테스트(CI)를 거칩니다.

[사용법과 전체 한계](https://github.com/elfenomenokim/docpass/blob/main/docs/ko/commands.md) · [바뀐 점](https://github.com/elfenomenokim/docpass/blob/main/CHANGELOG.md) · [기여](https://github.com/elfenomenokim/docpass/blob/main/CONTRIBUTING.md) · [보안 신고](https://github.com/elfenomenokim/docpass/blob/main/SECURITY.md)

---

암호 걸린 파일 때문에 하던 반복 작업이 줄었다면 별 하나 눌러 주세요. 같은 일로 고생하는 사람이 이 도구를 찾는 데 도움이 됩니다. 안 열리는 파일 종류가 있으면 [이슈](https://github.com/elfenomenokim/docpass/issues)로 알려 주세요(파일은 올리지 마세요).

[MIT](https://github.com/elfenomenokim/docpass/blob/main/LICENSE) · Adobe, Microsoft와 관계없는 프로젝트입니다.

<!-- language-check: allow — public Korean documentation -->
# 사용법과 한계

[README](https://github.com/elfenomenokim/docpass/blob/main/README.ko.md) · [English](https://github.com/elfenomenokim/docpass/blob/main/docs/commands.md)

## 명령

```text
docpass check 파일...
docpass open  파일... [--password 암호]... [--password-file 암호파일] [--out 폴더]
docpass set   파일... (--password 암호 | --password-file 암호파일) [--out 폴더]
```

| 옵션 | 뜻 |
|---|---|
| `--password P` | 암호. `open`에서는 여러 번 써서 차례로 시도할 수 있습니다. |
| `--password-file F` | 한 줄에 암호 하나씩 적은 UTF-8 파일. `-`는 표준 입력입니다. |
| `--out DIR` | 이 폴더에 원본과 같은 이름으로 만듭니다. 없으면 원본 옆에 `이름_암호해제.확장자`, `이름_암호.확장자`로 만듭니다. |
| `--json` | 글 대신 JSON 하나로 출력합니다. |
| `--lang en\|ko` | 도움말과 메시지, 파일 이름에 붙는 말의 언어. `DOCPASS_LANG`으로도 정합니다. 기본은 영어이고, 시스템 언어를 따라가지 않습니다. |

**종료 코드.** 0은 완료, 1은 암호가 틀렸거나 거절한 경우(같은 이름의 파일이 있을 때 등), 2는 파일을 읽을 수 없거나 명령이
잘못된 경우입니다. 파일이 여럿이면 결과는 파일마다 따로 나오고, 종료 코드는 가장 큰 값입니다.

**JSON.** 키와 `error` 값(`wrong_password`, `refused`, `unreadable`)은 언어와 상관없이 같습니다. `message`만 언어를
따릅니다.

```console
$ docpass open estimate.xlsx --password autumn-1234 --out inbox --json
{"files":[{"error":"wrong_password","file":"estimate.xlsx","message":"암호가 맞지 않아요.","ok":false}],"ok":false}
$ docpass open estimate.xlsx --password spring-1234 --out inbox --json
{"files":[{"file":"estimate.xlsx","kind":"xlsx","ok":true,"output":"inbox/estimate.xlsx","password_position":1,"signature_invalid":false}],"ok":true}
```

`--out`에는 이미 있는 폴더를 지정하세요.

## 암호가 남에게 보이지 않게

`--password`는 간편하지만, docpass가 도는 동안 같은 컴퓨터의 다른 프로그램이 프로세스 목록(`ps`, 작업 관리자)에서
암호를 볼 수 있고 셸 기록에도 남을 수 있습니다. 파일이나 표준 입력으로 주면 어느 쪽에도 남지 않습니다.

```sh
docpass open estimate.xlsx --password-file passwords.txt
read -rs PW && printf '%s\n' "$PW" | docpass open estimate.xlsx --password-file -
```

docpass는 암호를 화면에 찍지 않습니다. 여러 개를 주면 몇 번째 암호로 열렸는지만 알려 줍니다.

## 지원 형식

| 형식 | 확&#8288;인 | 풀기 | 걸기 |
|---|:-:|---|---|
| pdf | ✓ | RC4 40·128비트, AES-128, AES-256 | AES-256 (PDF 2.0, revision 6) |
| xlsx, xlsm, docx, pptx | ✓ | 오피스 2007 이후: AES-128~256, SHA-1~512 | AES-256, SHA-512 (오피스 2013 이후와 같은 방식) |
| xls, doc | ✓ | 오피스 97~2003의 RC4 | 안 됨. xlsx나 docx로 저장한 뒤 거세요 |

암호 없이 열리지만 인쇄나 편집만 막아 둔 PDF도 있습니다. `check`가 그렇다고 알려 주고, `open`은 제한이 없는 사본을
만듭니다. `set`은 제한을 없애고 새 암호를 걸면서 그 사실을 알려 줍니다.

## 다른 도구와 비교

암호가 걸린 파일이 하나만 섞여도 자동화는 거기서 멈춥니다. 그런데 기존 도구는 PDF나 오피스 가운데 한쪽만 다루고,
C++ 라이브러리나 파이썬이 있어야 하는 것도 있습니다. docpass는 프로그램 하나로 둘 다 다룹니다. 암호와 함께 받은 파일을
풀고, 보낼 파일에 암호를 거는 일상적인 일에 맞췄습니다.

| | docpass 0.1.0 | [qpdf](https://github.com/qpdf/qpdf) 12.4.3 | [msoffcrypto-tool](https://github.com/nolze/msoffcrypto-tool) 6.1.2 |
|---|---|---|---|
| PDF | 확인, 풀기, 걸기 | 확인, 풀기, 걸기 | – |
| xlsx, docx, pptx | 확인, 풀기, 걸기 | – | 확인, 풀기, 걸기 |
| xls, doc | 확인, 풀기 | – | 확인, 풀기 |
| ppt, 옛 XOR 방식 xls | – | – | 확인, 풀기 |
| 한 번에 여러 파일, 여러 암호 | 됨 | 암호는 한 번에 하나 | 파일도 암호도 한 번에 하나 |
| 암호가 틀렸을 때 | 새 파일 없음 | 새 파일 없음 | 못 쓰는 결과 파일이 남음 |
| 따로 필요한 것 | 없음 | C++ 라이브러리 | 파이썬 |

**qpdf가 나은 경우**: 열기 암호와 편집 암호를 따로 걸 때, 인쇄를 제한할 때, 깨진 PDF를 고치거나 나누고 합칠 때.
**msoffcrypto-tool이 나은 경우**: `.ppt`나 아주 오래된 XOR 방식 엑셀을 열 때, 암호화된 내용이 바뀌지 않았는지 검사할 때,
파이썬 코드에서 바로 쓸 때.

프로그램이 뜨는 시간까지 넣어 30번 잰 중앙값입니다(Apple M5 Pro, 다른 작업이 도는 상태에서 도구를 번갈아 실행).

| | docpass | qpdf | msoffcrypto-tool |
|---|---|---|---|
| PDF 20 KB 풀기 | 15 ms | 31 ms | – |
| PDF 20 KB 걸기 | 18 ms | 32 ms | – |
| PDF 10 MB 풀기 | 50 ms | 129 ms | – |
| PDF 10 MB 걸기 | 64 ms | 123 ms | – |
| xlsx 20 KB 풀기 | 180 ms | – | 373 ms |
| xlsx 20 KB 걸기 | 130 ms | – | 340 ms |
| xlsx 10 MB 풀기 | 176 ms | – | 201 ms |
| xlsx 10 MB 걸기 | 796 ms | – | 209 ms |

큰 오피스 파일에 암호를 거는 일은 docpass가 더 느립니다. 암호화한 파일을 쓰는 속도가 느린 데다, 다 쓴 뒤 다시 열어 원본과
비교하기 때문입니다. 도구마다 무엇을 열었는지까지 담은 측정값은 [docs/bench/results.json](https://github.com/elfenomenokim/docpass/blob/main/docs/bench/results.json)에 있고,
[docs/bench/compare.py](https://github.com/elfenomenokim/docpass/blob/main/docs/bench/compare.py)로 다시 잴 수 있습니다.

## 동작 방식

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/elfenomenokim/docpass/main/docs/diagrams/how-it-works.ko.dark.png">
    <img src="https://raw.githubusercontent.com/elfenomenokim/docpass/main/docs/diagrams/how-it-works.ko.light.png" width="560" alt="내 파일을 읽어 암호를 풀거나 건 다음, 결과를 다시 읽어 이상이 없을 때만 새 파일을 만든다">
  </picture>
</p>

새 파일은 다 만들어진 상태로만 나타납니다. 네트워크 공유 폴더에서도 쓰다 만 파일이 보이지 않습니다. macOS와 Linux에서는
원본의 접근 권한을 그대로 따릅니다.

## 한계

**열지 못하는 파일**

- 인증서나 문서 보안 제품으로 잠근 PDF
- `.ppt`, 오피스 95의 XOR 방식으로 잠근 엑셀·워드, 피벗 테이블이 든 옛 `.xls`
- 시트 보호나 통합 문서 보호는 열기 암호가 아니므로 건드리지 않습니다.

**알아 둘 점**

- 전자서명이 있는 PDF는 새 파일에서 서명이 무효가 됩니다. docpass가 알려 주니 서명은 원본으로 확인하세요.
- PDF에는 열기와 편집에 같은 암호를 겁니다. 인쇄 제한은 걸 수 없습니다.
- 오피스 파일에 든 암호화 내용의 체크섬은 검사하지 않습니다. 누가 일부러 고친 파일이어도 알아채지 못합니다.
- 파일 전체를 메모리에 올립니다.
- 명령을 잘못 썼을 때 나오는 메시지(`error: unexpected argument …`)는 한국어로 정해도 영어입니다.

**Windows**

- PowerShell과 cmd는 `*.pdf`를 파일 목록으로 바꿔 주지 않습니다. PowerShell에서는 `docpass check (Get-ChildItem *.pdf)`로 쓰세요.
- Windows PowerShell 5.1은 파이프로 한글을 보내면 `?`로 바꿔 버립니다. 한글 암호는 UTF-8로 저장한 파일로 주거나, 먼저
  `$OutputEncoding = [Text.UTF8Encoding]::new()`를 실행하세요.

**직접 돌려 본 환경.** macOS(Apple silicon), Windows 11 x64, Linux arm64에서 전체 테스트를 돌렸고, docpass로 암호를 건 파일을
Windows용 엑셀에서 열어 봤습니다. macOS 실행 파일의 Intel 부분은 Intel Mac이 아니라 Apple silicon의 Rosetta에서 명령 테스트를
통과했습니다. Linux x64 실행 파일은 빌드만 하고 직접 돌려 보지는 못했으며, Linux x64 테스트는
[tests 워크플로](https://github.com/elfenomenokim/docpass/blob/main/.github/workflows/tests.yml)가 맡습니다.

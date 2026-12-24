//! Every word a person reads, in English and Korean. JSON keys, error codes and exit codes are not here: they never change.
use std::fmt::Display;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Debug, clap::ValueEnum)]
pub enum Lang {
    En,
    Ko,
}

static CHOSEN: OnceLock<Lang> = OnceLock::new();

/// Set once, before the first text; English when nobody chose.
pub fn choose(lang: Lang) {
    let _ = CHOSEN.set(lang);
}

macro_rules! texts {
    ($($name:ident($($value:ident),*) $en:literal $ko:literal)*) => {
        $(pub fn $name($($value: impl Display),*) -> String {
            match CHOSEN.get() {
                Some(Lang::Ko) => format!($ko),
                _ => format!($en),
            }
        })*
    };
}

texts! {
    // Help
    about()
        "Checks, opens and sets the opening password of PDF, Excel, Word and PowerPoint files. The source is never changed: each job writes a new file."
        "PDF·엑셀·워드·파워포인트 파일의 열기 암호를 확인하고, 풀고, 겁니다. 원본은 바꾸지 않고 새 파일을 만듭니다."
    help_json() "Print the result as one JSON object" "결과를 JSON 한 덩어리로 출력"
    help_lang() "Language of help, results and messages; also DOCPASS_LANG" "도움말·결과·안내의 언어. DOCPASS_LANG로도 정합니다"
    help_check() "Tell for each file whether it is locked, and what kind it is" "잠긴 파일인지, 어떤 종류인지 파일마다 알려줍니다"
    help_open() "Open with a password you know and write a new file without one" "아는 암호로 열어 암호 없는 새 파일을 만듭니다"
    help_set()
        "Write a new file with a password (PDF AES-256, current Office formats)"
        "암호를 건 새 파일을 만듭니다 (PDF AES-256, 새 오피스 형식)"
    help_beside() "Write the new file beside the source under a new name (default)" "원본 옆에 새 이름으로 만들기 (기본값)"
    help_password()
        "Password. Repeat it to try several in order. While the program runs, it shows in this computer's process list"
        "암호. 여러 번 쓰면 차례로 시도합니다. 실행 중에는 이 컴퓨터의 프로세스 목록에 보입니다"
    help_password_file()
        "File with one password per line; - is standard input. Does not show in the process list"
        "한 줄에 암호 하나씩 적은 파일. - 는 표준 입력. 프로세스 목록에 보이지 않습니다"
    help_out()
        "Folder for the new file (same name as the source). Without it: beside the source under a new name"
        "새 파일을 만들 폴더 (이름은 원본과 같음). 없으면 원본 옆에 새 이름으로"

    unknown_language(given)
        "DOCPASS_LANG is '{given}'. It must be en or ko."
        "DOCPASS_LANG가 '{given}'예요. en이나 ko여야 해요."

    // Added to the name of a new file beside its source
    word_unlocked() "-unlocked" "_암호해제"
    word_locked() "-locked" "_암호"

    // Results
    kind_excel() "Excel" "엑셀"
    kind_word() "Word" "워드"
    kind_powerpoint() "PowerPoint" "파워포인트"
    kind_old_excel() "old Excel (.xls)" "옛 엑셀(.xls)"
    kind_old_word() "old Word (.doc)" "옛 워드(.doc)"
    kind_office() "Office" "오피스"
    is_free() "opens without a password" "열기 암호 없음"
    is_limited() "opens without a password, printing or editing is limited" "열기 암호는 없고 인쇄·편집 제한만 있음"
    is_locked() "needs a password to open" "열기 암호 있음"
    is_signed() ", digitally signed" ", 전자서명 있음"
    opened_with(at) "unlocked with password number {at}" "{at}번째 암호로 풀었어요"
    opened() "unlocked" "암호를 풀었어요"
    opened_limits()
        "had no opening password; removed the limits on printing or editing"
        "열기 암호는 없었고 인쇄·편집 제한만 풀었어요"
    locked() "locked" "암호를 걸었어요"
    limits_gone()
        "The limits on printing or editing in the source are not in the new file."
        "원본에 있던 인쇄·편집 제한은 새 파일에는 없어요."
    signature_gone()
        "This PDF is digitally signed. The signature is not valid in the new file; check it in the source."
        "전자서명이 있는 PDF라서 새 파일에서는 서명이 유효하지 않아요. 서명 확인은 원본으로 하세요."

    // Reasons: the password
    wrong_password() "The password is not correct." "암호가 맞지 않아요."
    password_needed()
        "This file needs a password to open. Give one with --password or --password-file."
        "열기 암호가 있는 파일이에요. --password나 --password-file로 암호를 주세요."
    password_file(why) "Cannot read the password file: {why}" "암호 파일을 읽을 수 없어요: {why}"
    password_file_utf8() "The password file is not UTF-8." "암호 파일이 UTF-8이 아니에요."
    one_password(count)
        "Give exactly one password to lock with. There are {count} now."
        "걸 암호는 하나만 주세요. 지금은 {count}개예요."
    password_shape()
        "A password to lock with must have 1 to 127 bytes and no control characters such as a line break."
        "걸 암호는 1~127바이트이고 줄바꿈 같은 제어 문자가 없어야 해요."
    pdf_password_refused() "A PDF cannot be locked with this password." "이 암호로는 PDF를 잠글 수 없어요."

    // Reasons: nothing to do, or no place for the new file
    already_free() "This file has no password. No new file was made." "암호가 없는 파일이에요. 새로 만들지 않았어요."
    already_locked()
        "This file already has an opening password. Unlock it with open first, then lock the new file."
        "이미 열기 암호가 있는 파일이에요. 먼저 open으로 푼 파일에 걸어 주세요."
    old_format()
        "The old formats (.xls, .doc) cannot be locked. Save the file as xlsx or docx first."
        "옛 형식(.xls, .doc)에는 걸 수 없어요. xlsx나 docx로 저장한 뒤 걸어 주세요."
    no_folder(dir) "No such folder: {dir}" "폴더가 없어요: {dir}"
    taken(file)
        "A file with this name already exists, so no new file was made: {file}"
        "같은 이름의 파일이 이미 있어서 만들지 않았어요: {file}"
    write_failed(why) "Cannot write the new file: {why}" "새 파일을 쓰지 못했어요: {why}"
    lock_failed(why) "Cannot lock the file: {why}" "암호를 걸지 못했어요: {why}"
    locked_differs()
        "The locked file did not open to the same content as the source, so it was not kept."
        "건 파일을 다시 열어 보니 원본과 달라서 만들지 않았어요."
    new_differs()
        "The new file did not open to the same content as the source, so it was not kept."
        "만든 파일을 다시 열어 보니 원본과 달라서 만들지 않았어요."
    new_not_locked()
        "The new file opened without a password, so it was not kept."
        "만든 파일이 암호 없이 열려서 만들지 않았어요."

    // Reasons: the file
    unreadable(why)
        "The file is damaged or in a format that cannot be read ({why})."
        "파일이 손상됐거나 읽을 수 없는 형식이에요 ({why})."
    not_there(why)
        "Cannot read the file: {why}"
        "파일이 손상됐거나 읽을 수 없는 형식이에요 ({why})."
    not_a_document() "This is not a PDF, Excel, Word or PowerPoint file." "PDF나 엑셀·워드·파워포인트 파일이 아니에요."
    not_office() "This is not an Excel, Word or PowerPoint file." "엑셀·워드·파워포인트 파일이 아니에요."
    not_supported()
        "This format is not supported. PDF, xlsx, xlsm, docx, pptx, xls and doc files are."
        "지원하지 않는 형식이에요. PDF와 엑셀·워드·파워포인트만 다뤄요."
    other_security()
        "This PDF is locked with a certificate or a security product, not with a password, so it cannot be opened here."
        "암호가 아니라 전용 프로그램이나 인증서로 잠근 PDF라서 열 수 없어요."

    // Inside unreadable(...)
    why_missing(name) "no {name}" "{name} 없음"
    why_scheme() "unknown encryption" "알 수 없는 암호화 방식이에요"
    why_length() "the encrypted content has a wrong length" "암호화된 내용의 길이가 맞지 않아요"
    why_no_lock() "no information about the password" "암호 정보가 없어요"
    why_cut() "the file ends too early" "파일이 중간에 끊겼어요"
    why_xor_excel()
        "this Excel file uses the very old XOR lock, which this tool cannot open"
        "아주 옛날 방식(XOR)으로 잠근 엑셀이라 이 도구로는 열 수 없어요"
    why_xor_word()
        "this Word file uses the very old XOR lock, which this tool cannot open"
        "아주 옛날 방식(XOR)으로 잠근 워드라 이 도구로는 열 수 없어요"
    why_pivot()
        "this old Excel file has a pivot table, which this tool cannot unlock completely"
        "피벗 테이블이 든 옛 엑셀이라 이 도구로는 온전히 풀 수 없어요"
    why_still_locked() "the unlocked file is still locked" "푼 파일을 다시 열어 보니 아직 잠겨 있어요"
    why_no_index() "the index of this locked PDF is broken" "목차가 깨진 암호 PDF예요"
    why_not_decrypted(count) "parts that cannot be decrypted: {count}" "풀리지 않는 부분이 {count}곳 있어요"
    why_not_read(count) "parts that cannot be read: {count}" "읽히지 않는 부분이 {count}곳 있어요"
    why_no_pages() "a PDF without pages" "쪽이 없는 PDF예요"
    why_no_name() "no file name" "이름이 없어요"
    why_no_folder() "no folder" "폴더가 없어요"
}

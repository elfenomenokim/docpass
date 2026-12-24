//! The built program on files made here: what a person asks for, and what must not happen.
use lopdf::{Document, Object, dictionary};
use serde_json::Value;
use std::io::{Cursor, Write as _};
use std::path::Path;
use std::process::{Command, Stdio};

struct Ran {
    exit: i32,
    text: String,
}

fn run(args: &[&str]) -> Ran {
    fed(args, "")
}

fn fed(args: &[&str], input: &str) -> Ran {
    spoken(None, args, input)
}

/// With DOCPASS_LANG set to `lang`.
fn spoken(lang: Option<&str>, args: &[&str], input: &str) -> Ran {
    // DOCPASS_BIN: another build of the program, for a test run on another computer than the one that built it.
    let program = std::env::var("DOCPASS_BIN").unwrap_or(env!("CARGO_BIN_EXE_docpass").into());
    let mut child = Command::new(program)
        .args(args)
        .env_remove("DOCPASS_LANG")
        .envs(lang.map(|lang| ("DOCPASS_LANG", lang)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    let text = [out.stdout, out.stderr].concat();
    Ran {
        exit: out.status.code().unwrap(),
        text: String::from_utf8(text).unwrap(),
    }
}

fn data(ran: &Ran) -> Value {
    serde_json::from_str(&ran.text).unwrap()
}

/// Two pages with text, a bookmark, a filled form field and, when asked, a signature.
fn pdf(signed: bool) -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let pages = doc.new_object_id();
    let font = doc.add_object(dictionary! {"Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica"});
    let mut kids = Vec::new();
    for n in 1..=2 {
        let text = format!("BT /F1 20 Tf 50 700 Td (page number {n}) Tj ET");
        let content = doc.add_object(lopdf::Stream::new(dictionary! {}, text.into_bytes()));
        kids.push(doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages, "Contents" => content,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Resources" => dictionary! {"Font" => dictionary! {"F1" => font}},
        }));
    }
    let mut fields = vec![doc.add_object(dictionary! {
        "FT" => "Tx", "T" => Object::string_literal("name"), "V" => Object::string_literal("filled in"),
        "Type" => "Annot", "Subtype" => "Widget", "P" => kids[0],
        "Rect" => vec![50.into(), 600.into(), 200.into(), 620.into()],
    })];
    if signed {
        let value = doc.add_object(dictionary! {
            "Type" => "Sig", "Filter" => "Adobe.PPKLite", "Contents" => Object::string_literal("signature bytes"),
            "ByteRange" => vec![0.into(), 10.into(), 20.into(), 30.into()],
        });
        fields.push(doc.add_object(dictionary! {"FT" => "Sig", "T" => Object::string_literal("sign"), "V" => value}));
    }
    let page: Object = kids[1].into();
    let kids: Vec<Object> = kids.into_iter().map(Into::into).collect();
    let fields: Vec<Object> = fields.into_iter().map(Into::into).collect();
    doc.set_object(pages, dictionary! {"Type" => "Pages", "Count" => 2, "Kids" => kids});
    let outlines = doc.new_object_id();
    let mark = doc.add_object(dictionary! {
        "Title" => Object::string_literal("second"), "Parent" => outlines,
        "Dest" => vec![page, Object::Name(b"Fit".to_vec())],
    });
    doc.set_object(
        outlines,
        dictionary! {"Type" => "Outlines", "First" => mark, "Last" => mark, "Count" => 1},
    );
    let root = doc.add_object(dictionary! {
        "Type" => "Catalog", "Pages" => pages, "Outlines" => outlines, "AcroForm" => dictionary! {"Fields" => fields},
    });
    doc.trailer.set("Root", root);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}

fn package(parts: &[&str]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for part in parts {
        zip.start_file(*part, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(part.repeat(500).as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn put(dir: &Path, name: &str, bytes: &[u8]) -> String {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path.to_str().unwrap().to_owned()
}

fn names(dir: &Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    all.sort();
    all
}

#[test]
fn a_pdf_is_locked_and_opened_with_everything_in_it() {
    let dir = tempfile::tempdir().unwrap();
    let source = pdf(false);
    let plain = put(dir.path(), "a.pdf", &source);
    let ran = run(&["set", &plain, "--password", "s3cret-pw"]);
    assert_eq!(ran.exit, 0, "{}", ran.text);
    assert!(!ran.text.contains("s3cret-pw"));
    let locked = dir.path().join("a-locked.pdf");
    let locked = locked.to_str().unwrap();
    let raw = std::fs::read(locked).unwrap();
    assert!(!raw.windows(9).any(|w| w == b"filled in"));
    let seen = data(&run(&["check", locked, &plain, "--json"]));
    assert_eq!(seen["files"][0]["locked"], true);
    assert_eq!(seen["files"][1]["locked"], false);

    let ran = run(&["open", locked, "--password", "no", "--password", "s3cret-pw"]);
    assert_eq!(ran.exit, 0, "{}", ran.text);
    assert!(ran.text.contains("password number 2"));
    assert!(!ran.text.contains("s3cret-pw"));
    let opened = std::fs::read(dir.path().join("a-locked-unlocked.pdf")).unwrap();
    let doc = Document::load_mem(&opened).unwrap();
    assert!(!doc.was_encrypted());
    let last = doc.objects.keys().map(|id| id.0).max().unwrap();
    assert_eq!(doc.reference_table.size, last + 1);
    assert_eq!(doc.get_pages().len(), 2);
    assert!(doc.extract_text(&[2]).unwrap().contains("page number 2"));
    let all: Vec<&Object> = doc.objects.values().collect();
    let has = |key: &[u8], text: &[u8]| {
        all.iter().any(|o| {
            o.as_dict()
                .and_then(|d| d.get(key))
                .and_then(Object::as_str)
                .is_ok_and(|s| s == text)
        })
    };
    assert!(has(b"V", b"filled in") && has(b"Title", b"second"));
    assert_eq!(std::fs::read(&plain).unwrap(), source);
    assert_eq!(std::fs::read(locked).unwrap(), raw);
}

#[test]
fn an_office_package_comes_back_byte_for_byte() {
    let dir = tempfile::tempdir().unwrap();
    for (name, parts) in [
        ("a.xlsx", &["[Content_Types].xml", "xl/workbook.xml"][..]),
        (
            "b.xlsm",
            &["[Content_Types].xml", "xl/workbook.xml", "xl/vbaProject.bin"],
        ),
        ("c.docx", &["[Content_Types].xml", "word/document.xml"]),
        ("d.pptx", &["[Content_Types].xml", "ppt/presentation.xml"]),
    ] {
        let source = package(parts);
        let plain = put(dir.path(), name, &source);
        let (safe, back) = (dir.path().join("safe"), dir.path().join("back"));
        let _ = (std::fs::create_dir(&safe), std::fs::create_dir(&back));
        assert_eq!(
            run(&["set", &plain, "--password", "1234", "--out", safe.to_str().unwrap()]).exit,
            0
        );
        let locked = safe.join(name);
        let seen = data(&run(&["check", locked.to_str().unwrap(), "--json"]));
        assert_eq!(seen["files"][0]["locked"], true);
        assert_eq!(seen["files"][0]["kind"], name.split('.').next_back().unwrap());
        let ran = run(&[
            "open",
            locked.to_str().unwrap(),
            "--password",
            "1234",
            "--out",
            back.to_str().unwrap(),
            "--json",
        ]);
        assert_eq!(data(&ran)["files"][0]["password_position"], 1);
        assert_eq!(std::fs::read(back.join(name)).unwrap(), source);
    }
}

#[test]
fn a_wrong_password_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let book = package(&["xl/workbook.xml"]);
    let files = [put(dir.path(), "a.pdf", &pdf(false)), put(dir.path(), "b.xlsx", &book)];
    assert_eq!(run(&["set", &files[0], &files[1], "--password", "right"]).exit, 0);
    let before = names(dir.path());
    let locked: Vec<String> = ["a-locked.pdf", "b-locked.xlsx"]
        .map(|n| dir.path().join(n).to_str().unwrap().to_owned())
        .into();
    let ran = run(&["open", &locked[0], &locked[1], "--password", "wrong-pw", "--json"]);
    assert_eq!(ran.exit, 1);
    assert!(!ran.text.contains("wrong-pw"));
    for row in data(&ran)["files"].as_array().unwrap() {
        assert_eq!(row["error"], "wrong_password");
    }
    let ran = run(&["open", &locked[0]]);
    assert!(ran.exit == 1 && ran.text.contains("--password"), "{}", ran.text);
    assert_eq!(names(dir.path()), before);
}

#[test]
fn a_name_that_exists_stops_and_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let plain = put(dir.path(), "a.xlsx", &package(&["xl/workbook.xml"]));
    put(dir.path(), "a-locked.xlsx", b"somebody's file");
    let ran = run(&["set", &plain, "--password", "1234"]);
    assert_eq!(ran.exit, 1, "{}", ran.text);
    assert_eq!(
        std::fs::read(dir.path().join("a-locked.xlsx")).unwrap(),
        b"somebody's file"
    );
    // --out naming the source's own folder must not mean the source itself.
    let own = tempfile::tempdir().unwrap();
    let plain = put(own.path(), "a.xlsx", &package(&["xl/workbook.xml"]));
    assert_eq!(
        run(&[
            "set",
            &plain,
            "--password",
            "1234",
            "--out",
            own.path().to_str().unwrap()
        ])
        .exit,
        0
    );
    assert_eq!(names(own.path()), ["a-locked.xlsx", "a.xlsx"]);
}

#[test]
fn passwords_come_from_a_file_or_stdin_and_hangul_in_either_form() {
    let dir = tempfile::tempdir().unwrap();
    let plain = put(dir.path(), "a.pdf", &pdf(false));
    let book = put(dir.path(), "b.xlsx", &package(&["xl/workbook.xml"]));
    assert_eq!(
        fed(&["set", &plain, &book, "--password-file", "-"], "급여 2026\n").exit,
        0
    );
    let list = put(
        dir.path(),
        "list.txt",
        "x\r\n\u{1100}\u{1173}\u{11b8}\u{110b}\u{1167} 2026\r\n".as_bytes(),
    );
    let locked = ["a-locked.pdf", "b-locked.xlsx"].map(|n| dir.path().join(n).to_str().unwrap().to_owned());
    let ran = run(&["open", &locked[0], &locked[1], "--password-file", &list, "--json"]);
    assert_eq!(ran.exit, 0, "{}", ran.text);
    assert_eq!(data(&ran)["files"][1]["password_position"], 2);
    // Two passwords to lock with is a mistake, not a choice.
    assert_eq!(run(&["set", &plain, "--password-file", &list]).exit, 1);
}

#[test]
fn a_pdf_with_its_encryption_written_into_the_trailer_opens() {
    let dir = tempfile::tempdir().unwrap();
    let plain = put(dir.path(), "a.pdf", &pdf(false));
    assert_eq!(run(&["set", &plain, "--password", "1234"]).exit, 0);
    let locked = std::fs::read(dir.path().join("a-locked.pdf")).unwrap();
    // The same file as MuPDF and others write it: a table and the dictionary itself behind /Encrypt.
    let doc = Document::load_mem(&locked).unwrap();
    let inner = doc.get_encrypted().unwrap().clone();
    let old = doc.trailer.get(b"Encrypt").unwrap().as_reference().unwrap().0;
    let mut trailer = dictionary! {"Encrypt" => inner, "Size" => i64::from(doc.max_id) + 1};
    for key in ["Root", "ID"] {
        trailer.set(key, doc.trailer.get(key.as_bytes()).unwrap().clone());
    }
    let mut rows = String::from("0000000000 65535 f \n");
    for id in 1..=doc.max_id {
        rows += &match doc.reference_table.get(id) {
            // The dictionary's own object is not used any more.
            Some(lopdf::xref::XrefEntry::Normal { offset, .. }) if id != old => {
                format!("{offset:010} 00000 n \n")
            }
            _ => "0000000000 00000 f \n".into(),
        };
    }
    let mut bytes = locked[..doc.xref_start].to_vec();
    bytes.extend(format!("xref\n0 {}\n{rows}trailer\n", doc.max_id + 1).into_bytes());
    lopdf::Writer::write_object(&mut bytes, &Object::Dictionary(trailer)).unwrap();
    bytes.extend(format!("\nstartxref\n{}\n%%EOF", doc.xref_start).into_bytes());
    let inline = put(dir.path(), "inline.pdf", &bytes);
    assert_eq!(data(&run(&["check", &inline, "--json"]))["files"][0]["locked"], true);
    assert_eq!(
        data(&run(&["open", &inline, "--password", "no", "--json"]))["files"][0]["error"],
        "wrong_password"
    );
    let ran = run(&["open", &inline, "--password", "1234"]);
    assert_eq!(ran.exit, 0, "{}", ran.text);
    let opened = Document::load(dir.path().join("inline-unlocked.pdf")).unwrap();
    assert!(opened.extract_text(&[1]).unwrap().contains("page number 1"));
}

#[test]
fn a_signature_that_stops_being_valid_is_said() {
    let dir = tempfile::tempdir().unwrap();
    let plain = put(dir.path(), "s.pdf", &pdf(true));
    let ran = run(&["set", &plain, "--password", "1234"]);
    assert!(ran.exit == 0 && ran.text.contains("digitally signed"), "{}", ran.text);
    let locked = dir.path().join("s-locked.pdf");
    let ran = run(&["open", locked.to_str().unwrap(), "--password", "1234"]);
    assert!(ran.exit == 0 && ran.text.contains("digitally signed"), "{}", ran.text);
}

#[test]
fn limits_without_a_password_are_named_removed_and_replaced() {
    use lopdf::{EncryptionState, EncryptionVersion, Permissions};
    let dir = tempfile::tempdir().unwrap();
    let mut doc = Document::load_mem(&pdf(false)).unwrap();
    doc.trailer
        .set("ID", vec![Object::string_literal("one"), Object::string_literal("one")]);
    let state = EncryptionState::try_from(EncryptionVersion::V2 {
        document: &doc,
        owner_password: "owner only",
        user_password: "",
        key_length: 128,
        permissions: Permissions::PRINTABLE,
    })
    .unwrap();
    doc.encrypt(&state).unwrap();
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    let file = put(dir.path(), "a.pdf", &bytes);
    let seen = data(&run(&["check", &file, "--json"]));
    assert_eq!(
        (&seen["files"][0]["locked"], &seen["files"][0]["limited"]),
        (&false.into(), &true.into())
    );
    assert_eq!(run(&["open", &file]).exit, 0);
    assert!(
        !Document::load(dir.path().join("a-unlocked.pdf"))
            .unwrap()
            .was_encrypted()
    );
    let ran = run(&["set", &file, "--password", "1234"]);
    assert!(ran.exit == 0 && ran.text.contains("limits"), "{}", ran.text);
    let seen = data(&run(&[
        "check",
        dir.path().join("a-locked.pdf").to_str().unwrap(),
        "--json",
    ]));
    assert_eq!(seen["files"][0]["locked"], true);
}

#[test]
fn each_file_of_a_batch_has_its_own_result() {
    let dir = tempfile::tempdir().unwrap();
    let good = put(dir.path(), "a.xlsx", &package(&["xl/workbook.xml"]));
    let other = put(dir.path(), "b.txt", b"just text");
    let broken = put(dir.path(), "c.pdf", b"%PDF-1.7 cut off");
    let ran = run(&["set", &other, &good, &broken, "--password", "1234", "--json"]);
    assert_eq!(ran.exit, 2);
    let rows = data(&ran);
    assert_eq!(rows["ok"], false);
    let ok: Vec<bool> = rows["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["ok"].as_bool().unwrap())
        .collect();
    assert_eq!(ok, [false, true, false]);
    assert_eq!(names(dir.path()), ["a-locked.xlsx", "a.xlsx", "b.txt", "c.pdf"]);
    assert_eq!(run(&["open", &good, "--password", "1234"]).exit, 1);
    assert_eq!(run(&["check", dir.path().join("absent.pdf").to_str().unwrap()]).exit, 2);
}

/// Letters of the Korean alphabet, composed or not.
fn korean(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c, '\u{1100}'..='\u{11ff}' | '\u{3130}'..='\u{318f}' | '\u{ac00}'..='\u{d7a3}'))
}

#[test]
fn both_languages_give_the_same_data_and_their_own_words() {
    let dir = tempfile::tempdir().unwrap();
    let mut rows = Vec::new();
    for lang in ["en", "ko"] {
        let own = dir.path().join(lang);
        std::fs::create_dir(&own).unwrap();
        let file = put(&own, "a.pdf", &pdf(true));
        let other = put(&own, "b.txt", b"just text");
        assert_eq!(run(&["--lang", lang, "set", &file, "--password", "1234"]).exit, 0);
        let locked = own.join(if lang == "ko" { "a_암호.pdf" } else { "a-locked.pdf" });
        let locked = locked.to_str().unwrap();
        let args = [
            "open",
            locked,
            &other,
            &file,
            "--password",
            "no",
            "--json",
            "--lang",
            lang,
        ];
        let ran = run(&args);
        let mut seen = data(&ran);
        for row in seen["files"].as_array_mut().unwrap() {
            assert_eq!(korean(row["message"].as_str().unwrap()), lang == "ko", "{row}");
            row["message"].take();
            row["file"].take();
        }
        rows.push((ran.exit, seen));
        let ran = run(&["open", locked, "--password", "1234", "--lang", lang]);
        assert_eq!((ran.exit, korean(&ran.text)), (0, lang == "ko"), "{}", ran.text);
        let opened = if lang == "ko" {
            "a_암호_암호해제.pdf"
        } else {
            "a-locked-unlocked.pdf"
        };
        assert!(own.join(opened).is_file());
    }
    assert_eq!(rows[0], rows[1]);
}

#[test]
fn the_language_comes_from_the_option_then_the_variable_and_must_be_known() {
    // Not a missing file: Windows gives that reason in its own language.
    let dir = tempfile::tempdir().unwrap();
    let note = put(dir.path(), "note.txt", b"just text");
    let note = note.as_str();
    for (lang, args, is_korean) in [
        (None, &["--help"][..], false),
        (Some("ko"), &["--help"], true),
        (Some("ko"), &["open", "--help"], true),
        (Some("ko"), &["--lang", "en", "--help"], false),
        (Some("en"), &["check", "--lang=ko", "--help"], true),
        (Some("ko"), &["--lang", "en", "check", note], false),
        (Some("en"), &["check", note, "--lang", "ko"], true),
        (Some(""), &["check", note], false),
        (Some("fr"), &["check", note, "--lang", "ko"], true),
        // The value of another option is no choice of a language.
        (None, &["open", note, "--password", "--lang=ko"], false),
        (None, &["open", note, "--password", "--lang", "--out", "ko"], false),
    ] {
        let ran = spoken(lang, args, "");
        assert_eq!(korean(&ran.text), is_korean, "{lang:?} {args:?}: {}", ran.text);
    }
    for (lang, args) in [
        (Some("fr"), &["check", note][..]),
        (None, &["check", note, "--lang", "fr"]),
        (Some("ko"), &["--lang", "korean", "check", note]),
    ] {
        let ran = spoken(lang, args, "");
        assert!(
            ran.exit == 2 && ran.text.to_uppercase().contains("LANG"),
            "{}",
            ran.text
        );
    }
}

#[test]
fn a_folder_and_a_name_with_spaces_and_korean_letters() {
    let dir = tempfile::tempdir().unwrap();
    let own = dir.path().join("새 폴더 (1)");
    std::fs::create_dir(&own).unwrap();
    let file = put(&own, "견적서 최종 1.xlsx", &package(&["xl/workbook.xml"]));
    assert_eq!(run(&["set", &file, "--password", "봄 2026"]).exit, 0);
    let locked = own.join("견적서 최종 1-locked.xlsx");
    let ran = fed(
        &["open", locked.to_str().unwrap(), "--password-file", "-"],
        "봄 2026\r\n",
    );
    assert_eq!(ran.exit, 0, "{}", ran.text);
    let opened = std::fs::read(own.join("견적서 최종 1-locked-unlocked.xlsx")).unwrap();
    assert_eq!(opened, std::fs::read(&file).unwrap());
}

#[test]
fn a_source_that_may_not_be_changed_is_no_obstacle() {
    let dir = tempfile::tempdir().unwrap();
    let file = put(dir.path(), "a.xlsx", &package(&["xl/workbook.xml"]));
    let mut mode = std::fs::metadata(&file).unwrap().permissions();
    mode.set_readonly(true);
    std::fs::set_permissions(&file, mode).unwrap();
    assert_eq!(run(&["set", &file, "--password", "1234"]).exit, 0);
    assert_eq!(names(dir.path()), ["a-locked.xlsx", "a.xlsx"]);
    // Windows does not remove a folder with a read-only file in it.
    #[cfg(windows)]
    for name in names(dir.path()) {
        let path = dir.path().join(name);
        let mut mode = std::fs::metadata(&path).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        mode.set_readonly(false);
        std::fs::set_permissions(path, mode).unwrap();
    }
}

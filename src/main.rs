//! docpass: is a PDF or Office file locked, open it with a known password into a new file, or lock it into a new file.
//! The source is only read. Exit 0 done, 1 wrong password or refused, 2 cannot read.

mod agile;
mod office;
mod old;
mod pdf;
mod place;
mod text;

use clap::{Args, CommandFactory as _, FromArgMatches as _, Parser, Subcommand, ValueEnum as _};
use serde_json::{Value, json};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use text::Lang;
use unicode_normalization::UnicodeNormalization as _;

// The help texts are in text.rs; `command` puts them in.
#[derive(Parser)]
#[command(name = "docpass", version)]
struct Cli {
    #[arg(long, global = true)]
    json: bool,
    #[arg(long, global = true)]
    lang: Option<Lang>,
    #[command(subcommand)]
    job: Job,
}

#[derive(Subcommand)]
enum Job {
    Check {
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
    Open {
        #[arg(required = true)]
        files: Vec<PathBuf>,
        #[command(flatten)]
        passwords: Passwords,
        #[command(flatten)]
        to: To,
        #[arg(long, conflicts_with = "out")]
        in_place_copy: bool,
    },
    Set {
        #[arg(required = true)]
        files: Vec<PathBuf>,
        #[command(flatten)]
        passwords: Passwords,
        #[command(flatten)]
        to: To,
    },
}

#[derive(Args)]
struct Passwords {
    #[arg(long = "password", value_name = "P", allow_hyphen_values = true)]
    typed: Vec<String>,
    #[arg(long = "password-file", value_name = "F")]
    file: Option<PathBuf>,
}

#[derive(Args)]
struct To {
    #[arg(long, value_name = "DIR")]
    out: Option<PathBuf>,
}

const LANG: &str = "DOCPASS_LANG";

/// The language is needed before the arguments are read, for the help and for what is wrong with them. Err holds a value that
/// is no language.
fn language() -> Result<Lang, String> {
    let mut given = std::env::var_os(LANG).filter(|v| !v.is_empty());
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_string_lossy().as_ref() {
            "--" => break,
            "--lang" => given = args.next(),
            "--password" | "--password-file" | "--out" => drop(args.next()),
            other => given = other.strip_prefix("--lang=").map(Into::into).or(given),
        }
    }
    given.map_or(Ok(Lang::En), |given| {
        let given = given.to_string_lossy().into_owned();
        Lang::from_str(&given, false).map_err(|_| given)
    })
}

fn command() -> clap::Command {
    let passwords = |c: clap::Command| {
        c.mut_arg("typed", |a| a.help(text::help_password()))
            .mut_arg("file", |a| a.help(text::help_password_file()))
            .mut_arg("out", |a| a.help(text::help_out()))
    };
    Cli::command()
        .about(text::about())
        .mut_arg("json", |a| a.help(text::help_json()))
        .mut_arg("lang", |a| a.help(text::help_lang()))
        .mut_subcommand("check", |c| c.about(text::help_check()))
        .mut_subcommand("open", |c| {
            passwords(c.about(text::help_open())).mut_arg("in_place_copy", |a| a.help(text::help_beside()))
        })
        .mut_subcommand("set", |c| passwords(c.about(text::help_set())))
}

/// Why a file was not done. The text is for a person and never holds a password.
#[derive(Debug, PartialEq)]
pub enum Halt {
    WrongPassword,
    Refused(String),
    Unreadable(String),
}

impl Halt {
    fn exit(&self) -> u8 {
        match self {
            Self::Unreadable(_) => 2,
            _ => 1,
        }
    }
    fn reason(&self) -> &'static str {
        match self {
            Self::WrongPassword => "wrong_password",
            Self::Refused(_) => "refused",
            Self::Unreadable(_) => "unreadable",
        }
    }
    fn text(&self) -> String {
        match self {
            Self::WrongPassword => text::wrong_password(),
            Self::Refused(why) | Self::Unreadable(why) => why.clone(),
        }
    }
}

pub fn unreadable(why: impl std::fmt::Display) -> Halt {
    Halt::Unreadable(text::unreadable(why))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    /// Opens without a password.
    Free,
    /// Opens without a password, but is encrypted to limit printing or editing.
    Limited,
    /// Asks for a password.
    Locked,
}

pub struct Found {
    pub kind: &'static str,
    pub state: State,
    /// None while a locked file hides it.
    pub signed: Option<bool>,
}

/// What the bytes say the file is; its name only tells the Office kind of a locked package.
fn look(path: &Path, bytes: &[u8]) -> Result<Found, Halt> {
    if bytes[..bytes.len().min(1024)].windows(5).any(|w| w == b"%PDF-") {
        return pdf::look(bytes);
    }
    if bytes.starts_with(b"PK") {
        return office::kind(bytes).map(|kind| Found {
            kind,
            state: State::Free,
            signed: None,
        });
    }
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        let old = old::look(bytes)?;
        return match old {
            Some(found) => Ok(found),
            None => office::look(path, bytes),
        };
    }
    Err(Halt::Unreadable(text::not_a_document()))
}

struct Opened {
    bytes: Vec<u8>,
    kind: &'static str,
    /// Which given password opened it, from 1; None when no password was needed.
    position: Option<usize>,
    signed: bool,
}

fn open(path: &Path, bytes: &[u8], passwords: &[String]) -> Result<Opened, Halt> {
    let found = look(path, bytes)?;
    if found.state == State::Free {
        return Err(Halt::Refused(text::already_free()));
    }
    let unlock = |password: &str| -> Result<Vec<u8>, Halt> {
        match found.kind {
            "pdf" => pdf::unlock(bytes, password),
            "xls" | "doc" => old::unlock(bytes, password),
            _ => office::unlock(bytes, password),
        }
    };
    let done = |bytes: Vec<u8>, position| -> Result<Opened, Halt> {
        let kind = match found.kind {
            "pdf" | "xls" | "doc" => found.kind,
            _ => office::kind(&bytes)?,
        };
        let signed = kind == "pdf" && pdf::look(&bytes)?.signed == Some(true);
        Ok(Opened {
            bytes,
            kind,
            position,
            signed,
        })
    };
    if found.state == State::Limited {
        let password = if found.kind == "pdf" { "" } else { office::NO_QUESTION };
        return done(unlock(password)?, None);
    }
    if passwords.is_empty() {
        return Err(Halt::Refused(text::password_needed()));
    }
    for (at, password) in passwords.iter().enumerate() {
        // The same Hangul can be typed in two byte forms.
        let composed: String = password.nfc().collect();
        for form in [
            Some(password.as_str()),
            (composed != *password).then_some(composed.as_str()),
        ]
        .into_iter()
        .flatten()
        {
            match unlock(form) {
                Err(Halt::WrongPassword) => {}
                Err(other) => return Err(other),
                Ok(plain) => return done(plain, Some(at + 1)),
            }
        }
    }
    Err(Halt::WrongPassword)
}

fn set(path: &Path, bytes: &[u8], password: &str) -> Result<(Vec<u8>, Found), Halt> {
    let mut found = look(path, bytes)?;
    if found.state == State::Locked {
        return Err(Halt::Refused(text::already_locked()));
    }
    // Limits on printing or editing are an encryption too, and a file can have only one.
    let free;
    let bytes = if found.state == State::Limited {
        let opened = open(path, bytes, &[])?;
        found.kind = opened.kind;
        free = opened.bytes;
        &free
    } else {
        bytes
    };
    let locked = match found.kind {
        "pdf" => pdf::lock(bytes, password)?,
        "xls" | "doc" => return Err(Halt::Refused(text::old_format())),
        _ => office::lock(bytes, password)?,
    };
    Ok((locked, found))
}

impl Passwords {
    fn read(&self) -> Result<Vec<String>, Halt> {
        let mut all = self.typed.clone();
        if let Some(file) = &self.file {
            let mut bytes = Vec::new();
            if file.as_os_str() == "-" {
                std::io::stdin().read_to_end(&mut bytes)
            } else {
                std::fs::File::open(file).and_then(|mut f| f.read_to_end(&mut bytes))
            }
            .map_err(|e| Halt::Unreadable(text::password_file(e)))?;
            let text = String::from_utf8(bytes).map_err(|_| Halt::Unreadable(text::password_file_utf8()))?;
            let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
            all.extend(text.lines().filter(|line| !line.is_empty()).map(str::to_owned));
        }
        Ok(all)
    }
}

/// One password to lock with, within what Office and PDF readers accept.
fn one(passwords: Vec<String>) -> Result<String, Halt> {
    let [password] = <[String; 1]>::try_from(passwords).map_err(|all| Halt::Refused(text::one_password(all.len())))?;
    let password: String = password.nfc().collect();
    if password.is_empty() || password.len() > 127 || password.chars().any(char::is_control) {
        return Err(Halt::Refused(text::password_shape()));
    }
    Ok(password)
}

fn name(kind: &str) -> String {
    match kind {
        "pdf" => "PDF".into(),
        "xlsx" | "xlsm" => text::kind_excel(),
        "docx" => text::kind_word(),
        "pptx" => text::kind_powerpoint(),
        "xls" => text::kind_old_excel(),
        "doc" => text::kind_old_word(),
        _ => text::kind_office(),
    }
}

fn run(job: &Job, path: &Path, passwords: &[String]) -> Result<(Value, String), Halt> {
    let bytes = std::fs::read(path).map_err(|e| Halt::Unreadable(text::not_there(e)))?;
    match job {
        Job::Check { .. } => {
            let found = look(path, &bytes)?;
            let state = match found.state {
                State::Free => text::is_free(),
                State::Limited => text::is_limited(),
                State::Locked => text::is_locked(),
            };
            let sign = if found.signed == Some(true) {
                text::is_signed()
            } else {
                String::new()
            };
            Ok((
                json!({"kind": found.kind, "locked": found.state == State::Locked, "limited": found.state == State::Limited, "signed": found.signed}),
                format!("{}, {state}{sign}", name(found.kind)),
            ))
        }
        Job::Open { to, .. } => {
            let target = place::target(path, to.out.as_deref(), &text::word_unlocked())?;
            let opened = open(path, &bytes, passwords)?;
            place::put(path, &target, &opened.bytes)?;
            let mut text = match opened.position {
                Some(at) if passwords.len() > 1 => text::opened_with(at),
                Some(_) => text::opened(),
                None => text::opened_limits(),
            };
            text += &format!(" → {}", target.display());
            if opened.signed {
                text += &format!("\n  {}", text::signature_gone());
            }
            Ok((
                json!({"kind": opened.kind, "output": target, "password_position": opened.position, "signature_invalid": opened.signed}),
                text,
            ))
        }
        Job::Set { to, .. } => {
            let target = place::target(path, to.out.as_deref(), &text::word_locked())?;
            let (locked, found) = set(path, &bytes, &passwords[0])?;
            place::put(path, &target, &locked)?;
            let mut text = format!("{} → {}", text::locked(), target.display());
            let limits = found.state == State::Limited;
            if limits {
                text += &format!("\n  {}", text::limits_gone());
            }
            let signed = found.signed == Some(true);
            if signed {
                text += &format!("\n  {}", text::signature_gone());
            }
            Ok((
                json!({"kind": found.kind, "output": target, "signature_invalid": signed, "limits_removed": limits}),
                text,
            ))
        }
    }
}

fn main() -> std::process::ExitCode {
    pdf::listen();
    let language = language();
    text::choose(*language.as_ref().unwrap_or(&Lang::En));
    let cli = Cli::from_arg_matches(&command().get_matches()).unwrap_or_else(|e| e.exit());
    // A wrong --lang has ended the program above, so this is about the variable.
    if let Err(given) = language {
        command()
            .error(clap::error::ErrorKind::InvalidValue, text::unknown_language(given))
            .exit();
    }
    let (files, passwords) = match &cli.job {
        Job::Check { files } => (files, Ok(Vec::new())),
        Job::Open { files, passwords, .. } => (files, passwords.read()),
        Job::Set { files, passwords, .. } => (files, passwords.read().and_then(one).map(|p| vec![p])),
    };
    let mut exit = 0;
    let mut rows = Vec::new();
    match passwords {
        Err(halt) => {
            exit = halt.exit();
            if cli.json {
                println!(
                    "{}",
                    json!({"ok": false, "error": halt.reason(), "message": halt.text(), "files": []})
                );
            } else {
                eprintln!("{}", halt.text());
            }
            return exit.into();
        }
        Ok(passwords) => {
            for path in files {
                match run(&cli.job, path, &passwords) {
                    Ok((mut row, text)) => {
                        row["file"] = json!(path);
                        row["ok"] = json!(true);
                        rows.push(row);
                        if !cli.json {
                            println!("{}: {text}", path.display());
                        }
                    }
                    Err(halt) => {
                        exit = exit.max(halt.exit());
                        rows.push(json!({"file": path, "ok": false, "error": halt.reason(), "message": halt.text()}));
                        if !cli.json {
                            eprintln!("{}: {}", path.display(), halt.text());
                        }
                    }
                }
            }
        }
    }
    if cli.json {
        println!("{}", json!({"ok": exit == 0, "files": rows}));
    }
    exit.into()
}

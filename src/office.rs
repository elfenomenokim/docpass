//! xlsx, xlsm, docx and pptx: the whole package is encrypted, so the opened bytes are the package itself.
use crate::agile::Agile;
use crate::{Found, Halt, State, text, unreadable};
use std::io::{Cursor, Read as _, Write as _};
use std::path::Path;

/// Office locks a file with this password when nobody should be asked for one (MS-OFFCRYPTO 2.4.2.3).
pub const NO_QUESTION: &str = "VelvetSweatshop";

/// The Office kind of an unlocked package.
pub fn kind(package: &[u8]) -> Result<&'static str, Halt> {
    let zip = zip::ZipArchive::new(Cursor::new(package)).map_err(unreadable)?;
    let has = |part: &str| zip.index_for_name(part).is_some();
    if has("xl/workbook.xml") || has("xl/workbook.bin") {
        Ok(if has("xl/vbaProject.bin") { "xlsm" } else { "xlsx" })
    } else if has("word/document.xml") {
        Ok("docx")
    } else if has("ppt/presentation.xml") {
        Ok("pptx")
    } else {
        Err(Halt::Unreadable(text::not_office()))
    }
}

/// A locked package; the caller has seen that it is an OLE file and no old .xls or .doc.
pub fn look(path: &Path, bytes: &[u8]) -> Result<Found, Halt> {
    let ole = cfb::CompoundFile::open(Cursor::new(bytes)).map_err(unreadable)?;
    if !ole.is_stream("/EncryptionInfo") || !ole.is_stream("/EncryptedPackage") {
        return Err(Halt::Unreadable(text::not_supported()));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_lowercase();
    let kind = ["xlsx", "xlsm", "docx", "pptx"]
        .into_iter()
        .find(|k| *k == ext)
        .unwrap_or("office");
    let state = if unlock(bytes, NO_QUESTION).is_ok() {
        State::Limited
    } else {
        State::Locked
    };
    Ok(Found {
        kind,
        state,
        signed: None,
    })
}

pub fn unlock(bytes: &[u8], password: &str) -> Result<Vec<u8>, Halt> {
    let mut ole = cfb::CompoundFile::open(Cursor::new(bytes)).map_err(unreadable)?;
    let mut read = |name: &str| -> Result<Vec<u8>, Halt> {
        let mut all = Vec::new();
        ole.open_stream(name)
            .and_then(|mut s| s.read_to_end(&mut all))
            .map_err(unreadable)?;
        Ok(all)
    };
    if let Some(agile) = Agile::read(&read("/EncryptionInfo")?)? {
        let plain = agile.open(password, &read("/EncryptedPackage")?)?;
        // The password was right, so anything but a package is damage.
        return kind(&plain).map(|_| plain);
    }
    // Office 2007 (AES-128). A wrong password gives noise of the right length, never a package.
    match office_crypto::decrypt_from_bytes(bytes.to_vec(), password) {
        Ok(plain) if plain.starts_with(b"PK") && kind(&plain).is_ok() => Ok(plain),
        Ok(_) => Err(Halt::WrongPassword),
        Err(e) => Err(unreadable(e)),
    }
}

/// Agile encryption (AES-256, SHA-512), as Excel, Word and PowerPoint write it.
pub fn lock(package: &[u8], password: &str) -> Result<Vec<u8>, Halt> {
    let failed = |e: std::io::Error| Halt::Refused(text::lock_failed(e));
    let mut target = Cursor::new(Vec::new());
    let mut writer =
        ms_offcrypto_writer::Ecma376AgileWriter::create(&mut rand::rng(), password, &mut target).map_err(failed)?;
    writer
        .write_all(package)
        .and_then(|()| writer.finalize())
        .map_err(failed)?;
    let locked = target.into_inner();
    if unlock(&locked, password)? != package {
        return Err(Halt::Refused(text::locked_differs()));
    }
    Ok(locked)
}

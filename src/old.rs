//! Old .xls and .doc (MS-XLS 2.2.10, MS-DOC 2.2.6): only the text streams are encrypted with RC4, in place.
use crate::office::NO_QUESTION;
use crate::{Found, Halt, State, text, unreadable};
use md5::Md5;
use sha1::{Digest as _, Sha1};
use std::io::{Cursor, Read as _, Seek as _, Write as _};

type Ole<T> = cfb::CompoundFile<Cursor<T>>;

fn stream<T: AsRef<[u8]>>(ole: &mut Ole<T>, name: &str) -> Result<Vec<u8>, Halt> {
    let mut bytes = Vec::new();
    ole.open_stream(name)
        .and_then(|mut s| s.read_to_end(&mut bytes))
        .map_err(unreadable)?;
    Ok(bytes)
}

fn word(bytes: &[u8], at: usize) -> Result<usize, Halt> {
    match bytes.get(at..at + 2) {
        Some(b) => Ok(usize::from(b[0]) | usize::from(b[1]) << 8),
        None => Err(unreadable(text::why_cut())),
    }
}

fn part<const N: usize>(bytes: &[u8], at: usize) -> Result<[u8; N], Halt> {
    bytes
        .get(at..at + N)
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| unreadable(text::why_cut()))
}

fn long(bytes: &[u8], at: usize) -> Result<usize, Halt> {
    Ok(u32::from_le_bytes(part(bytes, at)?) as usize)
}

fn rc4(key: &[u8], data: &mut [u8]) {
    let mut s: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut j = 0u8;
    for i in 0..256 {
        j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
        s.swap(i, j.into());
    }
    let (mut i, mut j) = (0u8, 0u8);
    for byte in data {
        i = i.wrapping_add(1);
        j = j.wrapping_add(s[usize::from(i)]);
        s.swap(i.into(), j.into());
        *byte ^= s[usize::from(s[usize::from(i)].wrapping_add(s[usize::from(j)]))];
    }
}

/// The two RC4 schemes of Office 97 and Office 2002; the key of each block comes from the password's hash.
enum Lock {
    Rc4 {
        salt: [u8; 16],
        check: [u8; 16],
        hash: [u8; 16],
    },
    CryptoApi {
        salt: [u8; 16],
        check: [u8; 16],
        hash: [u8; 20],
        key: usize,
    },
}

impl Lock {
    fn read(head: &[u8]) -> Result<Self, Halt> {
        match (word(head, 0)?, word(head, 2)?) {
            (1, 1) => Ok(Self::Rc4 {
                salt: part(head, 4)?,
                check: part(head, 20)?,
                hash: part(head, 36)?,
            }),
            (2..=4, 2) => {
                let size = long(head, 8)?;
                let bits = match long(head, 12 + 16)? {
                    0 => 40,
                    bits => bits,
                };
                let at = 12 + size;
                if !(40..=128).contains(&bits) || size > 4096 {
                    return Err(unreadable(text::why_scheme()));
                }
                Ok(Self::CryptoApi {
                    salt: part(head, at + 4)?,
                    check: part(head, at + 20)?,
                    hash: part(head, at + 40)?,
                    key: bits / 8,
                })
            }
            _ => Err(unreadable(text::why_scheme())),
        }
    }

    fn secret(&self, password: &str) -> Vec<u8> {
        let text: Vec<u8> = password.encode_utf16().flat_map(u16::to_le_bytes).collect();
        match self {
            Self::Rc4 { salt, .. } => {
                let first = Md5::digest(&text);
                let mut all = Md5::new();
                for _ in 0..16 {
                    all.update(&first[..5]);
                    all.update(salt);
                }
                all.finalize()[..5].to_vec()
            }
            Self::CryptoApi { salt, .. } => Sha1::new().chain_update(salt).chain_update(text).finalize().to_vec(),
        }
    }

    fn block(&self, secret: &[u8], n: u32) -> Vec<u8> {
        match self {
            Self::Rc4 { .. } => Md5::new()
                .chain_update(secret)
                .chain_update(n.to_le_bytes())
                .finalize()
                .to_vec(),
            Self::CryptoApi { key, .. } => {
                let hash = Sha1::new()
                    .chain_update(secret)
                    .chain_update(n.to_le_bytes())
                    .finalize();
                let mut short = hash[..*key].to_vec();
                if *key == 5 {
                    short.resize(16, 0);
                }
                short
            }
        }
    }

    /// The password's secret, when it is the right password.
    fn try_password(&self, password: &str) -> Result<Vec<u8>, Halt> {
        let secret = self.secret(password);
        let key = self.block(&secret, 0);
        let right = match self {
            Self::Rc4 { check, hash, .. } => {
                let mut both = [&check[..], hash].concat();
                rc4(&key, &mut both);
                Md5::digest(&both[..16])[..] == both[16..]
            }
            Self::CryptoApi { check, hash, .. } => {
                let mut both = [&check[..], hash].concat();
                rc4(&key, &mut both);
                Sha1::digest(&both[..16])[..] == both[16..]
            }
        };
        if right { Ok(secret) } else { Err(Halt::WrongPassword) }
    }

    /// Decrypts a whole stream; the caller puts back what was never encrypted.
    fn open(&self, secret: &[u8], data: &mut [u8], block: usize) {
        for (n, part) in data.chunks_mut(block).enumerate() {
            rc4(&self.block(secret, n as u32), part);
        }
    }
}

const FILE_PASS: usize = 0x2F;

/// Records of a workbook stream: number, start of the body, length.
fn records(book: &[u8]) -> Vec<(usize, usize, usize)> {
    let mut all = Vec::new();
    let mut at = 0;
    while let (Ok(kind), Ok(size)) = (word(book, at), word(book, at + 2)) {
        if at + 4 + size > book.len() {
            break;
        }
        all.push((kind, at + 4, size));
        at += 4 + size;
    }
    all
}

/// How a workbook stream is locked: None when it is not.
fn book_lock(book: &[u8]) -> Result<Option<Lock>, Halt> {
    let Some((_, at, size)) = records(book).into_iter().find(|r| r.0 == FILE_PASS) else {
        return Ok(None);
    };
    let head = &book[at..at + size];
    match word(head, 0)? {
        1 => Lock::read(&head[2..]).map(Some),
        _ => Err(unreadable(text::why_xor_excel())),
    }
}

fn open_book(lock: &Lock, secret: &[u8], book: &mut [u8]) {
    let source = book.to_vec();
    lock.open(secret, book, 1024);
    let mut end = 0;
    for (kind, at, size) in records(&source) {
        let plain = match kind {
            // BOF, UsrExcl, FileLock, InterfaceHdr, RRDInfo, RRDHead and FilePass itself are never encrypted.
            0x809 | 0x194 | 0x195 | 0xE1 | 0x196 | 0x138 | FILE_PASS => size,
            0x85 => size.min(4), // a sheet's position in the stream
            _ => 0,
        };
        book[at - 4..at + plain].copy_from_slice(&source[at - 4..at + plain]);
        if kind == FILE_PASS {
            // Blanked, not cut out: the positions in the stream stay right.
            book[at - 4..at - 2].fill(0);
            book[at..at + size].fill(0);
        }
        end = at + size;
    }
    book[end..].copy_from_slice(&source[end..]);
}

const BOOK: &str = "/Workbook";
const TEXT: &str = "/WordDocument";
/// The start of a Word stream that is never encrypted (FibBase and the rest up to 68 bytes).
const FIB: usize = 68;

fn table(text: &[u8]) -> Result<&'static str, Halt> {
    Ok(if word(text, 10)? & 0x0200 != 0 {
        "/1Table"
    } else {
        "/0Table"
    })
}

fn text_lock<T: AsRef<[u8]>>(ole: &mut Ole<T>, text: &[u8]) -> Result<Option<Lock>, Halt>
where
    Cursor<T>: std::io::Read + std::io::Seek,
{
    let flags = word(text, 10)?;
    if flags & 0x0100 == 0 {
        return Ok(None);
    }
    if flags & 0x8000 != 0 {
        return Err(unreadable(text::why_xor_word()));
    }
    let name = table(text)?;
    Lock::read(&stream(ole, name)?).map(Some)
}

/// None when the OLE file is no .xls or .doc.
pub fn look(bytes: &[u8]) -> Result<Option<Found>, Halt> {
    let mut ole = cfb::CompoundFile::open(Cursor::new(bytes)).map_err(unreadable)?;
    let (kind, lock) = if ole.is_stream(BOOK) {
        let book = stream(&mut ole, BOOK)?;
        ("xls", book_lock(&book)?)
    } else if ole.is_stream(TEXT) {
        let text = stream(&mut ole, TEXT)?;
        ("doc", text_lock(&mut ole, &text)?)
    } else {
        return Ok(None);
    };
    let state = match lock {
        None => State::Free,
        Some(lock) if lock.try_password(NO_QUESTION).is_ok() => State::Limited,
        Some(_) => State::Locked,
    };
    Ok(Some(Found {
        kind,
        state,
        signed: None,
    }))
}

pub fn unlock(bytes: &[u8], password: &str) -> Result<Vec<u8>, Halt> {
    let mut ole = cfb::CompoundFile::open(Cursor::new(bytes.to_vec())).map_err(unreadable)?;
    let mut opened: Vec<(&str, Vec<u8>)> = Vec::new();
    if ole.is_stream(BOOK) {
        if ole.is_storage("/_SX_DB_CUR") {
            // Pivot caches are encrypted on their own; opening only the sheets would leave a broken file.
            return Err(unreadable(text::why_pivot()));
        }
        let mut book = stream(&mut ole, BOOK)?;
        let lock = book_lock(&book)?.ok_or_else(|| unreadable(text::why_no_lock()))?;
        open_book(&lock, &lock.try_password(password)?, &mut book);
        opened.push((BOOK, book));
    } else {
        let source = stream(&mut ole, TEXT)?;
        let lock = text_lock(&mut ole, &source)?.ok_or_else(|| unreadable(text::why_no_lock()))?;
        let secret = lock.try_password(password)?;
        let mut text = source.clone();
        lock.open(&secret, &mut text, 512);
        if text.len() < 18 {
            return Err(unreadable(text::why_cut()));
        }
        let fib = FIB.min(text.len());
        text[..fib].copy_from_slice(&source[..fib]);
        text[11] &= !0x81; // fEncrypted, fObfuscated
        text[14..18].fill(0); // lKey: the size of the encryption header
        opened.push((TEXT, text));
        for name in [table(&source)?, "/Data"] {
            if ole.is_stream(name) {
                let mut data = stream(&mut ole, name)?;
                lock.open(&secret, &mut data, 512);
                opened.push((name, data));
            }
        }
    }
    for (name, data) in &opened {
        ole.open_stream(name)
            .and_then(|mut s| s.rewind().and_then(|()| s.write_all(data)).and_then(|()| s.flush()))
            .map_err(unreadable)?;
    }
    ole.flush().map_err(unreadable)?;
    let done = ole.into_inner().into_inner();
    match look(&done)? {
        Some(found) if found.state == State::Free => Ok(done),
        _ => Err(unreadable(text::why_still_locked())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(kind: u16, body: &[u8]) -> Vec<u8> {
        [&kind.to_le_bytes(), &(body.len() as u16).to_le_bytes(), body].concat()
    }

    /// The header of a lock, made with the same steps a reader takes.
    fn head(lock: &mut Lock, password: &str) -> Vec<u8> {
        let secret = lock.secret(password);
        let key = lock.block(&secret, 0);
        let mut both = vec![7u8; 16];
        match lock {
            Lock::Rc4 { salt, check, hash } => {
                both.extend(Md5::digest([7u8; 16]));
                rc4(&key, &mut both);
                check.copy_from_slice(&both[..16]);
                hash.copy_from_slice(&both[16..]);
                [&[1, 0, 1, 0][..], &salt[..], &both].concat()
            }
            Lock::CryptoApi {
                salt,
                check,
                hash,
                key: size,
            } => {
                both.extend(Sha1::digest([7u8; 16]));
                rc4(&key, &mut both);
                check.copy_from_slice(&both[..16]);
                hash.copy_from_slice(&both[16..]);
                let mut all = vec![2, 0, 2, 0, 4, 0, 0, 0, 32, 0, 0, 0];
                all.extend([0; 16]);
                all.extend((*size as u32 * 8).to_le_bytes());
                all.extend([0; 12]);
                all.extend(16u32.to_le_bytes());
                all.extend(&salt[..]);
                all.extend(&both[..16]);
                all.extend(20u32.to_le_bytes());
                all.extend(&both[16..]);
                all
            }
        }
    }

    fn name(lock: &Lock) -> String {
        match lock {
            Lock::Rc4 { .. } => "97".into(),
            Lock::CryptoApi { key, .. } => format!("2002-{}", key * 8),
        }
    }

    /// For other readers and for docs/bench: the same samples as files.
    fn keep(name: &str, bytes: &[u8]) {
        if let Some(dir) = std::env::var_os("DOCPASS_FIXTURES") {
            std::fs::write(std::path::Path::new(&dir).join(name), bytes).unwrap();
        }
    }

    fn locks() -> [Lock; 3] {
        let api = |key| Lock::CryptoApi {
            salt: [3; 16],
            check: [0; 16],
            hash: [0; 20],
            key,
        };
        [
            Lock::Rc4 {
                salt: [5; 16],
                check: [0; 16],
                hash: [0; 16],
            },
            api(16),
            api(5),
        ]
    }

    fn ole(streams: &[(&str, &[u8])]) -> Vec<u8> {
        let mut ole = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
        for (name, bytes) in streams {
            ole.create_stream(name).unwrap().write_all(bytes).unwrap();
        }
        ole.flush().unwrap();
        ole.into_inner().into_inner()
    }

    #[test]
    fn an_old_workbook_opens_and_its_sheet_positions_stay() {
        for mut lock in locks() {
            let mut pass = vec![1, 0];
            pass.extend(head(&mut lock, "비번1234"));
            let long: Vec<u8> = (0..3000u32).map(|n| n as u8).collect();
            let plain = [
                record(0x809, &[9; 16]),
                record(0x2F, &pass),
                record(0x85, b"\x10\x20\0\0sheet name"),
                record(0xFC, &long),
                record(0x0A, b""),
            ]
            .concat();
            // RC4 is its own inverse: encrypt with the reader, then put the FilePass record back.
            let mut locked = plain.clone();
            let secret = lock.secret("비번1234");
            open_book(&lock, &secret, &mut locked);
            locked[20..24 + pass.len()].copy_from_slice(&plain[20..24 + pass.len()]);
            assert_ne!(locked, plain);
            let file = ole(&[(BOOK, &locked), ("/Other", b"kept")]);
            keep(&format!("old-{}.xls", name(&lock)), &file);
            assert!(look(&file).unwrap().unwrap().state == State::Locked);
            assert_eq!(unlock(&file, "1234"), Err(Halt::WrongPassword));
            let opened = unlock(&file, "비번1234").unwrap();
            let mut ole = cfb::CompoundFile::open(Cursor::new(&opened[..])).unwrap();
            let mut blank = plain.clone();
            blank[20..22].fill(0);
            blank[24..24 + pass.len()].fill(0);
            assert_eq!(stream(&mut ole, BOOK).unwrap(), blank);
            assert_eq!(stream(&mut ole, "/Other").unwrap(), b"kept");
        }
    }

    #[test]
    fn an_old_document_opens_in_all_its_streams() {
        for mut lock in locks() {
            let header = head(&mut lock, "pw");
            let mut text: Vec<u8> = (0..2000u32).map(|n| n as u8).collect();
            text[10..12].copy_from_slice(&0x0200u16.to_le_bytes());
            text[14..18].fill(0);
            let (cells, data) = (vec![4u8; 1500], vec![6u8; 700]);
            let secret = lock.secret("pw");
            let close = |plain: &[u8], keep: usize| {
                let mut bytes = plain.to_vec();
                lock.open(&secret, &mut bytes, 512);
                bytes[..keep].copy_from_slice(&plain[..keep]);
                bytes
            };
            let mut locked = close(&text, FIB);
            locked[11] |= 1;
            locked[14..18].copy_from_slice(&(header.len() as u32).to_le_bytes());
            let mut table = close(&cells, 0);
            table[..header.len()].copy_from_slice(&header);
            let file = ole(&[(TEXT, &locked), ("/1Table", &table), ("/Data", &close(&data, 0))]);
            keep(&format!("old-{}.doc", name(&lock)), &file);
            assert!(look(&file).unwrap().unwrap().state == State::Locked);
            assert_eq!(unlock(&file, "no"), Err(Halt::WrongPassword));
            let opened = unlock(&file, "pw").unwrap();
            let mut ole = cfb::CompoundFile::open(Cursor::new(&opened[..])).unwrap();
            assert_eq!(stream(&mut ole, TEXT).unwrap(), text);
            assert_eq!(
                stream(&mut ole, "/1Table").unwrap()[header.len()..],
                cells[header.len()..]
            );
            assert_eq!(stream(&mut ole, "/Data").unwrap(), data);
        }
    }
}

//! PDF: every object is kept as it is and written back without or with encryption.
use crate::{Found, Halt, State, text, unreadable};
use lopdf::encryption::crypt_filters::{Aes256CryptFilter, CryptFilter};
use lopdf::xref::{XrefEntry, XrefType};
use lopdf::{
    Dictionary, Document, EncryptionState, EncryptionVersion, Error, LoadOptions, Object, ObjectId, Permissions,
    SaveOptions, StringFormat, Writer, dictionary,
};
use std::borrow::Cow;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

thread_local!(static LOST: Cell<usize> = const { Cell::new(0) });

/// lopdf goes on after an object it could not decrypt and only logs it. Here that stops the file.
struct Listener;

impl log::Log for Listener {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, record: &log::Record) {
        let text = record.args().to_string();
        if [
            "could not be fully decrypted",
            "Object stream load error",
            "Skipping encrypted object",
        ]
        .iter()
        .any(|lost| text.contains(lost))
        {
            LOST.set(LOST.get() + 1);
        }
    }
    fn flush(&self) {}
}

pub fn listen() {
    if log::set_logger(&Listener).is_ok() {
        log::set_max_level(log::LevelFilter::Warn);
    }
}

/// lopdf looks for the encryption dictionary only behind a reference, but many programs write it into the trailer itself.
/// Such a file gets an update at its end, in memory, that holds the same dictionary as an object of its own.
fn referenced(bytes: &[u8]) -> Result<Cow<'_, [u8]>, Halt> {
    let start = bytes.windows(5).position(|w| w == b"%PDF-").unwrap_or(0);
    let bytes = &bytes[start..];
    let doc = Document::load_mem(bytes).map_err(unreadable)?;
    let Ok(Object::Dictionary(dict)) = doc.trailer.get(b"Encrypt") else {
        return Ok(bytes.into());
    };
    if doc.xref_start == 0 {
        return Err(unreadable(text::why_no_index()));
    }
    let id = doc
        .reference_table
        .size
        .max(doc.reference_table.max_id() + 1)
        .max(doc.max_id + 1);
    let mut trailer = doc.trailer.clone();
    for key in LAYOUT {
        trailer.remove(key.as_bytes());
    }
    trailer.set("Encrypt", Object::Reference((id, 0)));
    trailer.set("Prev", doc.xref_start as i64);
    trailer.set("Size", i64::from(id) + 1);
    let mut all = bytes.to_vec();
    let mut add = |text: String, object: Option<&Object>| -> Result<usize, Halt> {
        let at = all.len();
        all.extend_from_slice(text.as_bytes());
        object
            .map_or(Ok(()), |o| Writer::write_object(&mut all, o))
            .map_err(unreadable)?;
        Ok(at)
    };
    let at = add(format!("\n{id} 0 obj\n"), Some(&Object::Dictionary(dict.clone())))? + 1;
    let table = add(
        format!("\nendobj\nxref\n{id} 1\n{at:010} 00000 n \ntrailer\n"),
        Some(&Object::Dictionary(trailer)),
    )?;
    add(format!("\nstartxref\n{}\n%%EOF\n", table + "\nendobj\n".len()), None)?;
    Ok(all.into())
}

fn load(bytes: &[u8], password: Option<&str>) -> Result<Document, Halt> {
    let bytes = &*referenced(bytes)?;
    LOST.set(0);
    let doc = match password {
        Some(password) => Document::load_mem_with_options(bytes, LoadOptions::with_password(password)),
        None => Document::load_mem(bytes),
    }
    .map_err(|e| match e {
        Error::InvalidPassword => Halt::WrongPassword,
        Error::UnsupportedSecurityHandler(_) => Halt::Unreadable(text::other_security()),
        e => unreadable(e),
    })?;
    if LOST.get() > 0 {
        return Err(unreadable(text::why_not_decrypted(LOST.get())));
    }
    Ok(doc)
}

fn state(doc: &Document) -> State {
    if doc.trailer.has(b"Encrypt") {
        State::Locked
    } else if doc.was_encrypted() {
        State::Limited
    } else {
        State::Free
    }
}

fn signed(doc: &Document) -> bool {
    doc.objects.values().any(|object| {
        object.as_dict().is_ok_and(|d| {
            d.has(b"ByteRange") && d.has(b"Contents")
                || d.get(b"V").and_then(Object::as_dict).is_ok_and(|v| v.has(b"ByteRange"))
        })
    })
}

pub fn look(bytes: &[u8]) -> Result<Found, Halt> {
    let doc = load(bytes, None)?;
    let state = state(&doc);
    Ok(Found {
        kind: "pdf",
        state,
        // Nothing inside a locked file can be read yet.
        signed: (state != State::Locked).then(|| signed(&doc)),
    })
}

/// What an object needs. XMP metadata is left out: HP Scan writes an empty stream with a wrong length there, no reader minds,
/// and the title and author of the file are in another place.
fn references(object: &Object, found: &mut BTreeSet<ObjectId>) {
    let mut entries = |d: &Dictionary| {
        d.iter()
            .filter(|(k, _)| *k != b"Metadata")
            .for_each(|(_, o)| references(o, found))
    };
    match object {
        Object::Reference(id) => {
            found.insert(*id);
        }
        Object::Array(all) => all.iter().for_each(|o| references(o, found)),
        Object::Dictionary(d) => entries(d),
        Object::Stream(s) => entries(&s.dict),
        _ => {}
    }
}

/// Every object that the file has and uses was read; pages exist.
fn whole(doc: &Document) -> Result<(), Halt> {
    let mut used = BTreeSet::new();
    doc.trailer
        .iter()
        .filter(|(key, _)| *key != b"Encrypt")
        .for_each(|(_, o)| references(o, &mut used));
    doc.objects.values().for_each(|o| references(o, &mut used));
    let lost = used
        .iter()
        .filter(|id| !doc.objects.contains_key(id))
        .filter(|id| doc.encryption_state.as_ref().and_then(|s| s.encrypt_object_id()) != Some(**id))
        .filter(|id| match doc.reference_table.get(id.0) {
            Some(XrefEntry::Normal { generation, .. }) => *generation == id.1,
            Some(XrefEntry::Compressed { .. }) => id.1 == 0,
            _ => false, // free or never there: the source has the same empty reference
        })
        .count();
    if lost > 0 {
        return Err(unreadable(text::why_not_read(lost)));
    }
    if doc.page_iter().next().is_none() {
        return Err(unreadable(text::why_no_pages()));
    }
    Ok(())
}

/// Trailer entries about how the old file was laid out and not about the document.
const LAYOUT: [&str; 9] = [
    "Prev",
    "XRefStm",
    "Type",
    "W",
    "Index",
    "Filter",
    "DecodeParms",
    "Length",
    "Size",
];

fn clean(doc: &mut Document) {
    for key in LAYOUT {
        doc.trailer.remove(key.as_bytes());
    }
}

/// The document's own objects as text to compare; a stream's length is known only when it is written.
fn image(doc: &Document) -> BTreeMap<ObjectId, Vec<u8>> {
    let layout = |o: &Object| {
        matches!(o.type_name(), Ok(b"ObjStm" | b"XRef")) || o.as_dict().is_ok_and(|d| d.has(b"Linearized"))
    };
    let mut all = BTreeMap::new();
    for (id, object) in doc.objects.iter().filter(|(_, o)| !layout(o)) {
        let mut text = Vec::new();
        let written = match object {
            Object::Stream(stream) => {
                let mut dict = stream.dict.clone();
                dict.remove(b"Length");
                let done = Writer::write_object(&mut text, &Object::Dictionary(dict));
                text.extend_from_slice(&stream.content);
                done
            }
            other => Writer::write_object(&mut text, other),
        };
        if written.is_ok() {
            all.insert(*id, text);
        }
    }
    all
}

fn save(doc: &mut Document, password: Option<&str>, before: &BTreeMap<ObjectId, Vec<u8>>) -> Result<Vec<u8>, Halt> {
    let root = doc.trailer.get(b"Root").ok().cloned();
    let mut bytes = Vec::new();
    // An encrypted document is written without object streams, whatever is asked here.
    let packed = matches!(doc.reference_table.cross_reference_type, XrefType::CrossReferenceStream);
    let options = SaveOptions::builder()
        .use_object_streams(packed)
        .use_xref_streams(packed)
        .build();
    doc.save_with_options(&mut bytes, options).map_err(unreadable)?;
    let again = load(&bytes, password)?;
    if again.trailer.get(b"Root").ok().cloned() != root || image(&again) != *before {
        return Err(Halt::Refused(text::new_differs()));
    }
    Ok(bytes)
}

pub fn unlock(bytes: &[u8], password: &str) -> Result<Vec<u8>, Halt> {
    let mut doc = load(bytes, Some(password))?;
    whole(&doc)?;
    clean(&mut doc);
    // The object that held the encryption is gone; counted on, it makes other programs warn about the number of objects.
    doc.max_id = doc.objects.keys().map(|id| id.0).max().unwrap_or(0);
    let before = image(&doc);
    save(&mut doc, None, &before)
}

/// AES-256 (revision 6). The same password opens the file for reading and for every change.
pub fn lock(bytes: &[u8], password: &str) -> Result<Vec<u8>, Halt> {
    let mut doc = load(bytes, None)?;
    whole(&doc)?;
    clean(&mut doc);
    // Revision 6 came after PDF 1.7: say so the way Acrobat does, unless the file already is PDF 2.
    if !doc.version.starts_with('2') {
        doc.version = "1.7".into();
        let extension = dictionary! { "BaseVersion" => "1.7", "ExtensionLevel" => 8 };
        let catalog = doc.catalog_mut().map_err(unreadable)?;
        catalog.remove(b"Version");
        match catalog.get_mut(b"Extensions").and_then(Object::as_dict_mut) {
            Ok(others) => others.set("ADBE", extension),
            Err(_) => catalog.set("Extensions", dictionary! { "ADBE" => extension }),
        }
    }
    if !doc.trailer.has(b"ID") {
        let id = Object::String(rand::random::<[u8; 16]>().to_vec(), StringFormat::Hexadecimal);
        doc.trailer.set("ID", vec![id.clone(), id]);
    }
    let before = image(&doc);
    let key = rand::random::<[u8; 32]>();
    let filter: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
    let state = EncryptionState::try_from(EncryptionVersion::V5 {
        encrypt_metadata: true,
        crypt_filters: BTreeMap::from([(b"StdCF".to_vec(), filter)]),
        file_encryption_key: &key,
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: password,
        user_password: password,
        permissions: Permissions::all(),
    })
    .and_then(|state| doc.encrypt(&state));
    state.map_err(|_| Halt::Refused(text::pdf_password_refused()))?;
    let locked = save(&mut doc, Some(password), &before)?;
    if state_of(&locked)? != State::Locked {
        return Err(Halt::Refused(text::new_not_locked()));
    }
    Ok(locked)
}

fn state_of(bytes: &[u8]) -> Result<State, Halt> {
    load(bytes, None).map(|doc| state(&doc))
}

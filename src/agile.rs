//! Agile encryption (MS-OFFCRYPTO 2.3.4.10) with every hash and key size Office writes. office-crypto reads only SHA-512 with
//! AES-256; Office 2010 wrote SHA-1 with AES-128, and such files are still in use.
use crate::{Halt, text, unreadable};
use aes::cipher::{BlockDecryptMut as _, KeyIvInit as _, block_padding::NoPadding};
use base64::Engine as _;
use quick_xml::events::{BytesStart, Event};
use sha1::{Digest as _, Sha1};
use sha2::{Sha256, Sha384, Sha512};

#[derive(Clone, Copy)]
enum Hash {
    Sha1,
    Sha256,
    Sha384,
    Sha512,
}

impl Hash {
    fn of(self, parts: &[&[u8]]) -> Vec<u8> {
        let all = parts.concat();
        match self {
            Self::Sha1 => Sha1::digest(all).to_vec(),
            Self::Sha256 => Sha256::digest(all).to_vec(),
            Self::Sha384 => Sha384::digest(all).to_vec(),
            Self::Sha512 => Sha512::digest(all).to_vec(),
        }
    }
}

/// What both the package and the password's key say about themselves.
struct Scheme {
    salt: Vec<u8>,
    hash: Hash,
    key: usize,
}

struct Values<'a>(BytesStart<'a>);

impl Values<'_> {
    fn text(&self, name: &str) -> Result<String, Halt> {
        let found = self.0.try_get_attribute(name).map_err(unreadable)?;
        let value = found.ok_or_else(|| unreadable(text::why_missing(name)))?;
        value.unescape_value().map(|v| v.into_owned()).map_err(unreadable)
    }
    fn bytes(&self, name: &str) -> Result<Vec<u8>, Halt> {
        base64::engine::general_purpose::STANDARD
            .decode(self.text(name)?)
            .map_err(unreadable)
    }
    fn scheme(&self) -> Result<Scheme, Halt> {
        let unknown = || unreadable(text::why_scheme());
        if self.text("cipherAlgorithm")? != "AES" || self.text("cipherChaining")? != "ChainingModeCBC" {
            return Err(unknown());
        }
        let hash = match self.text("hashAlgorithm")?.as_str() {
            "SHA1" | "SHA-1" => Hash::Sha1,
            "SHA256" | "SHA-256" => Hash::Sha256,
            "SHA384" | "SHA-384" => Hash::Sha384,
            "SHA512" | "SHA-512" => Hash::Sha512,
            _ => return Err(unknown()),
        };
        let key = match self.text("keyBits")?.as_str() {
            "128" => 16,
            "192" => 24,
            "256" => 32,
            _ => return Err(unknown()),
        };
        Ok(Scheme {
            salt: self.bytes("saltValue")?,
            hash,
            key,
        })
    }
}

pub struct Agile {
    package: Scheme,
    password: Scheme,
    spins: u32,
    check: Vec<u8>,
    check_hash: Vec<u8>,
    key: Vec<u8>,
}

fn fit(mut bytes: Vec<u8>, size: usize) -> Vec<u8> {
    bytes.resize(size, 0x36);
    bytes
}

fn aes(key: &[u8], iv: &[u8], data: &[u8]) -> Result<Vec<u8>, Halt> {
    let done = match key.len() {
        16 => cbc::Decryptor::<aes::Aes128>::new_from_slices(key, iv)
            .ok()
            .and_then(|c| c.decrypt_padded_vec_mut::<NoPadding>(data).ok()),
        24 => cbc::Decryptor::<aes::Aes192>::new_from_slices(key, iv)
            .ok()
            .and_then(|c| c.decrypt_padded_vec_mut::<NoPadding>(data).ok()),
        _ => cbc::Decryptor::<aes::Aes256>::new_from_slices(key, iv)
            .ok()
            .and_then(|c| c.decrypt_padded_vec_mut::<NoPadding>(data).ok()),
    };
    done.ok_or_else(|| unreadable(text::why_length()))
}

impl Agile {
    /// None when the information is of another scheme.
    pub fn read(info: &[u8]) -> Result<Option<Self>, Halt> {
        let Some(xml) = info.strip_prefix(&[4, 0, 4, 0]).and_then(|rest| rest.get(4..)) else {
            return Ok(None);
        };
        let mut reader = quick_xml::Reader::from_reader(xml);
        let (mut package, mut own) = (None, None);
        loop {
            match reader.read_event().map_err(unreadable)? {
                Event::Eof => break,
                Event::Empty(e) | Event::Start(e) => match e.local_name().as_ref() {
                    b"keyData" => package = Some(Values(e).scheme()?),
                    // Only the password's key has spins; a certificate's key has none.
                    b"encryptedKey" if e.try_get_attribute("spinCount").map_err(unreadable)?.is_some() => {
                        own = Some(Values(e.into_owned()));
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        let (Some(package), Some(own)) = (package, own) else {
            return Err(unreadable(text::why_no_lock()));
        };
        let spins = own.text("spinCount")?.parse().map_err(unreadable)?;
        if spins > 10_000_000 {
            return Err(unreadable(text::why_scheme()));
        }
        Ok(Some(Self {
            package,
            password: own.scheme()?,
            spins,
            check: own.bytes("encryptedVerifierHashInput")?,
            check_hash: own.bytes("encryptedVerifierHashValue")?,
            key: own.bytes("encryptedKeyValue")?,
        }))
    }

    pub fn open(&self, password: &str, package: &[u8]) -> Result<Vec<u8>, Halt> {
        let Scheme { salt, hash, key } = &self.password;
        let text: Vec<u8> = password.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut spun = hash.of(&[salt, &text]);
        for n in 0..self.spins {
            spun = hash.of(&[&n.to_le_bytes(), &spun]);
        }
        let part =
            |purpose: [u8; 8], data: &[u8]| aes(&fit(hash.of(&[&spun, &purpose]), *key), &fit(salt.clone(), 16), data);
        let check = part([0xFE, 0xA7, 0xD2, 0x76, 0x3B, 0x4B, 0x9E, 0x79], &self.check)?;
        let right = part([0xD7, 0xAA, 0x0F, 0x6D, 0x30, 0x61, 0x34, 0x4E], &self.check_hash)?;
        // The check is as long as the salt; the hash is filled up to whole blocks.
        let check = hash.of(&[check.get(..salt.len()).unwrap_or(&check)]);
        if !right.starts_with(&check) {
            return Err(Halt::WrongPassword);
        }
        let mut secret = part([0x14, 0x6E, 0x0B, 0xE7, 0xAB, 0xAC, 0xD0, 0xD6], &self.key)?;
        secret.truncate(self.package.key);

        let size = package.get(..8).and_then(|b| b.try_into().ok()).map(u64::from_le_bytes);
        let size = size
            .and_then(|n| usize::try_from(n).ok())
            .filter(|n| *n <= package.len() - 8);
        let size = size.ok_or_else(|| unreadable(text::why_cut()))?;
        let mut plain = Vec::with_capacity(package.len());
        for (n, piece) in package[8..].chunks(4096).enumerate() {
            let iv = self.package.hash.of(&[&self.package.salt, &(n as u32).to_le_bytes()]);
            plain.extend(aes(&secret, &fit(iv, 16), &piece[..piece.len() / 16 * 16])?);
        }
        if plain.len() < size {
            return Err(unreadable(text::why_cut()));
        }
        plain.truncate(size);
        Ok(plain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aes::cipher::BlockEncryptMut as _;

    fn close(key: &[u8], iv: &[u8], data: &[u8]) -> Vec<u8> {
        let data = [data, &vec![0; data.len().next_multiple_of(16) - data.len()]].concat();
        if key.len() == 16 {
            cbc::Encryptor::<aes::Aes128>::new_from_slices(key, iv)
                .unwrap()
                .encrypt_padded_vec_mut::<NoPadding>(&data)
        } else {
            cbc::Encryptor::<aes::Aes256>::new_from_slices(key, iv)
                .unwrap()
                .encrypt_padded_vec_mut::<NoPadding>(&data)
        }
    }

    /// Office 2010 (SHA-1, AES-128) and a mix that a real file had (SHA-1 with AES-128 for the package, SHA-512 with AES-256 for the key).
    #[test]
    fn older_hashes_and_shorter_keys_open() {
        let plain: Vec<u8> = (0..9001u32).map(|n| (n % 251) as u8).collect();
        for (own, name, bits) in [(Hash::Sha1, "SHA1", 16), (Hash::Sha512, "SHA512", 32)] {
            let (salt, secret) = ([4u8; 16], [8u8; 16]);
            let text: Vec<u8> = "암호1".encode_utf16().flat_map(u16::to_le_bytes).collect();
            let mut spun = own.of(&[&salt, &text]);
            for n in 0..50u32 {
                spun = own.of(&[&n.to_le_bytes(), &spun]);
            }
            let base = |b: Vec<u8>| base64::engine::general_purpose::STANDARD.encode(b);
            let part = |purpose: [u8; 8], data: &[u8]| base(close(&fit(own.of(&[&spun, &purpose]), bits), &salt, data));
            let info = [
                &[4, 0, 4, 0, 0x40, 0, 0, 0][..],
                format!(
                    r#"<?xml version="1.0"?><encryption xmlns:p="http://schemas.microsoft.com/office/2006/keyEncryptor/password"><keyData saltSize="16" blockSize="16" keyBits="128" cipherAlgorithm="AES" cipherChaining="ChainingModeCBC" hashAlgorithm="SHA1" saltValue="{0}"/><dataIntegrity encryptedHmacKey="" encryptedHmacValue=""/><keyEncryptors><keyEncryptor><p:encryptedKey spinCount="50" keyBits="{1}" cipherAlgorithm="AES" cipherChaining="ChainingModeCBC" hashAlgorithm="{name}" saltValue="{0}" encryptedVerifierHashInput="{2}" encryptedVerifierHashValue="{3}" encryptedKeyValue="{4}"/></keyEncryptor></keyEncryptors></encryption>"#,
                    base(salt.to_vec()),
                    bits * 8,
                    part([0xFE, 0xA7, 0xD2, 0x76, 0x3B, 0x4B, 0x9E, 0x79], &[6; 16]),
                    part([0xD7, 0xAA, 0x0F, 0x6D, 0x30, 0x61, 0x34, 0x4E], &own.of(&[&[6; 16]])),
                    part([0x14, 0x6E, 0x0B, 0xE7, 0xAB, 0xAC, 0xD0, 0xD6], &secret),
                )
                .as_bytes(),
            ]
            .concat();
            let mut package = (plain.len() as u64).to_le_bytes().to_vec();
            for (n, piece) in plain.chunks(4096).enumerate() {
                let iv = Hash::Sha1.of(&[&salt, &(n as u32).to_le_bytes()]);
                package.extend(close(&secret, &iv[..16], piece));
            }
            let agile = Agile::read(&info).unwrap().unwrap();
            assert_eq!(agile.open("암호1", &package).unwrap(), plain);
            assert_eq!(agile.open("암호2", &package), Err(Halt::WrongPassword));
            assert!(matches!(
                agile.open("암호1", &package[..5000]),
                Err(Halt::Unreadable(_))
            ));
            if let Some(dir) = std::env::var_os("DOCPASS_FIXTURES") {
                let dir = std::path::Path::new(&dir);
                std::fs::write(dir.join(format!("{name}.info")), &info).unwrap();
                std::fs::write(dir.join(format!("{name}.package")), &package).unwrap();
            }
        }
    }
}

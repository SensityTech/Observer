//! Each side's Ed25519 key. The private half lives in a file of its own under the data folder,
//! outside the database and so outside its backups: a restored backup never carries a key away.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};

use crate::{LinkError, encode, fingerprint, random};

/// This side's key.
pub struct Identity {
    key: SigningKey,
}

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Identity")
            .field("public", &self.public())
            .finish_non_exhaustive()
    }
}

impl Identity {
    pub fn generate() -> Result<Self, LinkError> {
        Ok(Self {
            key: SigningKey::from_bytes(&random::<32>()?),
        })
    }

    /// The key kept in `file`, or a new one written there, readable by Observer's account alone
    /// on Unix. A file that holds no key is an error, never overwritten.
    pub fn load_or_create(file: &Path) -> Result<Self, LinkError> {
        if let Some(identity) = Self::load(file)? {
            return Ok(identity);
        }
        let identity = Self::generate()?;
        identity.save(file)?;
        Ok(identity)
    }

    pub fn load(file: &Path) -> Result<Option<Self>, LinkError> {
        let Some(bytes) = read_private(file)? else {
            return Ok(None);
        };
        let seed = std::str::from_utf8(&bytes)
            .ok()
            .and_then(|text| unhex(text.trim()))
            .ok_or_else(|| LinkError::BadKeyFile(file.display().to_string()))?;
        Ok(Some(Self {
            key: SigningKey::from_bytes(&seed),
        }))
    }

    /// Writes the key to a new file: an existing one is never replaced.
    pub fn save(&self, file: &Path) -> Result<(), LinkError> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        write_private(
            file,
            format!(
                "{}
",
                hex(self.key.as_bytes())
            )
            .as_bytes(),
        )
    }

    pub fn public(&self) -> PublicKey {
        PublicKey(self.key.verifying_key().to_bytes())
    }

    pub fn sign(&self, message: &[u8]) -> [u8; 64] {
        self.key.sign(message).to_bytes()
    }
}

/// Writes a secret to a new file, readable by Observer's account alone on Unix: an existing file is
/// never replaced.
pub(crate) fn write_private(file: &Path, bytes: &[u8]) -> Result<(), LinkError> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut written = options.open(file)?;
    written.write_all(bytes)?;
    written.sync_all()?;
    Ok(())
}

/// A secret file's bytes, or none when it is missing. On Unix a file other accounts may read, as
/// a copy that did not keep its modes leaves it, is made Observer's alone before it is read.
pub(crate) fn read_private(file: &Path) -> Result<Option<Vec<u8>>, LinkError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        match fs::metadata(file) {
            Ok(metadata) if metadata.permissions().mode() & 0o077 != 0 => {
                fs::set_permissions(file, fs::Permissions::from_mode(0o600))?;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
            Ok(_) => {}
        }
    }
    match fs::read(file) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Removes a key file, when the side it proves is forgotten.
pub fn forget(file: &Path) -> Result<(), LinkError> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct PublicKey([u8; 32]);

impl std::fmt::Debug for PublicKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PublicKey({})", self.fingerprint())
    }
}

impl PublicKey {
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub const fn bytes(&self) -> [u8; 32] {
        self.0
    }

    pub fn encoded(&self) -> String {
        encode(&self.0)
    }

    pub fn fingerprint(&self) -> String {
        fingerprint(&self.0)
    }

    /// Whether `signature` is this key's over `message`, refusing the forms a strict verifier
    /// refuses: a weak key, a signature that is not canonical.
    pub fn verifies(&self, message: &[u8], signature: &[u8; 64]) -> bool {
        let Ok(key) = VerifyingKey::from_bytes(&self.0) else {
            return false;
        };
        key.verify_strict(message, &Signature::from_bytes(signature))
            .is_ok()
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");
            text
        })
}

fn unhex(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    let mut bytes = [0; 32];
    for (byte, pair) in bytes.iter_mut().zip(text.as_bytes().chunks(2)) {
        *byte = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_kept_in_its_file_and_read_back_the_same() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("node").join("node-key");

        let made = Identity::load_or_create(&file).unwrap();
        let read = Identity::load_or_create(&file).unwrap();

        assert_eq!(made.public(), read.public());
        assert!(made.save(&file).is_err(), "an existing key is never replaced");
    }

    #[test]
    fn a_file_that_holds_no_key_is_refused_rather_than_replaced() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("node-key");
        fs::write(&file, "not a key").unwrap();

        assert!(matches!(
            Identity::load_or_create(&file),
            Err(LinkError::BadKeyFile(_))
        ));
        assert_eq!(fs::read_to_string(&file).unwrap(), "not a key");
    }

    #[test]
    fn a_signature_verifies_for_its_message_and_key_only() {
        let alice = Identity::generate().unwrap();
        let bob = Identity::generate().unwrap();
        let signature = alice.sign(b"two nonces");

        assert!(alice.public().verifies(b"two nonces", &signature));
        assert!(!alice.public().verifies(b"two other nonces", &signature));
        assert!(!bob.public().verifies(b"two nonces", &signature));
    }

    #[cfg(unix)]
    #[test]
    fn a_new_key_file_is_readable_by_its_owner_alone() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("node-key");
        Identity::load_or_create(&file).unwrap();

        assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[cfg(unix)]
    #[test]
    fn a_key_file_copied_without_its_modes_is_made_its_owner_s_alone_again() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("node-key");
        let kept = Identity::load_or_create(&file).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();

        let loaded = Identity::load(&file).unwrap().unwrap();

        assert_eq!(loaded.public(), kept.public());
        assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    }
}

//! Signed manifest verification is shared by the updater and portable tests.
use ed25519_dalek::{Signature, VerifyingKey};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::{self, Read, Write};

pub const MAX_INSTALLER: u64 = 128 * 1024 * 1024;
pub const MAX_MANIFEST: u64 = 64 * 1024;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema: u8,
    pub version: Version,
    pub target: String,
    pub size: u64,
    pub sha256: String,
    pub notes: String,
}

pub fn valid_repository(value: &str) -> bool {
    let mut parts = value.split('/');
    let valid = |part: &str| {
        !part.is_empty()
            && part.len() <= 100
            && !matches!(part, "." | "..")
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
    };
    parts.next().is_some_and(valid) && parts.next().is_some_and(valid) && parts.next().is_none()
}

pub fn verify_manifest(
    bytes: &[u8],
    signature: &[u8],
    key: &[u8; 32],
    current: &Version,
    target: &str,
) -> Result<Manifest, &'static str> {
    if bytes.len() as u64 > MAX_MANIFEST {
        return Err("Release manifest is too large.");
    }
    let key = VerifyingKey::from_bytes(key).map_err(|_| "Invalid release key.")?;
    let signature = Signature::from_slice(signature).map_err(|_| "Invalid release signature.")?;
    key.verify_strict(bytes, &signature)
        .map_err(|_| "Release signature could not be verified.")?;
    let manifest: Manifest =
        serde_json::from_slice(bytes).map_err(|_| "Invalid release manifest.")?;
    if manifest.schema != 1
        || manifest.target != target
        || !manifest.version.pre.is_empty()
        || !manifest.version.build.is_empty()
        || manifest.size == 0
        || manifest.size > MAX_INSTALLER
        || manifest.notes.len() > 12_000
        || hex::decode(&manifest.sha256).map_or(true, |hash| hash.len() != 32)
    {
        return Err("Unsupported release manifest.");
    }
    if manifest.version <= *current {
        return Err("Release is not newer than the installed version.");
    }
    Ok(manifest)
}

pub fn stream_verified(
    mut input: impl Read,
    mut output: impl Write,
    manifest: &Manifest,
    mut progress: impl FnMut(u64),
) -> io::Result<()> {
    if manifest.size == 0 || manifest.size > MAX_INSTALLER {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid installer size",
        ));
    }
    let mut buffer = [0; 64 * 1024];
    let mut written = 0;
    let mut hash = Sha256::new();
    while written < manifest.size {
        let remaining = (manifest.size - written).min(buffer.len() as u64) as usize;
        let read = input.read(&mut buffer[..remaining])?;
        if read == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Truncated installer",
            ));
        }
        hash.update(&buffer[..read]);
        output.write_all(&buffer[..read])?;
        written += read as u64;
        progress(written);
    }
    if input.read(&mut buffer[..1])? != 0
        || !hex::encode(hash.finalize()).eq_ignore_ascii_case(&manifest.sha256)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Installer verification failed",
        ));
    }
    output.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn local_artifact_accepts_signed_release_and_rejects_tampering_and_downgrades() {
        let payload = b"local test installer";
        let manifest = serde_json::to_vec(&serde_json::json!({
            "schema": 1, "version": "0.1.1", "target": "windows-x64",
            "size": payload.len(), "sha256": hex::encode(Sha256::digest(payload)), "notes": "Test release"
        })).unwrap();
        let key = SigningKey::from_bytes(&[42; 32]);
        let signature = key.sign(&manifest).to_bytes();
        let public = key.verifying_key().to_bytes();
        let current = Version::new(0, 1, 0);
        let verified =
            verify_manifest(&manifest, &signature, &public, &current, "windows-x64").unwrap();
        let mut output = Vec::new();
        stream_verified(&payload[..], &mut output, &verified, |_| {}).unwrap();
        assert_eq!(output, payload);
        assert!(
            stream_verified(&b"local TEST installer"[..], io::sink(), &verified, |_| {}).is_err()
        );
        assert!(stream_verified(&payload[..4], io::sink(), &verified, |_| {}).is_err());
        let mut extended = payload.to_vec();
        extended.push(0);
        assert!(stream_verified(&extended[..], io::sink(), &verified, |_| {}).is_err());
        assert!(verify_manifest(
            &manifest,
            &signature,
            &public,
            &Version::new(0, 1, 1),
            "windows-x64"
        )
        .is_err());
        assert!(
            verify_manifest(&manifest, &signature, &public, &current, "windows-arm64").is_err()
        );
        let other_key = SigningKey::from_bytes(&[43; 32]).verifying_key().to_bytes();
        assert!(
            verify_manifest(&manifest, &signature, &other_key, &current, "windows-x64").is_err()
        );
        let mut tampered = manifest;
        tampered.push(b' ');
        assert!(verify_manifest(&tampered, &signature, &public, &current, "windows-x64").is_err());
    }
}

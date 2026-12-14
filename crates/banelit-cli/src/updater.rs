use std::fs;
use std::path::Path;

use ed25519_dalek::{Signature, Verifier, VerifyingKey};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateOutcome {
    Updated,
    RolledBack,
}

fn build_signed_message(version: &str, payload: &[u8]) -> Vec<u8> {
    let mut msg = Vec::with_capacity(version.len() + 1 + payload.len());
    msg.extend_from_slice(version.as_bytes());
    msg.push(0);
    msg.extend_from_slice(payload);
    msg
}

/// Verify an Ed25519 signature over `(version || 0x00 || payload)`.
pub fn verify_signed_payload(
    pubkey_bytes: &[u8; 32],
    version: &str,
    payload: &[u8],
    sig_bytes: &[u8; 64],
) -> Result<(), String> {
    let key = VerifyingKey::from_bytes(pubkey_bytes).map_err(|e| format!("invalid pubkey: {e}"))?;
    let sig = Signature::from_bytes(sig_bytes);
    let msg = build_signed_message(version, payload);
    key.verify(&msg, &sig)
        .map_err(|e| format!("signature verification failed: {e}"))
}

/// Verify signature, atomically swap `target_bin`, and roll back if `health_check` fails.
pub fn apply_update_with_rollback<F: FnOnce(&Path) -> bool>(
    pubkey_bytes: &[u8; 32],
    version: &str,
    payload: &[u8],
    sig_bytes: &[u8; 64],
    target_bin: &Path,
    health_check: F,
) -> Result<UpdateOutcome, String> {
    verify_signed_payload(pubkey_bytes, version, payload, sig_bytes)?;

    let parent = target_bin.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|e| format!("mkdir: {e}"))?;
    let name = target_bin
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("banelit");
    let bak = parent.join(format!("{name}.bak"));
    let tmp = parent.join(format!(".{name}.update.tmp"));

    let had_orig = target_bin.exists();
    if had_orig {
        fs::copy(target_bin, &bak).map_err(|e| format!("backup failed: {e}"))?;
    }
    fs::write(&tmp, payload).map_err(|e| format!("write staging failed: {e}"))?;
    fs::rename(&tmp, target_bin).map_err(|e| format!("swap failed: {e}"))?;

    if health_check(target_bin) {
        if had_orig {
            let _ = fs::remove_file(&bak);
        }
        Ok(UpdateOutcome::Updated)
    } else {
        if had_orig {
            fs::rename(&bak, target_bin).map_err(|e| format!("rollback failed: {e}"))?;
        } else {
            let _ = fs::remove_file(target_bin);
        }
        Ok(UpdateOutcome::RolledBack)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn test_keypair() -> (SigningKey, [u8; 32]) {
        // Ephemeral test-only key material (never used in production).
        let sk = SigningKey::from_bytes(&[7u8; 32]);
        let pk = sk.verifying_key().to_bytes();
        (sk, pk)
    }

    #[test]
    fn signed_update_succeeds_and_rejects_tampering() {
        let (sk, pk) = test_keypair();
        let dir = std::env::temp_dir().join("banelit_updater_test_ok");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let bin = dir.join("app");
        fs::write(&bin, b"v1-binary").unwrap();

        let payload = b"v2-binary";
        let msg = build_signed_message("0.4.0", payload);
        let sig: [u8; 64] = sk.sign(&msg).to_bytes();

        // Tampered payload must fail before touching disk
        assert!(apply_update_with_rollback(&pk, "0.4.0", b"evil", &sig, &bin, |_| true).is_err());
        assert_eq!(fs::read(&bin).unwrap(), b"v1-binary");

        // Valid payload + passing health check updates cleanly
        let out = apply_update_with_rollback(&pk, "0.4.0", payload, &sig, &bin, |_| true).unwrap();
        assert_eq!(out, UpdateOutcome::Updated);
        assert_eq!(fs::read(&bin).unwrap(), b"v2-binary");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_health_check_rolls_back_to_original_binary() {
        let (sk, pk) = test_keypair();
        let dir = std::env::temp_dir().join("banelit_updater_test_rb");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let bin = dir.join("app");
        fs::write(&bin, b"v1-good").unwrap();

        let payload = b"v2-broken";
        let msg = build_signed_message("0.4.0", payload);
        let sig: [u8; 64] = sk.sign(&msg).to_bytes();

        let out = apply_update_with_rollback(&pk, "0.4.0", payload, &sig, &bin, |_| false).unwrap();
        assert_eq!(out, UpdateOutcome::RolledBack);
        assert_eq!(fs::read(&bin).unwrap(), b"v1-good");
        let _ = fs::remove_dir_all(&dir);
    }
}

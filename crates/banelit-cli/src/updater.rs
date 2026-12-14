use std::fs;
use std::path::{Component, Path, PathBuf};

use ed25519_dalek::{Signature, Verifier, VerifyingKey};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateOutcome {
    Updated,
    RolledBack,
}

/// Decode the build-time pinned Ed25519 release public key (`BANELIT_UPDATE_PUBKEY`), if set.
pub fn pinned_pubkey() -> Option<[u8; 32]> {
    let hex = option_env!("BANELIT_UPDATE_PUBKEY")?;
    let bytes = hex.as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        let pair = std::str::from_utf8(&bytes[i * 2..i * 2 + 2]).ok()?;
        *slot = u8::from_str_radix(pair, 16).ok()?;
    }
    Some(out)
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    // false = pre-release, true = stable (so 1.0.0 > 1.0.0-rc.2)
    is_stable: bool,
    pre: String,
}

fn parse_semver(v: &str) -> Result<SemVer, String> {
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) if !p.is_empty() => (c, Some(p)),
        Some(_) => return Err(format!("invalid semver: {v}")),
        None => (v, None),
    };
    let mut parts = core.split('.');
    let major: u64 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("invalid semver: {v}"))?;
    let minor: u64 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("invalid semver: {v}"))?;
    let patch: u64 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("invalid semver: {v}"))?;
    if parts.next().is_some() {
        return Err(format!("invalid semver: {v}"));
    }
    Ok(SemVer {
        major,
        minor,
        patch,
        is_stable: pre.is_none(),
        pre: pre.unwrap_or_default().to_string(),
    })
}

fn validate_target_path(target_bin: &Path, allowed_dir: Option<&Path>) -> Result<PathBuf, String> {
    if target_bin
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err("path traversal ('..') is not allowed in target".into());
    }
    let name = target_bin
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "invalid target filename".to_string())?;

    if let Ok(meta) = fs::symlink_metadata(target_bin)
        && meta.file_type().is_symlink()
    {
        return Err("symlink target is not allowed".into());
    }

    let parent = target_bin
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let canon_parent = fs::canonicalize(parent).map_err(|e| format!("invalid target dir: {e}"))?;
    if let Some(dir) = allowed_dir {
        let canon_dir = fs::canonicalize(dir).map_err(|e| format!("invalid allowed dir: {e}"))?;
        if canon_parent != canon_dir {
            return Err("target outside allowed directory".into());
        }
    }
    Ok(canon_parent.join(name))
}

fn build_signed_message(version: &str, target_name: &str, payload: &[u8]) -> Vec<u8> {
    let mut msg = Vec::with_capacity(version.len() + 1 + target_name.len() + 1 + payload.len());
    msg.extend_from_slice(version.as_bytes());
    msg.push(0);
    msg.extend_from_slice(target_name.as_bytes());
    msg.push(0);
    msg.extend_from_slice(payload);
    msg
}

/// Verify an Ed25519 signature over `(version || 0x00 || target_name || 0x00 || payload)`.
pub fn verify_signed_payload(
    pubkey_bytes: &[u8; 32],
    version: &str,
    target_name: &str,
    payload: &[u8],
    sig_bytes: &[u8; 64],
) -> Result<(), String> {
    let key = VerifyingKey::from_bytes(pubkey_bytes).map_err(|e| format!("invalid pubkey: {e}"))?;
    let sig = Signature::from_bytes(sig_bytes);
    let msg = build_signed_message(version, target_name, payload);
    key.verify(&msg, &sig)
        .map_err(|e| format!("signature verification failed: {e}"))
}

/// Validate version/path/signature, atomically swap `target_bin`, preserve `+x`, and roll back if `health_check` fails.
#[allow(clippy::too_many_arguments)]
pub fn apply_update_with_rollback<F: FnOnce(&Path) -> bool>(
    pubkey_bytes: &[u8; 32],
    current_version: &str,
    version: &str,
    payload: &[u8],
    sig_bytes: &[u8; 64],
    target_bin: &Path,
    allowed_dir: Option<&Path>,
    health_check: F,
) -> Result<UpdateOutcome, String> {
    let cur_v = parse_semver(current_version)?;
    let new_v = parse_semver(version)?;
    if new_v <= cur_v {
        return Err(format!(
            "downgrade or same-version rejected: {current_version} -> {version}"
        ));
    }

    let safe_target = validate_target_path(target_bin, allowed_dir)?;
    let name = safe_target
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "invalid target filename".to_string())?;
    verify_signed_payload(pubkey_bytes, version, name, payload, sig_bytes)?;

    let parent = safe_target.parent().unwrap_or_else(|| Path::new("."));
    let bak = parent.join(format!("{name}.bak"));
    let tmp = parent.join(format!(".{name}.update.tmp"));

    let had_orig = safe_target.exists();
    if had_orig {
        fs::copy(&safe_target, &bak).map_err(|e| format!("backup failed: {e}"))?;
    }
    fs::write(&tmp, payload).map_err(|e| format!("write staging failed: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = if had_orig {
            fs::metadata(&safe_target)
                .map(|m| m.permissions().mode() | 0o755)
                .unwrap_or(0o755)
        } else {
            0o755
        };
        fs::set_permissions(&tmp, fs::Permissions::from_mode(mode))
            .map_err(|e| format!("chmod staging failed: {e}"))?;
    }
    fs::rename(&tmp, &safe_target).map_err(|e| format!("swap failed: {e}"))?;

    if health_check(&safe_target) {
        if had_orig {
            let _ = fs::remove_file(&bak);
        }
        Ok(UpdateOutcome::Updated)
    } else {
        if had_orig {
            fs::rename(&bak, &safe_target).map_err(|e| format!("rollback failed: {e}"))?;
        } else {
            let _ = fs::remove_file(&safe_target);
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
    fn pinned_pubkey_is_disabled_when_unset_at_build_time() {
        if option_env!("BANELIT_UPDATE_PUBKEY").is_none() {
            assert_eq!(pinned_pubkey(), None);
        }
    }

    #[test]
    fn signed_update_succeeds_and_rejects_tampering_and_wrong_key() {
        let (sk, pk) = test_keypair();
        let wrong_pk = SigningKey::from_bytes(&[9u8; 32])
            .verifying_key()
            .to_bytes();
        let dir = std::env::temp_dir().join("banelit_updater_test_ok");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let bin = dir.join("app");
        fs::write(&bin, b"v1-binary").unwrap();

        let payload = b"v2-binary";
        let msg = build_signed_message("0.4.0", "app", payload);
        let sig: [u8; 64] = sk.sign(&msg).to_bytes();

        // Wrong key must fail before touching disk
        assert!(
            apply_update_with_rollback(
                &wrong_pk,
                "0.1.0",
                "0.4.0",
                payload,
                &sig,
                &bin,
                Some(&dir),
                |_| true
            )
            .is_err()
        );
        // Tampered payload must fail before touching disk
        assert!(
            apply_update_with_rollback(
                &pk,
                "0.1.0",
                "0.4.0",
                b"evil",
                &sig,
                &bin,
                Some(&dir),
                |_| true
            )
            .is_err()
        );
        // Target mismatch in signature must fail
        let other = dir.join("other");
        assert!(
            apply_update_with_rollback(
                &pk,
                "0.1.0",
                "0.4.0",
                payload,
                &sig,
                &other,
                Some(&dir),
                |_| true
            )
            .is_err()
        );
        assert_eq!(fs::read(&bin).unwrap(), b"v1-binary");

        // Valid payload + passing health check updates cleanly
        let out = apply_update_with_rollback(
            &pk,
            "0.1.0",
            "0.4.0",
            payload,
            &sig,
            &bin,
            Some(&dir),
            |_| true,
        )
        .unwrap();
        assert_eq!(out, UpdateOutcome::Updated);
        assert_eq!(fs::read(&bin).unwrap(), b"v2-binary");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_downgrade_and_path_traversal() {
        let (sk, pk) = test_keypair();
        let dir = std::env::temp_dir().join("banelit_updater_test_sec");
        let _ = fs::remove_dir_all(&dir);
        let sub = dir.join("sub");
        fs::create_dir_all(&sub).unwrap();
        let bin = sub.join("app");
        fs::write(&bin, b"v1").unwrap();

        let payload = b"v0";
        let sig_down: [u8; 64] = sk
            .sign(&build_signed_message("0.0.1", "app", payload))
            .to_bytes();
        assert!(
            apply_update_with_rollback(
                &pk,
                "0.1.0",
                "0.0.1",
                payload,
                &sig_down,
                &bin,
                Some(&sub),
                |_| true
            )
            .is_err()
        );

        let sig_up: [u8; 64] = sk
            .sign(&build_signed_message("0.2.0", "escaped", payload))
            .to_bytes();
        let trav = sub.join("../escaped");
        assert!(
            apply_update_with_rollback(
                &pk,
                "0.1.0",
                "0.2.0",
                payload,
                &sig_up,
                &trav,
                Some(&sub),
                |_| true
            )
            .is_err()
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn real_executable_update_and_rollback_preserve_exec_bit() {
        use std::os::unix::fs::PermissionsExt;
        let (sk, pk) = test_keypair();
        let dir = std::env::temp_dir().join("banelit_updater_test_exec");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let bin = dir.join("app");
        fs::write(&bin, b"#!/bin/sh\necho 0.1.0\n").unwrap();
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();

        let payload_ok = b"#!/bin/sh\necho 0.2.0\n";
        let sig_ok: [u8; 64] = sk
            .sign(&build_signed_message("0.2.0", "app", payload_ok))
            .to_bytes();
        let out = apply_update_with_rollback(
            &pk,
            "0.1.0",
            "0.2.0",
            payload_ok,
            &sig_ok,
            &bin,
            Some(&dir),
            |p| {
                std::process::Command::new(p)
                    .arg("--version")
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
            },
        )
        .unwrap();
        assert_eq!(out, UpdateOutcome::Updated);

        let payload_bad = b"#!/bin/sh\nexit 1\n";
        let sig_bad: [u8; 64] = sk
            .sign(&build_signed_message("0.3.0", "app", payload_bad))
            .to_bytes();
        let rb = apply_update_with_rollback(
            &pk,
            "0.2.0",
            "0.3.0",
            payload_bad,
            &sig_bad,
            &bin,
            Some(&dir),
            |p| {
                std::process::Command::new(p)
                    .arg("--version")
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
            },
        )
        .unwrap();
        assert_eq!(rb, UpdateOutcome::RolledBack);
        let ver_out = std::process::Command::new(&bin)
            .arg("--version")
            .output()
            .unwrap();
        assert!(ver_out.status.success());
        assert_eq!(String::from_utf8_lossy(&ver_out.stdout).trim(), "0.2.0");
        let _ = fs::remove_dir_all(&dir);
    }
}

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::Utc;
use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::Sha256;
use tracing::warn;

use crate::google_health::{valid_uid, Claims};

type HmacSha256 = Hmac<Sha256>;

pub const SESSION_COOKIE: &str = "fitfood_session";
pub const STATE_COOKIE: &str = "fitfood_oauth_state";
pub const SESSION_MAX_AGE_SECS: i64 = 365 * 24 * 3600;

/// Gestion des cookies de session signés HMAC-SHA256.
/// Format strictement identique à la v1 Go pour préserver les sessions actives.
#[derive(Clone)]
pub struct SessionManager {
    secret: Vec<u8>,
}

impl SessionManager {
    pub fn new(env_secret: &str, data_dir: &Path) -> Self {
        if !env_secret.is_empty() {
            return Self {
                secret: env_secret.as_bytes().to_vec(),
            };
        }
        let path = data_dir.join("session_secret");
        if let Ok(bytes) = fs::read(&path) {
            if bytes.len() >= 32 {
                return Self { secret: bytes };
            }
        }
        let mut raw = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut raw);
        let secret = hex::encode(raw).into_bytes();
        if let Err(e) = fs::create_dir_all(data_dir) {
            warn!("impossible de créer {}: {}", data_dir.display(), e);
        } else {
            if let Err(e) = fs::write(&path, &secret) {
                warn!("secret de session non enregistré : {e}");
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
            }
        }
        Self { secret }
    }

    fn sign(&self, payload: &str) -> String {
        let mut mac = HmacSha256::new_from_slice(&self.secret).expect("HMAC key");
        mac.update(payload.as_bytes());
        URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
    }

    pub fn create_token(&self, uid: &str) -> String {
        let exp = Utc::now().timestamp() + SESSION_MAX_AGE_SECS;
        let payload = format!("{uid}|{exp}");
        let encoded = URL_SAFE_NO_PAD.encode(payload.as_bytes());
        let sig = self.sign(&payload);
        format!("{encoded}.{sig}")
    }

    pub fn verify_token(&self, cookie_value: &str) -> Option<String> {
        let (enc, sig) = cookie_value.split_once('.')?;
        let raw = URL_SAFE_NO_PAD.decode(enc).ok()?;
        let payload = String::from_utf8(raw).ok()?;

        let expected = self.sign(&payload);
        if !constant_time_eq(sig.as_bytes(), expected.as_bytes()) {
            return None;
        }
        let (uid, exp_str) = payload.split_once('|')?;
        let exp: i64 = exp_str.parse().ok()?;
        if Utc::now().timestamp() > exp || !valid_uid(uid) {
            return None;
        }
        Some(uid.to_string())
    }

    pub fn set_cookie_header(&self, uid: &str, secure: bool) -> String {
        let val = self.create_token(uid);
        format_cookie(SESSION_COOKIE, &val, "/", SESSION_MAX_AGE_SECS, secure)
    }

    pub fn clear_cookie_header(&self, secure: bool) -> String {
        format_cookie(SESSION_COOKIE, "", "/", -1, secure)
    }
}

pub fn format_cookie(name: &str, value: &str, path: &str, max_age: i64, secure: bool) -> String {
    let mut s = format!("{name}={value}; Path={path}; HttpOnly; SameSite=Lax");
    if max_age < 0 {
        s.push_str("; Max-Age=0");
    } else {
        s.push_str(&format!("; Max-Age={max_age}"));
    }
    if secure {
        s.push_str("; Secure");
    }
    s
}

pub fn extract_cookie(cookie_header: Option<&str>, name: &str) -> Option<String> {
    let header = cookie_header?;
    for part in header.split(';') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim() == name {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

pub fn random_state() -> String {
    let mut b = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut b);
    hex::encode(b)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[derive(Clone, Default)]
pub struct AllowList {
    emails: HashSet<String>,
}

impl AllowList {
    pub fn new(csv: &str) -> Self {
        let emails = csv
            .split(',')
            .map(|e| e.trim().to_lowercase())
            .filter(|e| !e.is_empty())
            .collect();
        Self { emails }
    }

    pub fn allows(&self, claims: &Claims) -> bool {
        if self.emails.is_empty() {
            return true;
        }
        claims.email_verified && self.emails.contains(&claims.email.to_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn roundtrip_and_tamper_detection() {
        let dir = tempdir().unwrap();
        let mgr = SessionManager::new("super-secret-test-key-32-chars!!", dir.path());
        let tok = mgr.create_token("100642263196655271594");
        assert_eq!(mgr.verify_token(&tok).as_deref(), Some("100642263196655271594"));
        assert_eq!(mgr.verify_token(&format!("{tok}x")), None);
    }

    #[test]
    fn allow_list_filters_emails() {
        let al = AllowList::new("Alice@Example.com, bob@test.fr");
        let ok = Claims {
            sub: "123".into(),
            email: "alice@example.com".into(),
            email_verified: true,
            name: "Alice".into(),
            given_name: "Alice".into(),
        };
        assert!(al.allows(&ok));

        let unverified = Claims { email_verified: false, ..ok.clone() };
        assert!(!al.allows(&unverified));

        let other = Claims { email: "eve@example.com".into(), ..ok };
        assert!(!al.allows(&other));
    }
}

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Duration as ChronoDuration, NaiveDate, Utc};
use reqwest::Client as HttpClient;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;
use tracing::warn;
use url::Url;

const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";
const HEALTH_URL: &str = "https://health.googleapis.com/v4";
const LOGIN_SCOPES: &str = "openid email profile https://www.googleapis.com/auth/googlehealth.activity_and_fitness.readonly";

pub const TOTAL_CALORIES: &str = "total-calories";
pub const ACTIVE_ENERGY_BURNED: &str = "active-energy-burned";

#[derive(Debug, Error)]
pub enum GoogleError {
    #[error("compte Google Health non connecté")]
    NotConnected,
    #[error("{0}")]
    Other(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Token {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: String,
    pub expiry: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub email: String,
    pub name: String,
    pub token: Option<Token>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicUser {
    pub id: String,
    pub email: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Claims {
    pub sub: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub email_verified: bool,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub given_name: String,
}

pub fn valid_uid(uid: &str) -> bool {
    !uid.is_empty() && uid.len() <= 64 && uid.bytes().all(|b| b.is_ascii_digit())
}

pub fn parse_id_token(tok: &str) -> Result<Claims, GoogleError> {
    let mut parts = tok.split('.');
    let _header = parts.next();
    let payload = parts.next();
    let _sig = parts.next();
    if payload.is_none() || parts.next().is_some() {
        return Err(GoogleError::Other("jeton d'identité absent ou mal formé".into()));
    }
    let raw = URL_SAFE_NO_PAD
        .decode(payload.unwrap())
        .map_err(|e| GoogleError::Other(format!("base64 id_token : {e}")))?;
    let claims: Claims = serde_json::from_slice(&raw)
        .map_err(|e| GoogleError::Other(format!("json id_token : {e}")))?;
    if !valid_uid(&claims.sub) {
        return Err(GoogleError::Other("identifiant Google inattendu".into()));
    }
    Ok(claims)
}

pub struct GoogleHealthClient {
    client_id: String,
    client_secret: String,
    redirect_url: String,
    dir: PathBuf,
    http: HttpClient,
    users: Mutex<HashMap<String, User>>,
}

impl GoogleHealthClient {
    pub fn new(client_id: String, client_secret: String, redirect_url: String, dir: PathBuf) -> Self {
        let http = HttpClient::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .expect("http client");
        Self {
            client_id,
            client_secret,
            redirect_url,
            dir,
            http,
            users: Mutex::new(HashMap::new()),
        }
    }

    pub fn configured(&self) -> bool {
        !self.client_id.is_empty() && !self.client_secret.is_empty()
    }

    pub fn auth_url(&self, state: &str) -> String {
        let mut u = Url::parse(AUTH_URL).expect("auth url");
        u.query_pairs_mut()
            .append_pair("client_id", &self.client_id)
            .append_pair("redirect_uri", &self.redirect_url)
            .append_pair("response_type", "code")
            .append_pair("scope", LOGIN_SCOPES)
            .append_pair("access_type", "offline")
            .append_pair("prompt", "select_account consent")
            .append_pair("state", state);
        u.to_string()
    }

    fn load_locked(&self, map: &mut HashMap<String, User>, uid: &str) -> Option<User> {
        if let Some(u) = map.get(uid) {
            return Some(u.clone());
        }
        if !valid_uid(uid) {
            return None;
        }
        let path = self.dir.join(format!("{uid}.json"));
        let bytes = fs::read(path).ok()?;
        let u: User = serde_json::from_slice(&bytes).ok()?;
        if u.id != uid {
            return None;
        }
        map.insert(uid.to_string(), u.clone());
        Some(u)
    }

    fn save_user_file(&self, u: &User) -> Result<(), GoogleError> {
        fs::create_dir_all(&self.dir)
            .map_err(|e| GoogleError::Other(format!("création dossier users : {e}")))?;
        let path = self.dir.join(format!("{}.json", u.id));
        let tmp = self.dir.join(format!("{}.json.tmp", u.id));
        let data = serde_json::to_vec(u)
            .map_err(|e| GoogleError::Other(format!("sérialisation user : {e}")))?;
        fs::write(&tmp, data)
            .map_err(|e| GoogleError::Other(format!("écriture user : {e}")))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
        }
        fs::rename(&tmp, &path)
            .map_err(|e| GoogleError::Other(format!("rename user : {e}")))?;
        Ok(())
    }

    pub fn user(&self, uid: &str) -> Option<PublicUser> {
        let mut map = self.users.lock().unwrap();
        self.load_locked(&mut map, uid).map(|u| PublicUser {
            id: u.id,
            email: u.email,
            name: u.name,
        })
    }

    pub fn connected(&self, uid: &str) -> bool {
        let mut map = self.users.lock().unwrap();
        self.load_locked(&mut map, uid)
            .map(|u| u.token.is_some())
            .unwrap_or(false)
    }

    fn drop_token(&self, uid: &str) {
        let mut map = self.users.lock().unwrap();
        if let Some(mut u) = self.load_locked(&mut map, uid) {
            u.token = None;
            if let Err(e) = self.save_user_file(&u) {
                warn!("sauvegarde compte {} : {e}", u.email);
            }
            map.insert(uid.to_string(), u);
        }
    }

    async fn token_request(&self, mut params: Vec<(&str, String)>) -> Result<(Token, String), GoogleError> {
        params.push(("client_id", self.client_id.clone()));
        params.push(("client_secret", self.client_secret.clone()));

        let resp = self
            .http
            .post(TOKEN_URL)
            .form(&params)
            .send()
            .await
            .map_err(|e| GoogleError::Other(format!("oauth request : {e}")))?;

        let status = resp.status();
        #[derive(Deserialize)]
        struct Body {
            #[serde(default)]
            access_token: String,
            #[serde(default)]
            refresh_token: String,
            #[serde(default)]
            id_token: String,
            #[serde(default)]
            expires_in: i64,
            #[serde(default)]
            error: String,
            #[serde(default)]
            error_description: String,
        }
        let body: Body = resp
            .json()
            .await
            .map_err(|_| GoogleError::Other(format!("réponse token illisible ({status})")))?;

        if !status.is_success() || body.access_token.is_empty() {
            return Err(GoogleError::Other(format!(
                "google oauth : {} {}",
                body.error, body.error_description
            )));
        }

        let token = Token {
            access_token: body.access_token,
            refresh_token: body.refresh_token,
            expiry: Utc::now() + ChronoDuration::seconds(body.expires_in),
        };
        Ok((token, body.id_token))
    }

    pub async fn exchange(&self, code: &str) -> Result<(Claims, Token), GoogleError> {
        let (tok, id_tok) = self
            .token_request(vec![
                ("code", code.to_string()),
                ("grant_type", "authorization_code".into()),
                ("redirect_uri", self.redirect_url.clone()),
            ])
            .await?;

        match parse_id_token(&id_tok) {
            Ok(claims) => Ok((claims, tok)),
            Err(e) => {
                self.revoke(&tok).await;
                Err(e)
            }
        }
    }

    pub fn store(&self, claims: &Claims, mut tok: Token) -> Result<(), GoogleError> {
        let mut map = self.users.lock().unwrap();
        let name = if !claims.given_name.is_empty() {
            claims.given_name.clone()
        } else if !claims.name.is_empty() {
            claims.name.clone()
        } else {
            claims.email.clone()
        };
        let existing = self.load_locked(&mut map, &claims.sub);
        if tok.refresh_token.is_empty() {
            if let Some(prev) = existing.as_ref().and_then(|u| u.token.as_ref()) {
                tok.refresh_token = prev.refresh_token.clone();
            }
        }
        let user = User {
            id: claims.sub.clone(),
            email: claims.email.clone(),
            name,
            token: Some(tok),
        };
        self.save_user_file(&user)?;
        map.insert(user.id.clone(), user);
        Ok(())
    }

    pub async fn access_token(&self, uid: &str) -> Result<String, GoogleError> {
        let (refresh_token, email) = {
            let mut map = self.users.lock().unwrap();
            let u = self
                .load_locked(&mut map, uid)
                .ok_or(GoogleError::NotConnected)?;
            let tok = u.token.as_ref().ok_or(GoogleError::NotConnected)?;
            if !tok.access_token.is_empty() && tok.expiry - Utc::now() > ChronoDuration::seconds(60) {
                return Ok(tok.access_token.clone());
            }
            if tok.refresh_token.is_empty() {
                drop(map);
                self.drop_token(uid);
                return Err(GoogleError::NotConnected);
            }
            (tok.refresh_token.clone(), u.email.clone())
        };

        let (mut new_tok, _) = match self
            .token_request(vec![
                ("grant_type", "refresh_token".into()),
                ("refresh_token", refresh_token.clone()),
            ])
            .await
        {
            Ok(res) => res,
            Err(e) => {
                warn!("refresh google échoué ({email}) : {e}");
                self.drop_token(uid);
                return Err(GoogleError::NotConnected);
            }
        };

        if new_tok.refresh_token.is_empty() {
            new_tok.refresh_token = refresh_token;
        }
        let access = new_tok.access_token.clone();

        let mut map = self.users.lock().unwrap();
        if let Some(mut u) = self.load_locked(&mut map, uid) {
            u.token = Some(new_tok);
            if let Err(e) = self.save_user_file(&u) {
                warn!("sauvegarde jeton ({email}) : {e}");
            }
            map.insert(uid.to_string(), u);
        }
        Ok(access)
    }

    pub async fn revoke(&self, tok: &Token) {
        let v = if !tok.refresh_token.is_empty() {
            &tok.refresh_token
        } else {
            &tok.access_token
        };
        if v.is_empty() {
            return;
        }
        let _ = self.http.post(REVOKE_URL).form(&[("token", v)]).send().await;
    }

    pub async fn disconnect(&self, uid: &str) {
        let tok = {
            let mut map = self.users.lock().unwrap();
            self.load_locked(&mut map, uid).and_then(|u| u.token)
        };
        if let Some(t) = tok {
            self.revoke(&t).await;
        }
        self.drop_token(uid);
    }

    pub async fn daily_kcal(&self, uid: &str, data_type: &str, day: NaiveDate) -> Result<Option<f64>, GoogleError> {
        let tok = self.access_token(uid).await?;
        let next = day.succ_opt().unwrap_or(day);
        let body = serde_json::json!({
            "range": {
                "start": { "date": { "year": day.format("%Y").to_string().parse::<i32>().unwrap_or(2026), "month": day.format("%m").to_string().parse::<u32>().unwrap_or(1), "day": day.format("%d").to_string().parse::<u32>().unwrap_or(1) } },
                "end": { "date": { "year": next.format("%Y").to_string().parse::<i32>().unwrap_or(2026), "month": next.format("%m").to_string().parse::<u32>().unwrap_or(1), "day": next.format("%d").to_string().parse::<u32>().unwrap_or(1) } }
            },
            "windowSizeDays": 1
        });

        let url = format!("{HEALTH_URL}/users/me/dataTypes/{data_type}/dataPoints:dailyRollUp");
        let resp = self
            .http
            .post(&url)
            .bearer_auth(&tok)
            .json(&body)
            .send()
            .await
            .map_err(|e| GoogleError::Other(format!("google health {data_type} : {e}")))?;

        let status = resp.status();
        let raw = resp.bytes().await.unwrap_or_default();
        if status == reqwest::StatusCode::UNAUTHORIZED {
            self.drop_token(uid);
            return Err(GoogleError::NotConnected);
        }
        if !status.is_success() {
            let txt = String::from_utf8_lossy(&raw);
            return Err(GoogleError::Other(format!(
                "google health {data_type} : {status} {}",
                txt.trim()
            )));
        }
        sum_rollup(&raw, data_type)
    }
}

pub fn sum_rollup(raw: &[u8], data_type: &str) -> Result<Option<f64>, GoogleError> {
    #[derive(Deserialize)]
    struct Body {
        #[serde(default, rename = "rollupDataPoints")]
        rollup_data_points: Vec<serde_json::Map<String, Value>>,
    }
    let body: Body = serde_json::from_slice(raw)
        .map_err(|e| GoogleError::Other(format!("réponse google health illisible : {e}")))?;

    let key = camel_case(data_type);
    let mut total = 0.0;
    let mut found = false;
    for pt in body.rollup_data_points {
        if let Some(val) = pt.get(&key) {
            if let Some(n) = first_number(val) {
                total += n;
                found = true;
            }
        }
    }
    if !found {
        return Ok(None);
    }
    Ok(Some((total * 10.0).round() / 10.0))
}

fn first_number(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_by(|a, b| {
                let ka = a.to_lowercase().contains("kcal");
                let kb = b.to_lowercase().contains("kcal");
                kb.cmp(&ka).then_with(|| a.cmp(b))
            });
            for k in keys {
                if let Some(n) = first_number(&map[k]) {
                    return Some(n);
                }
            }
            None
        }
        _ => None,
    }
}

fn camel_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for (i, part) in s.split('-').enumerate() {
        if i == 0 {
            out.push_str(part);
        } else if let Some(first) = part.chars().next() {
            out.extend(first.to_uppercase());
            out.push_str(&part[first.len_utf8()..]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_rollup_correctly() {
        let raw = br#"{"rollupDataPoints":[{"totalCalories":{"kcalSum":1842.66}}]}"#;
        let v = sum_rollup(raw, TOTAL_CALORIES).unwrap();
        assert_eq!(v, Some(1842.7));
    }

    #[test]
    fn scope_constant_present() {
        assert!(LOGIN_SCOPES.contains("googlehealth.activity_and_fitness.readonly"));
    }
}

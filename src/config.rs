use std::env;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Config {
    pub addr: String,
    pub data_dir: PathBuf,
    pub google_client_id: String,
    pub google_client_secret: String,
    pub google_redirect_url: String,
    pub allowed_emails: String,
    pub session_secret: String,
}

impl Config {
    pub fn from_env() -> Self {
        let _ = dotenvy::dotenv();

        let raw_addr = env::var("ADDR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| ":8090".to_string());
        let addr = normalize_addr(&raw_addr);

        let data_dir = env::var("DATA_DIR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("./data"));

        let google_redirect_url = env::var("GOOGLE_REDIRECT_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                let port = addr.rsplit(':').next().unwrap_or("8090");
                format!("http://localhost:{port}/auth/google/callback")
            });

        Self {
            addr,
            data_dir,
            google_client_id: env::var("GOOGLE_CLIENT_ID").unwrap_or_default().trim().to_string(),
            google_client_secret: env::var("GOOGLE_CLIENT_SECRET").unwrap_or_default().trim().to_string(),
            google_redirect_url: google_redirect_url.trim().to_string(),
            allowed_emails: env::var("ALLOWED_EMAILS").unwrap_or_default(),
            session_secret: env::var("SESSION_SECRET").unwrap_or_default().trim().to_string(),
        }
    }

    pub fn google_configured(&self) -> bool {
        !self.google_client_id.is_empty() && !self.google_client_secret.is_empty()
    }

    pub fn secure_cookies(&self) -> bool {
        self.google_redirect_url.starts_with("https://")
    }
}

/// Convertit ":8090" (format Go hérité de la v1) en "0.0.0.0:8090" pour Tokio.
pub fn normalize_addr(raw: &str) -> String {
    let s = raw.trim();
    if s.starts_with(':') {
        format!("0.0.0.0{s}")
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_go_style_addr() {
        assert_eq!(normalize_addr(":8090"), "0.0.0.0:8090");
        assert_eq!(normalize_addr("127.0.0.1:8090"), "127.0.0.1:8090");
    }
}

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use reqwest::Client as HttpClient;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;
use tracing::warn;
use url::Url;

use crate::ciqual;
use crate::db::{food_key, now_ms, round1, Database, FoodItem};

const USER_AGENT: &str = "FitFood/2.0 (+https://fitfood.app; application personnelle de suivi calorique)";
const SEARCH_API: &str = "https://search.openfoodfacts.org/search";
const V2_SEARCH_API: &str = "https://fr.openfoodfacts.org/api/v2/search";
const PRODUCT_APIS: &[&str] = &[
    "https://world.openfoodfacts.org/api/v2/product",
    "https://fr.openfoodfacts.org/api/v2/product",
];
const FIELDS: &str = "code,product_name,product_name_fr,brands,image_front_small_url,serving_size,serving_quantity,nutriments";

const EAN_CACHE_TTL_MS: i64 = 30 * 24 * 3600 * 1000; // 30 jours
const SEARCH_CACHE_TTL_MS: i64 = 24 * 3600 * 1000; // 24 heures

#[derive(Debug, Error)]
pub enum FoodError {
    #[error("Produit introuvable sur Open Food Facts")]
    NotFound,
    #[error("Open Food Facts ne répond pas pour le moment")]
    Unavailable,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponse {
    pub query: String,
    pub results: Vec<FoodItem>,
    /// "local" | "ok" | "cached" | "stale" | "degraded"
    pub off_status: String,
}

pub fn valid_ean(ean: &str) -> bool {
    (8..=14).contains(&ean.len()) && ean.bytes().all(|b| b.is_ascii_digit())
}

pub struct FoodService {
    http: HttpClient,
    db: Arc<Database>,
}

impl FoodService {
    pub fn new(db: Arc<Database>) -> Self {
        let http = HttpClient::builder()
            .timeout(Duration::from_secs(7))
            .connect_timeout(Duration::from_secs(4))
            .pool_idle_timeout(Duration::from_secs(60))
            .user_agent(USER_AGENT)
            .build()
            .expect("http client");
        Self { http, db }
    }

    /// Recherche multi-niveaux anti-502 :
    /// 1. Aliments perso + favoris + récents de l'utilisateur (0 ms)
    /// 2. Base française Ciqual embarquée (0 ms)
    /// 3. Cache persistant SQLite + Search-a-licious (Elasticsearch OFF) + fallback API v2
    /// Ne renvoie JAMAIS de 502 bloquant : en cas de panne OFF, renvoie les résultats locaux + offStatus="degraded".
    pub async fn search(&self, uid: &str, query: &str, include_off: bool) -> SearchResponse {
        let trimmed = query.trim();
        let tokens = ciqual::tokenize(trimmed);
        let fav_keys = self.db.favorite_keys(uid).unwrap_or_default();

        let mut results: Vec<FoodItem> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();

        // 1) Aliments perso de l'utilisateur
        if let Ok(customs) = self.db.list_custom_foods(uid) {
            let mut matched: Vec<(i32, FoodItem)> = customs
                .into_iter()
                .filter_map(|c| {
                    let hay = format!("{} {}", c.name, c.brand);
                    let score = ciqual::score_match(&hay, &tokens)?;
                    Some((
                        score,
                        FoodItem {
                            key: c.id.clone(),
                            ean: c.id,
                            name: c.name,
                            brand: if c.brand.is_empty() {
                                "Mon aliment".into()
                            } else {
                                c.brand
                            },
                            image: String::new(),
                            kcal_100g: c.kcal_100g,
                            protein_100g: c.protein_100g,
                            carbs_100g: c.carbs_100g,
                            fat_100g: c.fat_100g,
                            serving_grams: c.serving_grams,
                            serving_size: c.serving_size,
                            source: "custom".into(),
                            is_favorite: c.is_favorite,
                        },
                    ))
                })
                .collect();
            matched.sort_by(|a, b| b.0.cmp(&a.0));
            for (_, item) in matched.into_iter().take(6) {
                if seen.insert(item.key.clone()) {
                    results.push(item);
                }
            }
        }

        // 2) Favoris & récents de l'utilisateur
        if let Ok((favs, recents)) = self.db.list_favorites_and_recents(uid) {
            for item in favs.into_iter().chain(recents.into_iter()) {
                let hay = format!("{} {}", item.name, item.brand);
                if ciqual::score_match(&hay, &tokens).is_some() && seen.insert(item.key.clone()) {
                    results.push(item);
                }
            }
        }

        // 3) Base française Ciqual intégrée
        for mut item in ciqual::search(trimmed, 8) {
            item.is_favorite = fav_keys.contains(&item.key);
            if seen.insert(item.key.clone()) {
                results.push(item);
            }
        }

        if !include_off || trimmed.chars().count() < 2 {
            return SearchResponse {
                query: trimmed.to_string(),
                results,
                off_status: "local".into(),
            };
        }

        // 4) Open Food Facts (cache SQLite → Search-a-licious → fallback v2 → stale cache)
        let norm_q = ciqual::fold_str(trimmed);
        let (off_items, off_status) = self.search_off_resilient(trimmed, &norm_q).await;
        for mut item in off_items {
            item.is_favorite = fav_keys.contains(&item.key);
            if seen.insert(item.key.clone()) {
                results.push(item);
            }
        }

        SearchResponse {
            query: trimmed.to_string(),
            results,
            off_status,
        }
    }

    async fn search_off_resilient(&self, raw_q: &str, norm_q: &str) -> (Vec<FoodItem>, String) {
        let now = now_ms();
        let cached = self.db.get_off_search_cache(norm_q);
        if let Some((ref payload, cached_at)) = cached {
            if now - cached_at < SEARCH_CACHE_TTL_MS {
                if let Ok(items) = serde_json::from_str::<Vec<FoodItem>>(payload) {
                    return (items, "cached".into());
                }
            }
        }

        // Tentative 1 : Search-a-licious (Elasticsearch rapide)
        match self.fetch_search_a_licious(raw_q).await {
            Ok(items) => {
                if let Ok(json) = serde_json::to_string(&items) {
                    self.db.set_off_search_cache(norm_q, &json);
                }
                return (items, "ok".into());
            }
            Err(e) => warn!("OFF search-a-licious échec ({raw_q}) : {e}"),
        }

        // Tentative 2 : courte pause puis fallback API v2 fr.openfoodfacts.org
        tokio::time::sleep(Duration::from_millis(250)).await;
        match self.fetch_v2_search(raw_q).await {
            Ok(items) => {
                if let Ok(json) = serde_json::to_string(&items) {
                    self.db.set_off_search_cache(norm_q, &json);
                }
                return (items, "ok".into());
            }
            Err(e) => warn!("OFF v2 search échec ({raw_q}) : {e}"),
        }

        // Fallback sur cache périmé s'il existe
        if let Some((payload, _)) = cached {
            if let Ok(items) = serde_json::from_str::<Vec<FoodItem>>(&payload) {
                return (items, "stale".into());
            }
        }

        (Vec::new(), "degraded".into())
    }

    async fn fetch_search_a_licious(&self, q: &str) -> Result<Vec<FoodItem>, String> {
        let mut u = Url::parse(SEARCH_API).map_err(|e| e.to_string())?;
        u.query_pairs_mut()
            .append_pair("q", q)
            .append_pair("langs", "fr")
            .append_pair("page_size", "20")
            .append_pair("fields", FIELDS);

        let resp = self
            .http
            .get(u)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        let body: SearchALiciousResp = resp.json().await.map_err(|e| e.to_string())?;
        let mut out = Vec::with_capacity(body.hits.len());
        for p in body.hits {
            if let Some(f) = p.to_food() {
                out.push(f);
            }
        }
        Ok(out)
    }

    async fn fetch_v2_search(&self, q: &str) -> Result<Vec<FoodItem>, String> {
        let mut u = Url::parse(V2_SEARCH_API).map_err(|e| e.to_string())?;
        u.query_pairs_mut()
            .append_pair("search_terms", q)
            .append_pair("page_size", "20")
            .append_pair("lc", "fr")
            .append_pair("fields", FIELDS);

        let resp = self
            .http
            .get(u)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        let body: V2SearchResp = resp.json().await.map_err(|e| e.to_string())?;
        let mut out = Vec::with_capacity(body.products.len());
        for p in body.products {
            if let Some(f) = p.to_food() {
                out.push(f);
            }
        }
        Ok(out)
    }

    pub async fn by_ean(&self, uid: &str, ean: &str) -> Result<FoodItem, FoodError> {
        let fav_keys = self.db.favorite_keys(uid).unwrap_or_default();
        let now = now_ms();
        let cached = self.db.get_off_ean_cache(ean);
        if let Some((ref payload, cached_at)) = cached {
            if now - cached_at < EAN_CACHE_TTL_MS {
                if let Ok(mut f) = serde_json::from_str::<FoodItem>(payload) {
                    f.is_favorite = fav_keys.contains(&f.key);
                    return Ok(f);
                }
            }
        }

        let mut last_not_found = false;
        for base in PRODUCT_APIS {
            let url = format!("{base}/{ean}?fields={FIELDS}");
            match self.fetch_ean_from(&url, ean).await {
                Ok(mut f) => {
                    if let Ok(json) = serde_json::to_string(&f) {
                        self.db.set_off_ean_cache(ean, &json);
                    }
                    f.is_favorite = fav_keys.contains(&f.key);
                    return Ok(f);
                }
                Err(FoodError::NotFound) => {
                    last_not_found = true;
                    break;
                }
                Err(FoodError::Unavailable) => {
                    warn!("OFF EAN {ean} indisponible sur {base}");
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
            }
        }

        if let Some((payload, _)) = cached {
            if let Ok(mut f) = serde_json::from_str::<FoodItem>(&payload) {
                f.is_favorite = fav_keys.contains(&f.key);
                return Ok(f);
            }
        }

        if last_not_found {
            Err(FoodError::NotFound)
        } else {
            Err(FoodError::Unavailable)
        }
    }

    async fn fetch_ean_from(&self, url: &str, ean: &str) -> Result<FoodItem, FoodError> {
        let resp = self
            .http
            .get(url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|_| FoodError::Unavailable)?;

        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(FoodError::NotFound);
        }
        if !resp.status().is_success() {
            return Err(FoodError::Unavailable);
        }
        let body: V2ProductResp = resp.json().await.map_err(|_| FoodError::Unavailable)?;
        if body.status != 1 {
            return Err(FoodError::NotFound);
        }
        let mut p = body.product.ok_or(FoodError::NotFound)?;
        if p.code.is_empty() {
            p.code = ean.to_string();
        }
        p.to_food().ok_or(FoodError::NotFound)
    }
}

#[derive(Deserialize)]
struct SearchALiciousResp {
    #[serde(default)]
    hits: Vec<OffProduct>,
}

#[derive(Deserialize)]
struct V2SearchResp {
    #[serde(default)]
    products: Vec<OffProduct>,
}

#[derive(Deserialize)]
struct V2ProductResp {
    #[serde(default)]
    status: i32,
    product: Option<OffProduct>,
}

#[derive(Deserialize)]
struct OffProduct {
    #[serde(default)]
    code: String,
    #[serde(default)]
    product_name: String,
    #[serde(default)]
    product_name_fr: String,
    #[serde(default)]
    brands: Value,
    #[serde(default)]
    image_front_small_url: String,
    #[serde(default)]
    serving_size: String,
    #[serde(default)]
    serving_quantity: Value,
    #[serde(default)]
    nutriments: serde_json::Map<String, Value>,
}

impl OffProduct {
    fn to_food(self) -> Option<FoodItem> {
        let kcal = val_to_f64(self.nutriments.get("energy-kcal_100g")).or_else(|| {
            val_to_f64(self.nutriments.get("energy_100g")).map(|kj| kj / 4.184)
        })?;
        if !kcal.is_finite() || kcal < 0.0 || kcal > 1200.0 {
            return None;
        }
        let protein = val_to_f64(self.nutriments.get("proteins_100g")).unwrap_or(0.0).clamp(0.0, 100.0);
        let carbs = val_to_f64(self.nutriments.get("carbohydrates_100g")).unwrap_or(0.0).clamp(0.0, 100.0);
        let fat = val_to_f64(self.nutriments.get("fat_100g")).unwrap_or(0.0).clamp(0.0, 100.0);

        let name = if !self.product_name_fr.trim().is_empty() {
            self.product_name_fr.trim().to_string()
        } else if !self.product_name.trim().is_empty() {
            self.product_name.trim().to_string()
        } else if !self.code.is_empty() {
            format!("Produit {}", self.code)
        } else {
            return None;
        };

        let brand = extract_brand(&self.brands);
        let serving_grams = val_to_f64(Some(&self.serving_quantity)).filter(|v| *v > 0.0 && *v <= 2000.0);
        let key = food_key(&self.code, &name, &brand);

        Some(FoodItem {
            key,
            ean: self.code,
            name,
            brand,
            image: self.image_front_small_url,
            kcal_100g: round1(kcal),
            protein_100g: round1(protein),
            carbs_100g: round1(carbs),
            fat_100g: round1(fat),
            serving_grams,
            serving_size: self.serving_size.trim().to_string(),
            source: "off".into(),
            is_favorite: false,
        })
    }
}

fn extract_brand(v: &Value) -> String {
    let raw = match v {
        Value::String(s) => s.split(',').next().unwrap_or("").trim(),
        Value::Array(arr) => arr
            .first()
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim(),
        _ => "",
    };
    // Search-a-licious préfixe parfois les marques par un code langue ("xx:Netto", "fr:Danone").
    let bytes = raw.as_bytes();
    if bytes.len() > 3 && bytes[0].is_ascii_lowercase() && bytes[1].is_ascii_lowercase() && bytes[2] == b':' {
        raw[3..].trim().to_string()
    } else {
        raw.to_string()
    }
}

fn val_to_f64(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().replace(',', ".").parse::<f64>().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_off_product_with_macros_and_array_brands() {
        let json = serde_json::json!({
            "code": "3017620422003",
            "product_name_fr": "Skyr Nature",
            "brands": ["xx:Siggi's", "Autre"],
            "serving_size": "150 g",
            "serving_quantity": "150",
            "nutriments": {
                "energy-kcal_100g": 62.4,
                "proteins_100g": 10.2,
                "carbohydrates_100g": 4.0,
                "fat_100g": 0.2
            }
        });
        let p: OffProduct = serde_json::from_value(json).unwrap();
        let f = p.to_food().unwrap();
        assert_eq!(f.name, "Skyr Nature");
        assert_eq!(f.brand, "Siggi's");
        assert_eq!(f.kcal_100g, 62.4);
        assert_eq!(f.protein_100g, 10.2);
        assert_eq!(f.serving_grams, Some(150.0));
    }

    #[test]
    fn validates_ean() {
        assert!(valid_ean("3017620422003"));
        assert!(!valid_ean("1234"));
        assert!(!valid_ean("301762042200X"));
    }
}

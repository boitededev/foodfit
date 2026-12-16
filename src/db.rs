use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Mutex;

use chrono::{Duration, NaiveDate, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const DEFAULT_DEFICIT_GOAL: i64 = 700;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSettings {
    pub deficit_goal: i64,
    pub weight: Option<f64>,
    pub height: Option<f64>,
    pub age: Option<i64>,
    pub sex: Option<String>,
    pub activity: f64,
    pub macro_mode: String, // "auto" | "custom"
    pub protein_goal: Option<i64>,
    pub carbs_goal: Option<i64>,
    pub fat_goal: Option<i64>,
    pub accent: String,
    pub theme: String, // "system" | "light" | "dark"
    pub updated_at: i64,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            deficit_goal: DEFAULT_DEFICIT_GOAL,
            weight: None,
            height: None,
            age: None,
            sex: None,
            activity: 1.2,
            macro_mode: "auto".into(),
            protein_goal: None,
            carbs_goal: None,
            fat_goal: None,
            accent: "#3da682".into(),
            theme: "system".into(),
            updated_at: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub date: String,
    pub meal: String,
    pub ean: String,
    pub name: String,
    pub brand: String,
    pub grams: f64,
    pub kcal: f64,
    pub kcal_100g: f64,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    pub protein_100g: f64,
    pub carbs_100g: f64,
    pub fat_100g: f64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewEntry {
    pub id: Option<String>,
    pub date: String,
    pub meal: String,
    #[serde(default)]
    pub ean: String,
    pub name: String,
    #[serde(default)]
    pub brand: String,
    #[serde(default)]
    pub image: String,
    pub grams: f64,
    pub kcal_100g: f64,
    #[serde(default)]
    pub protein_100g: f64,
    #[serde(default)]
    pub carbs_100g: f64,
    #[serde(default)]
    pub fat_100g: f64,
    #[serde(default)]
    pub serving_grams: Option<f64>,
    #[serde(default)]
    pub serving_size: Option<String>,
    /// Optionnel : saisie rapide directe (kcal / macros déjà calculées pour la portion)
    #[serde(default)]
    pub quick: bool,
    #[serde(default)]
    pub kcal: Option<f64>,
    #[serde(default)]
    pub protein: Option<f64>,
    #[serde(default)]
    pub carbs: Option<f64>,
    #[serde(default)]
    pub fat: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateEntry {
    pub grams: Option<f64>,
    pub meal: Option<String>,
    pub name: Option<String>,
    pub kcal: Option<f64>,
    pub protein: Option<f64>,
    pub carbs: Option<f64>,
    pub fat: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyBurn {
    pub date: String,
    pub manual_kcal: Option<f64>,
    pub google_total_kcal: Option<f64>,
    pub google_active_kcal: Option<f64>,
    pub google_fetched_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeightLog {
    pub date: String,
    pub weight_kg: f64,
    pub note: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomFood {
    pub id: String,
    pub name: String,
    pub brand: String,
    pub kcal_100g: f64,
    pub protein_100g: f64,
    pub carbs_100g: f64,
    pub fat_100g: f64,
    pub serving_grams: Option<f64>,
    pub serving_size: String,
    pub is_favorite: bool,
    pub use_count: i64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomFoodInput {
    pub name: String,
    #[serde(default)]
    pub brand: String,
    pub kcal_100g: f64,
    #[serde(default)]
    pub protein_100g: f64,
    #[serde(default)]
    pub carbs_100g: f64,
    #[serde(default)]
    pub fat_100g: f64,
    #[serde(default)]
    pub serving_grams: Option<f64>,
    #[serde(default)]
    pub serving_size: String,
    #[serde(default)]
    pub is_favorite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FoodItem {
    pub key: String,
    pub ean: String,
    pub name: String,
    pub brand: String,
    pub image: String,
    pub kcal_100g: f64,
    pub protein_100g: f64,
    pub carbs_100g: f64,
    pub fat_100g: f64,
    pub serving_grams: Option<f64>,
    pub serving_size: String,
    pub source: String, // "custom" | "favorite" | "recent" | "ciqual" | "off"
    pub is_favorite: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayBundle {
    pub date: String,
    pub entries: Vec<Entry>,
    pub burn: DailyBurn,
    pub yesterday_meals: HashMap<String, usize>,
    pub streak: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrendDay {
    pub date: String,
    pub consumed_kcal: f64,
    pub burned_kcal: Option<f64>,
    pub deficit: Option<f64>,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    pub entry_count: usize,
    pub weight_kg: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrendsResponse {
    pub days: Vec<TrendDay>,
    pub weights: Vec<WeightLog>,
    pub avg_consumed: f64,
    pub avg_burned: Option<f64>,
    pub avg_deficit: Option<f64>,
    pub avg_protein: f64,
    pub avg_carbs: f64,
    pub avg_fat: f64,
    pub logged_days: usize,
    pub weight_delta: Option<f64>,
    pub latest_weight: Option<WeightLog>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportV1Payload {
    pub goal: Option<i64>,
    pub profile: Option<ImportV1Profile>,
    #[serde(default)]
    pub days: HashMap<String, ImportV1Day>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ImportV1Profile {
    pub weight: Option<f64>,
    pub height: Option<f64>,
    pub age: Option<i64>,
    pub sex: Option<String>,
    pub activity: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportV1Day {
    #[serde(default)]
    pub entries: Vec<ImportV1Entry>,
    pub manual_burned: Option<f64>,
    pub google: Option<ImportV1Google>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportV1Entry {
    pub id: Option<String>,
    #[serde(default)]
    pub ean: String,
    pub name: String,
    #[serde(default)]
    pub brand: String,
    #[serde(default)]
    pub kcal100g: f64,
    #[serde(default = "default_100")]
    pub grams: f64,
    #[serde(default)]
    pub kcal: f64,
    #[serde(default = "default_meal")]
    pub meal: String,
    pub at: Option<i64>,
}

fn default_100() -> f64 { 100.0 }
fn default_meal() -> String { "lunch".into() }

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportV1Google {
    pub total_kcal: Option<f64>,
    pub active_kcal: Option<f64>,
    pub fetched_at: Option<i64>,
}

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(data_dir: &Path) -> rusqlite::Result<Self> {
        fs::create_dir_all(data_dir).ok();
        let path = data_dir.join("fitfood.db");
        let conn = Connection::open(path)?;
        // Indispensable avec `read_only: true` dans compose.yml (évite /tmp pour les tables temporaires SQLite)
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA temp_store = MEMORY;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> rusqlite::Result<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS user_settings (
                user_id TEXT PRIMARY KEY,
                deficit_goal INTEGER NOT NULL DEFAULT 700,
                weight_kg REAL,
                height_cm REAL,
                age INTEGER,
                sex TEXT,
                activity REAL NOT NULL DEFAULT 1.2,
                macro_mode TEXT NOT NULL DEFAULT 'auto',
                protein_goal INTEGER,
                carbs_goal INTEGER,
                fat_goal INTEGER,
                accent TEXT NOT NULL DEFAULT '#3da682',
                theme TEXT NOT NULL DEFAULT 'system',
                updated_at INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS entries (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL,
                date TEXT NOT NULL,
                meal TEXT NOT NULL,
                ean TEXT NOT NULL DEFAULT '',
                name TEXT NOT NULL,
                brand TEXT NOT NULL DEFAULT '',
                grams REAL NOT NULL,
                kcal REAL NOT NULL,
                kcal_100g REAL NOT NULL,
                protein REAL NOT NULL DEFAULT 0,
                carbs REAL NOT NULL DEFAULT 0,
                fat REAL NOT NULL DEFAULT 0,
                protein_100g REAL NOT NULL DEFAULT 0,
                carbs_100g REAL NOT NULL DEFAULT 0,
                fat_100g REAL NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_entries_user_date ON entries(user_id, date);

            CREATE TABLE IF NOT EXISTS daily_burn (
                user_id TEXT NOT NULL,
                date TEXT NOT NULL,
                manual_kcal REAL,
                google_total_kcal REAL,
                google_active_kcal REAL,
                google_fetched_at INTEGER,
                updated_at INTEGER NOT NULL,
                PRIMARY KEY (user_id, date)
            );

            CREATE TABLE IF NOT EXISTS weights (
                user_id TEXT NOT NULL,
                date TEXT NOT NULL,
                weight_kg REAL NOT NULL,
                note TEXT NOT NULL DEFAULT '',
                updated_at INTEGER NOT NULL,
                PRIMARY KEY (user_id, date)
            );

            CREATE TABLE IF NOT EXISTS custom_foods (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL,
                name TEXT NOT NULL,
                brand TEXT NOT NULL DEFAULT '',
                kcal_100g REAL NOT NULL,
                protein_100g REAL NOT NULL DEFAULT 0,
                carbs_100g REAL NOT NULL DEFAULT 0,
                fat_100g REAL NOT NULL DEFAULT 0,
                serving_grams REAL,
                serving_size TEXT NOT NULL DEFAULT '',
                is_favorite INTEGER NOT NULL DEFAULT 0,
                use_count INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_custom_foods_user ON custom_foods(user_id);

            CREATE TABLE IF NOT EXISTS user_food_prefs (
                user_id TEXT NOT NULL,
                food_key TEXT NOT NULL,
                ean TEXT NOT NULL DEFAULT '',
                name TEXT NOT NULL,
                brand TEXT NOT NULL DEFAULT '',
                image TEXT NOT NULL DEFAULT '',
                kcal_100g REAL NOT NULL,
                protein_100g REAL NOT NULL DEFAULT 0,
                carbs_100g REAL NOT NULL DEFAULT 0,
                fat_100g REAL NOT NULL DEFAULT 0,
                serving_grams REAL,
                serving_size TEXT NOT NULL DEFAULT '',
                is_favorite INTEGER NOT NULL DEFAULT 0,
                use_count INTEGER NOT NULL DEFAULT 0,
                last_used_at INTEGER NOT NULL,
                PRIMARY KEY (user_id, food_key)
            );
            CREATE INDEX IF NOT EXISTS idx_food_prefs_user ON user_food_prefs(user_id, is_favorite, last_used_at);

            CREATE TABLE IF NOT EXISTS off_cache_ean (
                ean TEXT PRIMARY KEY,
                payload TEXT NOT NULL,
                cached_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS off_cache_search (
                query_norm TEXT PRIMARY KEY,
                payload TEXT NOT NULL,
                cached_at INTEGER NOT NULL
            );",
        )
    }

    // ---- Settings ----

    pub fn get_settings(&self, uid: &str) -> rusqlite::Result<UserSettings> {
        let conn = self.conn.lock().unwrap();
        let row = conn
            .query_row(
                "SELECT deficit_goal, weight_kg, height_cm, age, sex, activity,
                        macro_mode, protein_goal, carbs_goal, fat_goal, accent, theme, updated_at
                 FROM user_settings WHERE user_id = ?1",
                params![uid],
                |r| {
                    Ok(UserSettings {
                        deficit_goal: r.get(0)?,
                        weight: r.get(1)?,
                        height: r.get(2)?,
                        age: r.get(3)?,
                        sex: r.get(4)?,
                        activity: r.get(5)?,
                        macro_mode: r.get(6)?,
                        protein_goal: r.get(7)?,
                        carbs_goal: r.get(8)?,
                        fat_goal: r.get(9)?,
                        accent: r.get(10)?,
                        theme: r.get(11)?,
                        updated_at: r.get(12)?,
                    })
                },
            )
            .optional()?;
        Ok(row.unwrap_or_default())
    }

    pub fn save_settings(&self, uid: &str, mut s: UserSettings) -> rusqlite::Result<UserSettings> {
        s.deficit_goal = s.deficit_goal.clamp(0, 3000);
        s.weight = s.weight.filter(|w| w.is_finite() && *w >= 30.0 && *w <= 300.0);
        s.height = s.height.filter(|h| h.is_finite() && *h >= 100.0 && *h <= 250.0);
        s.age = s.age.filter(|a| *a >= 12 && *a <= 110);
        s.sex = s.sex.filter(|x| x == "male" || x == "female");
        if ![1.2, 1.375, 1.55, 1.725].contains(&s.activity) {
            s.activity = 1.2;
        }
        if s.macro_mode != "custom" {
            s.macro_mode = "auto".into();
        }
        if !["system", "light", "dark"].contains(&s.theme.as_str()) {
            s.theme = "system".into();
        }
        if !s.accent.starts_with('#') || s.accent.len() != 7 {
            s.accent = "#3da682".into();
        }
        s.updated_at = now_ms();

        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO user_settings
                (user_id, deficit_goal, weight_kg, height_cm, age, sex, activity,
                 macro_mode, protein_goal, carbs_goal, fat_goal, accent, theme, updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)
             ON CONFLICT(user_id) DO UPDATE SET
                deficit_goal=excluded.deficit_goal,
                weight_kg=excluded.weight_kg,
                height_cm=excluded.height_cm,
                age=excluded.age,
                sex=excluded.sex,
                activity=excluded.activity,
                macro_mode=excluded.macro_mode,
                protein_goal=excluded.protein_goal,
                carbs_goal=excluded.carbs_goal,
                fat_goal=excluded.fat_goal,
                accent=excluded.accent,
                theme=excluded.theme,
                updated_at=excluded.updated_at",
            params![
                uid,
                s.deficit_goal,
                s.weight,
                s.height,
                s.age,
                s.sex,
                s.activity,
                s.macro_mode,
                s.protein_goal,
                s.carbs_goal,
                s.fat_goal,
                s.accent,
                s.theme,
                s.updated_at,
            ],
        )?;
        Ok(s)
    }

    // ---- Entries ----

    pub fn get_day(&self, uid: &str, date: &str) -> rusqlite::Result<DayBundle> {
        let conn = self.conn.lock().unwrap();
        let entries = query_entries_for_date(&conn, uid, date)?;
        let burn = query_burn_for_date(&conn, uid, date)?;

        let mut yesterday_meals = HashMap::new();
        let mut streak = 0usize;
        if let Ok(d) = NaiveDate::parse_from_str(date, "%Y-%m-%d") {
            let yday = (d - Duration::days(1)).format("%Y-%m-%d").to_string();
            let mut stmt = conn.prepare(
                "SELECT meal, COUNT(*) FROM entries WHERE user_id = ?1 AND date = ?2 GROUP BY meal",
            )?;
            let rows = stmt.query_map(params![uid, yday], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as usize))
            })?;
            for r in rows.flatten() {
                yesterday_meals.insert(r.0, r.1);
            }
            drop(stmt);

            // Série de jours consécutifs enregistrés (jusqu'à date, ou hier si rien encore aujourd'hui)
            let mut dstmt = conn.prepare(
                "SELECT DISTINCT date FROM entries WHERE user_id = ?1 AND date <= ?2 ORDER BY date DESC LIMIT 90",
            )?;
            let dates: std::collections::HashSet<String> = dstmt
                .query_map(params![uid, date], |r| r.get::<_, String>(0))?
                .flatten()
                .collect();
            let mut cursor = if dates.contains(date) {
                d
            } else {
                d - Duration::days(1)
            };
            while dates.contains(&cursor.format("%Y-%m-%d").to_string()) {
                streak += 1;
                cursor -= Duration::days(1);
            }
        }

        Ok(DayBundle {
            date: date.to_string(),
            entries,
            burn,
            yesterday_meals,
            streak,
        })
    }

    pub fn add_entry(&self, uid: &str, input: NewEntry) -> rusqlite::Result<Entry> {
        let now = now_ms();
        let id = input
            .id
            .filter(|s| !s.trim().is_empty() && s.len() <= 64)
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let meal = normalize_meal(&input.meal);
        let grams = if input.quick {
            input.grams.max(0.0)
        } else {
            input.grams.clamp(1.0, 10000.0)
        };

        let (kcal, protein, carbs, fat, kcal_100g, p100, c100, f100) = if input.quick {
            let k = round1(input.kcal.unwrap_or(input.kcal_100g).max(0.0));
            let p = round1(input.protein.unwrap_or(0.0).max(0.0));
            let c = round1(input.carbs.unwrap_or(0.0).max(0.0));
            let f = round1(input.fat.unwrap_or(0.0).max(0.0));
            (k, p, c, f, k, p, c, f)
        } else {
            let factor = grams / 100.0;
            let k100 = input.kcal_100g.max(0.0);
            let p100 = input.protein_100g.max(0.0);
            let c100 = input.carbs_100g.max(0.0);
            let f100 = input.fat_100g.max(0.0);
            (
                round1(k100 * factor),
                round1(p100 * factor),
                round1(c100 * factor),
                round1(f100 * factor),
                round1(k100),
                round1(p100),
                round1(c100),
                round1(f100),
            )
        };

        let entry = Entry {
            id: id.clone(),
            date: input.date.clone(),
            meal,
            ean: input.ean.clone(),
            name: input.name.trim().to_string(),
            brand: input.brand.trim().to_string(),
            grams: round1(grams),
            kcal,
            kcal_100g,
            protein,
            carbs,
            fat,
            protein_100g: p100,
            carbs_100g: c100,
            fat_100g: f100,
            created_at: now,
            updated_at: now,
        };

        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO entries
                (id, user_id, date, meal, ean, name, brand, grams, kcal, kcal_100g,
                 protein, carbs, fat, protein_100g, carbs_100g, fat_100g, created_at, updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18)",
            params![
                entry.id,
                uid,
                entry.date,
                entry.meal,
                entry.ean,
                entry.name,
                entry.brand,
                entry.grams,
                entry.kcal,
                entry.kcal_100g,
                entry.protein,
                entry.carbs,
                entry.fat,
                entry.protein_100g,
                entry.carbs_100g,
                entry.fat_100g,
                entry.created_at,
                entry.updated_at,
            ],
        )?;

        if !input.quick && !entry.name.is_empty() {
            let key = food_key(&entry.ean, &entry.name, &entry.brand);
            let _ = conn.execute(
                "INSERT INTO user_food_prefs
                    (user_id, food_key, ean, name, brand, image, kcal_100g, protein_100g, carbs_100g, fat_100g,
                     serving_grams, serving_size, is_favorite, use_count, last_used_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,0,1,?13)
                 ON CONFLICT(user_id, food_key) DO UPDATE SET
                    name=excluded.name,
                    brand=excluded.brand,
                    image=CASE WHEN excluded.image != '' THEN excluded.image ELSE user_food_prefs.image END,
                    kcal_100g=excluded.kcal_100g,
                    protein_100g=excluded.protein_100g,
                    carbs_100g=excluded.carbs_100g,
                    fat_100g=excluded.fat_100g,
                    serving_grams=COALESCE(excluded.serving_grams, user_food_prefs.serving_grams),
                    serving_size=CASE WHEN excluded.serving_size != '' THEN excluded.serving_size ELSE user_food_prefs.serving_size END,
                    use_count=user_food_prefs.use_count + 1,
                    last_used_at=excluded.last_used_at",
                params![
                    uid,
                    key,
                    entry.ean,
                    entry.name,
                    entry.brand,
                    input.image,
                    entry.kcal_100g,
                    entry.protein_100g,
                    entry.carbs_100g,
                    entry.fat_100g,
                    input.serving_grams,
                    input.serving_size.unwrap_or_default(),
                    now,
                ],
            );
        }

        Ok(entry)
    }

    pub fn update_entry(&self, uid: &str, id: &str, patch: UpdateEntry) -> rusqlite::Result<Option<Entry>> {
        let conn = self.conn.lock().unwrap();
        let mut entry = match conn
            .query_row(
                "SELECT id, date, meal, ean, name, brand, grams, kcal, kcal_100g,
                        protein, carbs, fat, protein_100g, carbs_100g, fat_100g, created_at, updated_at
                 FROM entries WHERE id = ?1 AND user_id = ?2",
                params![id, uid],
                row_to_entry,
            )
            .optional()?
        {
            Some(e) => e,
            None => return Ok(None),
        };

        if let Some(m) = patch.meal {
            entry.meal = normalize_meal(&m);
        }
        if let Some(n) = patch.name {
            let trimmed = n.trim();
            if !trimmed.is_empty() {
                entry.name = trimmed.to_string();
            }
        }
        if let Some(g) = patch.grams {
            if g > 0.0 && entry.grams > 0.0 {
                entry.grams = round1(g.clamp(1.0, 10000.0));
                let factor = entry.grams / 100.0;
                entry.kcal = round1(entry.kcal_100g * factor);
                entry.protein = round1(entry.protein_100g * factor);
                entry.carbs = round1(entry.carbs_100g * factor);
                entry.fat = round1(entry.fat_100g * factor);
            }
        }
        if let Some(k) = patch.kcal {
            entry.kcal = round1(k.max(0.0));
        }
        if let Some(p) = patch.protein {
            entry.protein = round1(p.max(0.0));
        }
        if let Some(c) = patch.carbs {
            entry.carbs = round1(c.max(0.0));
        }
        if let Some(f) = patch.fat {
            entry.fat = round1(f.max(0.0));
        }
        entry.updated_at = now_ms();

        conn.execute(
            "UPDATE entries
             SET meal=?1, name=?2, grams=?3, kcal=?4, protein=?5, carbs=?6, fat=?7, updated_at=?8
             WHERE id=?9 AND user_id=?10",
            params![
                entry.meal,
                entry.name,
                entry.grams,
                entry.kcal,
                entry.protein,
                entry.carbs,
                entry.fat,
                entry.updated_at,
                entry.id,
                uid,
            ],
        )?;
        Ok(Some(entry))
    }

    pub fn delete_entry(&self, uid: &str, id: &str) -> rusqlite::Result<Option<Entry>> {
        let conn = self.conn.lock().unwrap();
        let entry = conn
            .query_row(
                "SELECT id, date, meal, ean, name, brand, grams, kcal, kcal_100g,
                        protein, carbs, fat, protein_100g, carbs_100g, fat_100g, created_at, updated_at
                 FROM entries WHERE id = ?1 AND user_id = ?2",
                params![id, uid],
                row_to_entry,
            )
            .optional()?;
        if entry.is_some() {
            conn.execute("DELETE FROM entries WHERE id = ?1 AND user_id = ?2", params![id, uid])?;
        }
        Ok(entry)
    }

    pub fn copy_meal(
        &self,
        uid: &str,
        from_date: &str,
        from_meal: &str,
        to_date: &str,
        to_meal: &str,
    ) -> rusqlite::Result<Vec<Entry>> {
        let conn = self.conn.lock().unwrap();
        let src_meal = normalize_meal(from_meal);
        let dst_meal = normalize_meal(to_meal);
        let mut stmt = conn.prepare(
            "SELECT id, date, meal, ean, name, brand, grams, kcal, kcal_100g,
                    protein, carbs, fat, protein_100g, carbs_100g, fat_100g, created_at, updated_at
             FROM entries WHERE user_id = ?1 AND date = ?2 AND meal = ?3 ORDER BY created_at ASC",
        )?;
        let src: Vec<Entry> = stmt
            .query_map(params![uid, from_date, src_meal], row_to_entry)?
            .collect::<Result<_, _>>()?;
        drop(stmt);

        let mut created = Vec::with_capacity(src.len());
        let base_now = now_ms();
        for (idx, mut e) in src.into_iter().enumerate() {
            e.id = Uuid::new_v4().to_string();
            e.date = to_date.to_string();
            e.meal = dst_meal.clone();
            e.created_at = base_now + idx as i64;
            e.updated_at = e.created_at;
            conn.execute(
                "INSERT INTO entries
                    (id, user_id, date, meal, ean, name, brand, grams, kcal, kcal_100g,
                     protein, carbs, fat, protein_100g, carbs_100g, fat_100g, created_at, updated_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18)",
                params![
                    e.id, uid, e.date, e.meal, e.ean, e.name, e.brand, e.grams, e.kcal, e.kcal_100g,
                    e.protein, e.carbs, e.fat, e.protein_100g, e.carbs_100g, e.fat_100g,
                    e.created_at, e.updated_at
                ],
            )?;
            created.push(e);
        }
        Ok(created)
    }

    // ---- Burn ----

    pub fn set_manual_burn(&self, uid: &str, date: &str, kcal: Option<f64>) -> rusqlite::Result<DailyBurn> {
        let val = kcal.filter(|v| v.is_finite() && *v > 0.0).map(|v| v.round());
        let now = now_ms();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO daily_burn (user_id, date, manual_kcal, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(user_id, date) DO UPDATE SET
                manual_kcal = excluded.manual_kcal,
                updated_at = excluded.updated_at",
            params![uid, date, val, now],
        )?;
        query_burn_for_date(&conn, uid, date)
    }

    pub fn save_google_burn(
        &self,
        uid: &str,
        date: &str,
        total_kcal: Option<f64>,
        active_kcal: Option<f64>,
    ) -> rusqlite::Result<DailyBurn> {
        let now = now_ms();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO daily_burn (user_id, date, google_total_kcal, google_active_kcal, google_fetched_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)
             ON CONFLICT(user_id, date) DO UPDATE SET
                google_total_kcal = COALESCE(excluded.google_total_kcal, daily_burn.google_total_kcal),
                google_active_kcal = COALESCE(excluded.google_active_kcal, daily_burn.google_active_kcal),
                google_fetched_at = excluded.google_fetched_at,
                updated_at = excluded.updated_at",
            params![uid, date, total_kcal, active_kcal, now],
        )?;
        query_burn_for_date(&conn, uid, date)
    }

    // ---- Weights ----

    pub fn upsert_weight(&self, uid: &str, date: &str, weight_kg: f64, note: String) -> rusqlite::Result<WeightLog> {
        let w = round1(weight_kg.clamp(30.0, 300.0));
        let now = now_ms();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO weights (user_id, date, weight_kg, note, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(user_id, date) DO UPDATE SET
                weight_kg = excluded.weight_kg,
                note = excluded.note,
                updated_at = excluded.updated_at",
            params![uid, date, w, note.trim(), now],
        )?;
        // Met aussi à jour le poids dans le profil pour le calcul Mifflin-St Jeor
        let _ = conn.execute(
            "UPDATE user_settings SET weight_kg = ?1, updated_at = ?2 WHERE user_id = ?3",
            params![w, now, uid],
        );
        Ok(WeightLog {
            date: date.to_string(),
            weight_kg: w,
            note: note.trim().to_string(),
            updated_at: now,
        })
    }

    pub fn delete_weight(&self, uid: &str, date: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM weights WHERE user_id = ?1 AND date = ?2",
            params![uid, date],
        )?;
        Ok(())
    }

    // ---- Custom foods & Favorites/Recents ----

    pub fn list_custom_foods(&self, uid: &str) -> rusqlite::Result<Vec<CustomFood>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, name, brand, kcal_100g, protein_100g, carbs_100g, fat_100g,
                    serving_grams, serving_size, is_favorite, use_count, created_at
             FROM custom_foods WHERE user_id = ?1 ORDER BY is_favorite DESC, created_at DESC",
        )?;
        let rows = stmt.query_map(params![uid], |r| {
            Ok(CustomFood {
                id: r.get(0)?,
                name: r.get(1)?,
                brand: r.get(2)?,
                kcal_100g: r.get(3)?,
                protein_100g: r.get(4)?,
                carbs_100g: r.get(5)?,
                fat_100g: r.get(6)?,
                serving_grams: r.get(7)?,
                serving_size: r.get(8)?,
                is_favorite: r.get::<_, i64>(9)? != 0,
                use_count: r.get(10)?,
                created_at: r.get(11)?,
            })
        })?;
        rows.collect()
    }

    pub fn create_custom_food(&self, uid: &str, input: CustomFoodInput) -> rusqlite::Result<CustomFood> {
        let id = format!("custom:{}", Uuid::new_v4());
        let now = now_ms();
        let food = CustomFood {
            id: id.clone(),
            name: input.name.trim().to_string(),
            brand: input.brand.trim().to_string(),
            kcal_100g: round1(input.kcal_100g.max(0.0)),
            protein_100g: round1(input.protein_100g.max(0.0)),
            carbs_100g: round1(input.carbs_100g.max(0.0)),
            fat_100g: round1(input.fat_100g.max(0.0)),
            serving_grams: input.serving_grams.filter(|v| *v > 0.0),
            serving_size: input.serving_size.trim().to_string(),
            is_favorite: input.is_favorite,
            use_count: 0,
            created_at: now,
        };
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO custom_foods
                (id, user_id, name, brand, kcal_100g, protein_100g, carbs_100g, fat_100g,
                 serving_grams, serving_size, is_favorite, use_count, created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,0,?12)",
            params![
                food.id,
                uid,
                food.name,
                food.brand,
                food.kcal_100g,
                food.protein_100g,
                food.carbs_100g,
                food.fat_100g,
                food.serving_grams,
                food.serving_size,
                if food.is_favorite { 1 } else { 0 },
                food.created_at,
            ],
        )?;
        Ok(food)
    }

    pub fn delete_custom_food(&self, uid: &str, id: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM custom_foods WHERE id = ?1 AND user_id = ?2",
            params![id, uid],
        )?;
        Ok(())
    }

    pub fn toggle_favorite(&self, uid: &str, item: &FoodItem) -> rusqlite::Result<bool> {
        let conn = self.conn.lock().unwrap();
        // Si c'est un aliment perso, bascule aussi dans custom_foods
        if item.key.starts_with("custom:") {
            let cur: Option<i64> = conn
                .query_row(
                    "SELECT is_favorite FROM custom_foods WHERE id = ?1 AND user_id = ?2",
                    params![item.key, uid],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(v) = cur {
                let next = if v == 0 { 1 } else { 0 };
                conn.execute(
                    "UPDATE custom_foods SET is_favorite = ?1 WHERE id = ?2 AND user_id = ?3",
                    params![next, item.key, uid],
                )?;
                return Ok(next != 0);
            }
        }

        let key = if !item.key.is_empty() {
            item.key.clone()
        } else {
            food_key(&item.ean, &item.name, &item.brand)
        };
        let cur: Option<i64> = conn
            .query_row(
                "SELECT is_favorite FROM user_food_prefs WHERE user_id = ?1 AND food_key = ?2",
                params![uid, key],
                |r| r.get(0),
            )
            .optional()?;
        let next = match cur {
            Some(v) => if v == 0 { 1 } else { 0 },
            None => 1,
        };
        let now = now_ms();
        conn.execute(
            "INSERT INTO user_food_prefs
                (user_id, food_key, ean, name, brand, image, kcal_100g, protein_100g, carbs_100g, fat_100g,
                 serving_grams, serving_size, is_favorite, use_count, last_used_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,0,?14)
             ON CONFLICT(user_id, food_key) DO UPDATE SET
                is_favorite = excluded.is_favorite,
                last_used_at = excluded.last_used_at",
            params![
                uid,
                key,
                item.ean,
                item.name,
                item.brand,
                item.image,
                item.kcal_100g,
                item.protein_100g,
                item.carbs_100g,
                item.fat_100g,
                item.serving_grams,
                item.serving_size,
                next,
                now,
            ],
        )?;
        Ok(next != 0)
    }

    pub fn list_favorites_and_recents(&self, uid: &str) -> rusqlite::Result<(Vec<FoodItem>, Vec<FoodItem>)> {
        let conn = self.conn.lock().unwrap();
        let mut favorites = Vec::new();
        let mut recents = Vec::new();

        // Favoris issus de custom_foods
        let mut cstmt = conn.prepare(
            "SELECT id, name, brand, kcal_100g, protein_100g, carbs_100g, fat_100g, serving_grams, serving_size
             FROM custom_foods WHERE user_id = ?1 AND is_favorite = 1 ORDER BY created_at DESC",
        )?;
        for r in cstmt.query_map(params![uid], |r| {
            let id: String = r.get(0)?;
            Ok(FoodItem {
                key: id.clone(),
                ean: id,
                name: r.get(1)?,
                brand: r.get(2)?,
                image: String::new(),
                kcal_100g: r.get(3)?,
                protein_100g: r.get(4)?,
                carbs_100g: r.get(5)?,
                fat_100g: r.get(6)?,
                serving_grams: r.get(7)?,
                serving_size: r.get(8)?,
                source: "custom".into(),
                is_favorite: true,
            })
        })? {
            favorites.push(r?);
        }

        // Favoris & récents issus de user_food_prefs
        let mut stmt = conn.prepare(
            "SELECT food_key, ean, name, brand, image, kcal_100g, protein_100g, carbs_100g, fat_100g,
                    serving_grams, serving_size, is_favorite, use_count
             FROM user_food_prefs WHERE user_id = ?1 ORDER BY last_used_at DESC LIMIT 60",
        )?;
        for r in stmt.query_map(params![uid], |r| {
            let is_fav = r.get::<_, i64>(11)? != 0;
            let use_count = r.get::<_, i64>(12)?;
            let item = FoodItem {
                key: r.get(0)?,
                ean: r.get(1)?,
                name: r.get(2)?,
                brand: r.get(3)?,
                image: r.get(4)?,
                kcal_100g: r.get(5)?,
                protein_100g: r.get(6)?,
                carbs_100g: r.get(7)?,
                fat_100g: r.get(8)?,
                serving_grams: r.get(9)?,
                serving_size: r.get(10)?,
                source: if is_fav { "favorite".into() } else { "recent".into() },
                is_favorite: is_fav,
            };
            Ok((item, is_fav, use_count))
        })? {
            let (item, is_fav, use_count) = r?;
            if is_fav {
                favorites.push(item.clone());
            }
            if use_count > 0 && recents.len() < 24 {
                recents.push(item);
            }
        }
        Ok((favorites, recents))
    }

    pub fn favorite_keys(&self, uid: &str) -> rusqlite::Result<std::collections::HashSet<String>> {
        let conn = self.conn.lock().unwrap();
        let mut keys = std::collections::HashSet::new();
        let mut s1 = conn.prepare("SELECT food_key FROM user_food_prefs WHERE user_id = ?1 AND is_favorite = 1")?;
        for k in s1.query_map(params![uid], |r| r.get::<_, String>(0))?.flatten() {
            keys.insert(k);
        }
        let mut s2 = conn.prepare("SELECT id FROM custom_foods WHERE user_id = ?1 AND is_favorite = 1")?;
        for k in s2.query_map(params![uid], |r| r.get::<_, String>(0))?.flatten() {
            keys.insert(k);
        }
        Ok(keys)
    }

    // ---- Trends ----

    pub fn get_trends(&self, uid: &str, days_count: i64, end_date: NaiveDate) -> rusqlite::Result<TrendsResponse> {
        let n = days_count.clamp(7, 90);
        let start_date = end_date - Duration::days(n - 1);
        let start_str = start_date.format("%Y-%m-%d").to_string();
        let end_str = end_date.format("%Y-%m-%d").to_string();

        let settings = self.get_settings(uid)?;
        let profile_tdee = compute_tdee(&settings);

        let conn = self.conn.lock().unwrap();

        // Entrées agrégées par jour
        let mut by_day: HashMap<String, (f64, f64, f64, f64, usize)> = HashMap::new();
        {
            let mut stmt = conn.prepare(
                "SELECT date, SUM(kcal), SUM(protein), SUM(carbs), SUM(fat), COUNT(*)
                 FROM entries WHERE user_id = ?1 AND date >= ?2 AND date <= ?3 GROUP BY date",
            )?;
            for r in stmt.query_map(params![uid, start_str, end_str], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, f64>(1)?,
                    r.get::<_, f64>(2)?,
                    r.get::<_, f64>(3)?,
                    r.get::<_, f64>(4)?,
                    r.get::<_, i64>(5)? as usize,
                ))
            })? {
                let (d, k, p, c, f, cnt) = r?;
                by_day.insert(d, (k, p, c, f, cnt));
            }
        }

        // Dépenses par jour
        let mut burns: HashMap<String, DailyBurn> = HashMap::new();
        {
            let mut stmt = conn.prepare(
                "SELECT date, manual_kcal, google_total_kcal, google_active_kcal, google_fetched_at
                 FROM daily_burn WHERE user_id = ?1 AND date >= ?2 AND date <= ?3",
            )?;
            for r in stmt.query_map(params![uid, start_str, end_str], |r| {
                let d: String = r.get(0)?;
                Ok(DailyBurn {
                    date: d,
                    manual_kcal: r.get(1)?,
                    google_total_kcal: r.get(2)?,
                    google_active_kcal: r.get(3)?,
                    google_fetched_at: r.get(4)?,
                })
            })? {
                let b = r?;
                burns.insert(b.date.clone(), b);
            }
        }

        // Poids sur la période (et dernier poids connu)
        let mut weight_map: HashMap<String, f64> = HashMap::new();
        let mut weights: Vec<WeightLog> = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT date, weight_kg, note, updated_at FROM weights
                 WHERE user_id = ?1 AND date >= ?2 AND date <= ?3 ORDER BY date ASC",
            )?;
            for r in stmt.query_map(params![uid, start_str, end_str], |r| {
                Ok(WeightLog {
                    date: r.get(0)?,
                    weight_kg: r.get(1)?,
                    note: r.get(2)?,
                    updated_at: r.get(3)?,
                })
            })? {
                let w = r?;
                weight_map.insert(w.date.clone(), w.weight_kg);
                weights.push(w);
            }
        }
        let latest_weight = conn
            .query_row(
                "SELECT date, weight_kg, note, updated_at FROM weights
                 WHERE user_id = ?1 ORDER BY date DESC LIMIT 1",
                params![uid],
                |r| {
                    Ok(WeightLog {
                        date: r.get(0)?,
                        weight_kg: r.get(1)?,
                        note: r.get(2)?,
                        updated_at: r.get(3)?,
                    })
                },
            )
            .optional()?;

        let mut days = Vec::with_capacity(n as usize);
        let mut sum_c = 0.0;
        let mut sum_p = 0.0;
        let mut sum_g = 0.0;
        let mut sum_f = 0.0;
        let mut logged_days = 0usize;
        let mut sum_b = 0.0;
        let mut burned_days = 0usize;
        let mut sum_def = 0.0;
        let mut def_days = 0usize;

        for i in 0..n {
            let d = start_date + Duration::days(i);
            let ds = d.format("%Y-%m-%d").to_string();
            let (kc, pr, ca, fa, cnt) = by_day.get(&ds).copied().unwrap_or((0.0, 0.0, 0.0, 0.0, 0));
            let b = burns.get(&ds);
            let burned = b
                .and_then(|x| x.google_total_kcal.or(x.manual_kcal))
                .or(profile_tdee);
            let deficit = if cnt > 0 {
                burned.map(|bk| round1(bk - kc))
            } else {
                None
            };
            if cnt > 0 {
                logged_days += 1;
                sum_c += kc;
                sum_p += pr;
                sum_g += ca;
                sum_f += fa;
                if let Some(bk) = burned {
                    sum_b += bk;
                    burned_days += 1;
                    sum_def += bk - kc;
                    def_days += 1;
                }
            }
            days.push(TrendDay {
                date: ds.clone(),
                consumed_kcal: round1(kc),
                burned_kcal: burned.map(round1),
                deficit,
                protein: round1(pr),
                carbs: round1(ca),
                fat: round1(fa),
                entry_count: cnt,
                weight_kg: weight_map.get(&ds).copied(),
            });
        }

        let denom = logged_days.max(1) as f64;
        let weight_delta = if weights.len() >= 2 {
            Some(round1(weights.last().unwrap().weight_kg - weights.first().unwrap().weight_kg))
        } else {
            None
        };

        Ok(TrendsResponse {
            days,
            weights,
            avg_consumed: if logged_days > 0 { round1(sum_c / denom) } else { 0.0 },
            avg_burned: if burned_days > 0 { Some(round1(sum_b / burned_days as f64)) } else { None },
            avg_deficit: if def_days > 0 { Some(round1(sum_def / def_days as f64)) } else { None },
            avg_protein: if logged_days > 0 { round1(sum_p / denom) } else { 0.0 },
            avg_carbs: if logged_days > 0 { round1(sum_g / denom) } else { 0.0 },
            avg_fat: if logged_days > 0 { round1(sum_f / denom) } else { 0.0 },
            logged_days,
            weight_delta,
            latest_weight,
        })
    }

    // ---- OFF Persistent Cache ----

    pub fn get_off_ean_cache(&self, ean: &str) -> Option<(String, i64)> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT payload, cached_at FROM off_cache_ean WHERE ean = ?1",
            params![ean],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn set_off_ean_cache(&self, ean: &str, payload: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "INSERT INTO off_cache_ean (ean, payload, cached_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(ean) DO UPDATE SET payload=excluded.payload, cached_at=excluded.cached_at",
            params![ean, payload, now_ms()],
        );
    }

    pub fn get_off_search_cache(&self, query_norm: &str) -> Option<(String, i64)> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT payload, cached_at FROM off_cache_search WHERE query_norm = ?1",
            params![query_norm],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn set_off_search_cache(&self, query_norm: &str, payload: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "INSERT INTO off_cache_search (query_norm, payload, cached_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(query_norm) DO UPDATE SET payload=excluded.payload, cached_at=excluded.cached_at",
            params![query_norm, payload, now_ms()],
        );
    }

    // ---- Import v1 & Export ----

    pub fn import_v1(&self, uid: &str, payload: ImportV1Payload) -> rusqlite::Result<usize> {
        let mut settings = self.get_settings(uid)?;
        if settings.updated_at == 0 {
            if let Some(g) = payload.goal {
                settings.deficit_goal = g;
            }
            if let Some(p) = payload.profile {
                settings.weight = p.weight;
                settings.height = p.height;
                settings.age = p.age;
                settings.sex = p.sex;
                if let Some(a) = p.activity {
                    settings.activity = a;
                }
            }
            self.save_settings(uid, settings)?;
        }

        let conn = self.conn.lock().unwrap();
        let mut imported = 0usize;
        let now = now_ms();

        for (date, day) in payload.days {
            if NaiveDate::parse_from_str(&date, "%Y-%m-%d").is_err() {
                continue;
            }
            if day.manual_burned.is_some() || day.google.is_some() {
                let g_tot = day.google.as_ref().and_then(|g| g.total_kcal);
                let g_act = day.google.as_ref().and_then(|g| g.active_kcal);
                let g_at = day.google.as_ref().and_then(|g| g.fetched_at);
                let _ = conn.execute(
                    "INSERT OR IGNORE INTO daily_burn
                        (user_id, date, manual_kcal, google_total_kcal, google_active_kcal, google_fetched_at, updated_at)
                     VALUES (?1,?2,?3,?4,?5,?6,?7)",
                    params![uid, date, day.manual_burned, g_tot, g_act, g_at, now],
                );
            }
            for e in day.entries {
                let id = e
                    .id
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| Uuid::new_v4().to_string());
                let created = e.at.unwrap_or(now);
                let kcal = if e.kcal > 0.0 {
                    e.kcal
                } else {
                    round1(e.kcal100g * e.grams / 100.0)
                };
                let rows = conn.execute(
                    "INSERT OR IGNORE INTO entries
                        (id, user_id, date, meal, ean, name, brand, grams, kcal, kcal_100g,
                         protein, carbs, fat, protein_100g, carbs_100g, fat_100g, created_at, updated_at)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,0,0,0,0,0,0,?11,?11)",
                    params![
                        id,
                        uid,
                        date,
                        normalize_meal(&e.meal),
                        e.ean,
                        e.name,
                        e.brand,
                        e.grams,
                        kcal,
                        e.kcal100g,
                        created,
                    ],
                )?;
                imported += rows;
            }
        }
        Ok(imported)
    }

    pub fn export_user_data(&self, uid: &str) -> rusqlite::Result<serde_json::Value> {
        let settings = self.get_settings(uid)?;
        let custom_foods = self.list_custom_foods(uid)?;
        let conn = self.conn.lock().unwrap();

        let mut estmt = conn.prepare(
            "SELECT id, date, meal, ean, name, brand, grams, kcal, kcal_100g,
                    protein, carbs, fat, protein_100g, carbs_100g, fat_100g, created_at, updated_at
             FROM entries WHERE user_id = ?1 ORDER BY date DESC, created_at ASC",
        )?;
        let entries: Vec<Entry> = estmt
            .query_map(params![uid], row_to_entry)?
            .collect::<Result<_, _>>()?;

        let mut wstmt = conn.prepare(
            "SELECT date, weight_kg, note, updated_at FROM weights WHERE user_id = ?1 ORDER BY date DESC",
        )?;
        let weights: Vec<WeightLog> = wstmt
            .query_map(params![uid], |r| {
                Ok(WeightLog {
                    date: r.get(0)?,
                    weight_kg: r.get(1)?,
                    note: r.get(2)?,
                    updated_at: r.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?;

        Ok(serde_json::json!({
            "version": 2,
            "exportedAt": Utc::now().to_rfc3339(),
            "settings": settings,
            "entries": entries,
            "weights": weights,
            "customFoods": custom_foods,
        }))
    }
}

fn query_entries_for_date(conn: &Connection, uid: &str, date: &str) -> rusqlite::Result<Vec<Entry>> {
    let mut stmt = conn.prepare(
        "SELECT id, date, meal, ean, name, brand, grams, kcal, kcal_100g,
                protein, carbs, fat, protein_100g, carbs_100g, fat_100g, created_at, updated_at
         FROM entries WHERE user_id = ?1 AND date = ?2 ORDER BY created_at ASC",
    )?;
    let rows = stmt.query_map(params![uid, date], row_to_entry)?;
    rows.collect()
}

fn query_burn_for_date(conn: &Connection, uid: &str, date: &str) -> rusqlite::Result<DailyBurn> {
    let row = conn
        .query_row(
            "SELECT manual_kcal, google_total_kcal, google_active_kcal, google_fetched_at
             FROM daily_burn WHERE user_id = ?1 AND date = ?2",
            params![uid, date],
            |r| {
                Ok(DailyBurn {
                    date: date.to_string(),
                    manual_kcal: r.get(0)?,
                    google_total_kcal: r.get(1)?,
                    google_active_kcal: r.get(2)?,
                    google_fetched_at: r.get(3)?,
                })
            },
        )
        .optional()?;
    Ok(row.unwrap_or_else(|| DailyBurn {
        date: date.to_string(),
        ..Default::default()
    }))
}

fn row_to_entry(r: &rusqlite::Row<'_>) -> rusqlite::Result<Entry> {
    Ok(Entry {
        id: r.get(0)?,
        date: r.get(1)?,
        meal: r.get(2)?,
        ean: r.get(3)?,
        name: r.get(4)?,
        brand: r.get(5)?,
        grams: r.get(6)?,
        kcal: r.get(7)?,
        kcal_100g: r.get(8)?,
        protein: r.get(9)?,
        carbs: r.get(10)?,
        fat: r.get(11)?,
        protein_100g: r.get(12)?,
        carbs_100g: r.get(13)?,
        fat_100g: r.get(14)?,
        created_at: r.get(15)?,
        updated_at: r.get(16)?,
    })
}

pub fn compute_tdee(s: &UserSettings) -> Option<f64> {
    let w = s.weight?;
    let h = s.height?;
    let a = s.age? as f64;
    let sex_adj = match s.sex.as_deref()? {
        "male" => 5.0,
        "female" => -161.0,
        _ => return None,
    };
    let bmr = 10.0 * w + 6.25 * h - 5.0 * a + sex_adj;
    Some((bmr * s.activity).round())
}

pub fn normalize_meal(m: &str) -> String {
    match m {
        "breakfast" | "lunch" | "snack" | "dinner" => m.to_string(),
        _ => "lunch".to_string(),
    }
}

pub fn food_key(ean: &str, name: &str, brand: &str) -> String {
    if !ean.trim().is_empty() {
        ean.trim().to_string()
    } else {
        format!("name:{}:{}", name.trim().to_lowercase(), brand.trim().to_lowercase())
    }
}

pub fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

pub fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crud_entries_and_copy_meal() {
        let db = Database::open_in_memory().unwrap();
        let uid = "u1";
        let e = db
            .add_entry(
                uid,
                NewEntry {
                    id: None,
                    date: "2026-12-15".into(),
                    meal: "breakfast".into(),
                    ean: "3017620422003".into(),
                    name: "Flocons d'avoine".into(),
                    brand: "Quaker".into(),
                    image: String::new(),
                    grams: 80.0,
                    kcal_100g: 375.0,
                    protein_100g: 13.0,
                    carbs_100g: 60.0,
                    fat_100g: 7.0,
                    serving_grams: Some(40.0),
                    serving_size: Some("40 g".into()),
                    quick: false,
                    kcal: None,
                    protein: None,
                    carbs: None,
                    fat: None,
                },
            )
            .unwrap();
        assert_eq!(e.kcal, 300.0);
        assert_eq!(e.protein, 10.4);

        let updated = db
            .update_entry(
                uid,
                &e.id,
                UpdateEntry {
                    grams: Some(100.0),
                    meal: Some("snack".into()),
                    name: None,
                    kcal: None,
                    protein: None,
                    carbs: None,
                    fat: None,
                },
            )
            .unwrap()
            .unwrap();
        assert_eq!(updated.kcal, 375.0);
        assert_eq!(updated.meal, "snack");

        let copied = db
            .copy_meal(uid, "2026-12-15", "snack", "2026-12-16", "breakfast")
            .unwrap();
        assert_eq!(copied.len(), 1);
        assert_eq!(copied[0].date, "2026-12-16");
        assert_eq!(copied[0].meal, "breakfast");

        let day = db.get_day(uid, "2026-12-16").unwrap();
        assert_eq!(day.entries.len(), 1);
        assert_eq!(day.yesterday_meals.get("snack"), Some(&1));
    }

    #[test]
    fn weight_and_trends() {
        let db = Database::open_in_memory().unwrap();
        let uid = "u1";
        db.upsert_weight(uid, "2026-12-10", 82.4, "matin".into()).unwrap();
        db.upsert_weight(uid, "2026-12-16", 81.6, String::new()).unwrap();
        let t = db
            .get_trends(uid, 7, NaiveDate::from_ymd_opt(2026, 12, 16).unwrap())
            .unwrap();
        assert_eq!(t.days.len(), 7);
        assert_eq!(t.weight_delta, Some(-0.8));
    }
}

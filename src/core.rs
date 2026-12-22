//! Ядро Freebies: сеть (Epic GraphQL, Steam), конфиг, состояние, автозапуск.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::time::Duration;

pub const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36";
const EPIC_GQL_URL: &str = "https://store.epicgames.com/graphql";
const STEAM_SEARCH_URL: &str = "https://store.steampowered.com/search/results/";
const STEAM_APPDETAILS_URL: &str = "https://store.steampowered.com/api/appdetails";

// ---------------------------------------------------------------------------
//  пути и данные
// ---------------------------------------------------------------------------
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("Freebies");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}
pub fn state_path() -> PathBuf {
    data_dir().join("state.json")
}
pub fn logs_dir() -> PathBuf {
    data_dir().join("logs")
}
pub fn cache_dir() -> PathBuf {
    data_dir().join("cache").join("img")
}

fn d_country() -> String {
    "RU".into()
}
fn d_locale() -> String {
    "ru".into()
}
fn d_true() -> bool {
    true
}
fn d_steam_types() -> Vec<String> {
    vec!["game".into(), "dlc".into()]
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "d_country")]
    pub country: String,
    #[serde(default = "d_locale")]
    pub locale: String,
    /// Тумблер «Автосбор халявы» в приложении.
    #[serde(default)]
    pub auto_collect: bool,
    #[serde(default = "d_true")]
    pub steam_enabled: bool,
    #[serde(default = "d_country")]
    pub steam_country: String,
    #[serde(default = "d_steam_types")]
    pub steam_types: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            country: d_country(),
            locale: d_locale(),
            auto_collect: false,
            steam_enabled: true,
            steam_country: d_country(),
            steam_types: d_steam_types(),
        }
    }
}

pub fn load_config() -> Config {
    fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_config(cfg: &Config) -> Result<(), String> {
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    let tmp = config_path().with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    fs::rename(&tmp, config_path()).map_err(|e| e.to_string())
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct OpenedEntry {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub end: Option<String>,
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub r#type: Option<String>,
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct State {
    #[serde(default)]
    pub opened: HashMap<String, OpenedEntry>,
    #[serde(default)]
    pub steam_opened: HashMap<String, OpenedEntry>,
}

pub fn load_state() -> State {
    fs::read_to_string(state_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_state(st: &State) {
    if let Ok(json) = serde_json::to_string_pretty(st) {
        let tmp = state_path().with_extension("json.tmp");
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, state_path());
        }
    }
}

/// Помечает игру как открытую (чтобы плановый автосбор не открывал её повторно).
pub fn mark_opened(g: &FreeGame) {
    let mut st = load_state();
    let now = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    match g.store {
        Store::Epic => {
            if let Some(id) = &g.offer_id {
                st.opened.insert(
                    id.clone(),
                    OpenedEntry { title: g.title.clone(), end: g.end.clone(), at: now, r#type: None },
                );
            }
        }
        Store::Steam => {
            if let Some(id) = &g.appid {
                st.steam_opened.insert(
                    id.clone(),
                    OpenedEntry { title: g.title.clone(), end: None, at: now, r#type: Some(g.kind.clone()) },
                );
            }
        }
    }
    save_state(&st);
}

pub fn log(msg: &str) {
    let now = chrono::Local::now();
    let line = format!("[{}] {}", now.format("%Y-%m-%d %H:%M:%S"), msg);
    println!("{}", line);
    let _ = fs::create_dir_all(logs_dir());
    let path = logs_dir().join(format!("app-{}.log", now.format("%Y%m%d")));
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{}", line);
    }
}

// ---------------------------------------------------------------------------
//  форматирование и мелочи
// ---------------------------------------------------------------------------
fn group_digits(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

pub fn fmt_money(cents: i64, currency: &str) -> String {
    let cur = currency.trim().to_uppercase();
    let neg = cents < 0;
    let a = cents.abs();
    let mut num = group_digits(a / 100);
    if a % 100 != 0 {
        num.push_str(&format!(",{:02}", a % 100));
    }
    if neg {
        num.insert(0, '-');
    }
    let sym = match cur.as_str() {
        "RUB" => "₽",
        "USD" => "$",
        "EUR" => "€",
        "UAH" => "₴",
        "KZT" => "₸",
        "BYN" => "Br",
        "GBP" => "£",
        "PLN" => "zł",
        "TRY" => "₺",
        _ => "",
    };
    if sym.is_empty() {
        format!("{} {}", num, cur)
    } else {
        format!("{} {}", num, sym)
    }
}

fn cc_currency(cc: &str) -> &'static str {
    match cc.trim().to_uppercase().as_str() {
        "RU" => "RUB",
        "US" => "USD",
        "UA" => "UAH",
        "KZ" => "KZT",
        "BY" => "BYN",
        "GB" => "GBP",
        "PL" => "PLN",
        "TR" => "TRY",
        _ => "RUB",
    }
}

fn html_unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace('\u{a0}', " ")
}

fn strip_tags(s: &str) -> String {
    let re = regex::Regex::new(r"<[^>]+>").unwrap();
    let plain = html_unescape(&re.replace_all(s, " "));
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "3 599 руб" -> 359900 (копейки)
fn parse_price_text(s: &str) -> Option<i64> {
    let t = html_unescape(s);
    let re = regex::Regex::new(r"\d[\d\s]*(?:[.,]\d{1,2})?").ok()?;
    let m = re.find(&t)?;
    let num: String = m
        .as_str()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .replace('.', "")
        .replace(',', ".");
    let f: f64 = num.parse().ok()?;
    Some((f * 100.0).round() as i64)
}

fn parse_dt(s: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    chrono::DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|d| d.with_timezone(&chrono::Utc))
}

/// 2026-12-21T16:00:00.000Z -> "21.12.2026 19:00" (локальное время)
pub fn fmt_date_local(iso: &str) -> String {
    parse_dt(iso)
        .map(|d| d.with_timezone(&chrono::Local).format("%d.%m.%Y %H:%M").to_string())
        .unwrap_or_else(|| iso.to_string())
}

// ---------------------------------------------------------------------------
//  HTTP
// ---------------------------------------------------------------------------
fn agent() -> ureq::Agent {
    // native-tls (Schannel) вместо rustls: Cloudflare Epic режет TLS-отпечаток rustls
    let mut b = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(35))
        .user_agent(UA);
    if let Ok(tls) = native_tls::TlsConnector::new() {
        b = b.tls_connector(std::sync::Arc::new(tls));
    }
    b.build()
}

pub fn http_get(url: &str, accept_language: bool) -> Result<String, String> {
    let a = agent();
    let mut req = a.get(url);
    if accept_language {
        req = req.set("Accept-Language", "ru-RU,ru;q=0.9");
    }
    let resp = req.call().map_err(|e| e.to_string())?;
    resp.into_string().map_err(|e| e.to_string())
}

fn ureq_post_json(url: &str, body: &str, referer: &str) -> Result<String, String> {
    let a = agent();
    let resp = a
        .post(url)
        .set("Content-Type", "application/json")
        .set("Accept", "application/json")
        .set("Origin", "https://store.epicgames.com")
        .set("Referer", referer)
        .send_string(body)
        .map_err(|e| e.to_string())?;
    resp.into_string().map_err(|e| e.to_string())
}

/// Epic GraphQL за Cloudflare: TLS-отпечаток ureq режется (403 challenge),
/// поэтому используем системный curl.exe (есть в Windows 10/11), а если его нет — ureq.
fn http_post_json(url: &str, body: &str, referer: &str) -> Result<String, String> {
    match curl_post_json(url, body, referer) {
        Ok(s) => Ok(s),
        Err(e) if e.starts_with("NO_CURL") => {
            log("curl.exe не найден — пробую обычный запрос");
            ureq_post_json(url, body, referer)
        }
        Err(e) => Err(e),
    }
}

fn curl_post_json(url: &str, body: &str, referer: &str) -> Result<String, String> {
    let mut cmd = Command::new("curl");
    cmd.args([
        "-sS",
        "--fail",
        "--max-time",
        "35",
        "-X",
        "POST",
        url,
        "-H",
        "Content-Type: application/json",
        "-H",
        "Accept: application/json",
        "-H",
        "Origin: https://store.epicgames.com",
        "-H",
        &format!("Referer: {referer}"),
        "--data-binary",
        "@-",
    ]);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    hide_console(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("NO_CURL: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(body.as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!("curl: {err}"));
    }
    String::from_utf8(out.stdout).map_err(|e| e.to_string())
}

pub fn http_bytes(url: &str) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let a = agent();
    let resp = a
        .get(url)
        .set("Accept", "image/*,*/*;q=0.8")
        .call()
        .map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    resp.into_reader()
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    Ok(buf)
}

// ---------------------------------------------------------------------------
//  модели
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Store {
    Epic,
    Steam,
}

#[derive(Clone, Debug)]
pub struct Discount {
    pub store: Store,
    pub key: String,
    pub title: String,
    pub discount: i64,
    pub old_cents: i64,
    pub new_cents: i64,
    pub old_text: String,
    pub new_text: String,
    pub currency: String,
    pub url: String,
    pub image: String,
    /// Популярность: число отзывов Steam (0 — неизвестно / игры нет в Steam).
    pub popularity: u64,
}

#[derive(Clone, Debug)]
pub struct FreeGame {
    pub store: Store,
    pub title: String,
    pub end: Option<String>,
    pub slug: Option<String>,
    pub offer_id: Option<String>,
    pub appid: Option<String>,
    pub kind: String,
}

// ---------------------------------------------------------------------------
//  популярность: число отзывов Steam (для Epic — через поиск Steam по названию)
// ---------------------------------------------------------------------------
const POP_TTL_FOUND: i64 = 7 * 24 * 3600;
const POP_TTL_MISS: i64 = 24 * 3600;

#[derive(Clone, Serialize, Deserialize, Default)]
struct PopEntry {
    #[serde(default)]
    reviews: u64,
    #[serde(default)]
    at: i64,
}

enum PopSource {
    SteamAppid(String),
    EpicTitle(String),
}

fn pop_cache_path() -> PathBuf {
    data_dir().join("popularity.json")
}

fn load_pop_cache() -> HashMap<String, PopEntry> {
    fs::read_to_string(pop_cache_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_pop_cache(cache: &HashMap<String, PopEntry>) {
    if let Ok(json) = serde_json::to_string(cache) {
        let tmp = pop_cache_path().with_extension("json.tmp");
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, pop_cache_path());
        }
    }
}

/// "Nioh 2 – The Complete Edition" и "Nioh 2: The Complete Edition" -> одно и то же
pub fn norm_title(s: &str) -> String {
    let low = s.to_lowercase();
    let mut out = String::with_capacity(low.len());
    for ch in low.chars() {
        if ch.is_alphanumeric() {
            out.push(ch);
        } else {
            out.push(' ');
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn steam_reviews_for_appid(appid: &str) -> u64 {
    let url = format!("{STEAM_APPDETAILS_URL}?appids={appid}&cc=RU&l=en");
    let v = match http_get(&url, false)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
    {
        Some(v) => v,
        None => return 0,
    };
    v.get(appid)
        .filter(|e| e.get("success").and_then(|s| s.as_bool()) == Some(true))
        .and_then(|e| e.get("data"))
        .and_then(|d| d.pointer("/recommendations/total"))
        .and_then(|x| x.as_u64())
        .unwrap_or(0)
}

/// Ищет игру в Steam по точному (нормализованному) названию -> appid.
fn steam_find_appid(title: &str) -> Option<String> {
    let want = norm_title(title);
    if want.is_empty() {
        return None;
    }
    let url = format!(
        "https://store.steampowered.com/api/storesearch/?term={}&cc=RU&l=en&type=app",
        url_encode(title)
    );
    let v: serde_json::Value = http_get(&url, false)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())?;
    for it in v.get("items")?.as_array()? {
        let name = it.get("name").and_then(|x| x.as_str()).unwrap_or("");
        if norm_title(name) == want {
            if let Some(id) = it.get("id") {
                let s = match id.as_str() {
                    Some(s) => s.to_string(),
                    None => id.as_i64().map(|n| n.to_string()).unwrap_or_default(),
                };
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
    }
    None
}

fn epic_title_reviews(title: &str) -> u64 {
    match steam_find_appid(title) {
        Some(appid) => steam_reviews_for_appid(&appid),
        None => 0,
    }
}

/// Параллельно (до 8 потоков) дозагружает популярность; свежие значения берёт из кэша.
fn resolve_popularity(jobs: Vec<(String, PopSource)>) -> HashMap<String, u64> {
    let mut cache = load_pop_cache();
    let now = chrono::Utc::now().timestamp();
    let mut results: HashMap<String, u64> = HashMap::new();
    let mut todo: Vec<(String, PopSource)> = Vec::new();
    for (key, src) in jobs {
        if let Some(e) = cache.get(&key) {
            let ttl = if e.reviews > 0 { POP_TTL_FOUND } else { POP_TTL_MISS };
            if now - e.at < ttl {
                results.insert(key, e.reviews);
                continue;
            }
        }
        todo.push((key, src));
    }
    if todo.is_empty() {
        return results;
    }

    let todo = std::sync::Arc::new(todo);
    let next = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (tx, rx) = std::sync::mpsc::channel::<(String, u64)>();
    let workers = 8.min(todo.len());
    let mut handles = Vec::new();
    for _ in 0..workers {
        let todo = todo.clone();
        let next = next.clone();
        let tx = tx.clone();
        handles.push(std::thread::spawn(move || loop {
            let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if i >= todo.len() {
                break;
            }
            let (key, src) = &todo[i];
            let reviews = match src {
                PopSource::SteamAppid(appid) => steam_reviews_for_appid(appid),
                PopSource::EpicTitle(title) => epic_title_reviews(title),
            };
            let _ = tx.send((key.clone(), reviews));
            std::thread::sleep(Duration::from_millis(40));
        }));
    }
    drop(tx);
    for (key, reviews) in rx {
        results.insert(key.clone(), reviews);
        cache.insert(key, PopEntry { reviews, at: now });
    }
    for h in handles {
        let _ = h.join();
    }
    save_pop_cache(&cache);
    results
}

// ---------------------------------------------------------------------------
//  Epic Games: GraphQL
// ---------------------------------------------------------------------------
const EPIC_GQL_QUERY: &str = r#"
query searchStoreQuery($country: String!, $locale: String, $allowCountries: String, $count: Int, $category: String, $onSale: Boolean, $sortBy: String, $sortDir: String, $start: Int) {
  Catalog {
    searchStore(country: $country, locale: $locale, allowCountries: $allowCountries, count: $count, category: $category, onSale: $onSale, sortBy: $sortBy, sortDir: $sortDir, start: $start) {
      elements {
        id
        title
        productSlug
        urlSlug
        price(country: $country) { totalPrice { originalPrice discountPrice currencyCode } }
        keyImages { type url }
        catalogNs { mappings { pageSlug pageType } }
      }
    }
  }
}
"#;

#[derive(Deserialize)]
struct EpicEl {
    id: Option<String>,
    title: Option<String>,
    #[serde(rename = "productSlug")]
    product_slug: Option<String>,
    #[serde(rename = "urlSlug")]
    url_slug: Option<String>,
    price: Option<EpicPrice>,
    #[serde(rename = "keyImages")]
    key_images: Option<Vec<EpicImage>>,
    #[serde(rename = "catalogNs")]
    catalog_ns: Option<EpicCatalogNs>,
}

#[derive(Deserialize)]
struct EpicPrice {
    #[serde(rename = "totalPrice")]
    total_price: Option<EpicTotal>,
}

#[derive(Deserialize)]
struct EpicTotal {
    #[serde(rename = "originalPrice")]
    original_price: Option<i64>,
    #[serde(rename = "discountPrice")]
    discount_price: Option<i64>,
    #[serde(rename = "currencyCode")]
    currency_code: Option<String>,
}

#[derive(Deserialize)]
struct EpicImage {
    #[serde(rename = "type")]
    kind: Option<String>,
    url: Option<String>,
}

#[derive(Deserialize)]
struct EpicCatalogNs {
    mappings: Option<Vec<EpicMapping>>,
}

#[derive(Deserialize)]
struct EpicMapping {
    #[serde(rename = "pageSlug")]
    page_slug: Option<String>,
    #[serde(rename = "pageType")]
    page_type: Option<String>,
}

fn epic_on_sale(cfg: &Config, sort_by: &str, sort_dir: &str, count: u32, start: u32) -> Result<Vec<EpicEl>, String> {
    let vars = serde_json::json!({
        "country": cfg.country,
        "locale": cfg.locale,
        "allowCountries": cfg.country,
        "category": "games/edition/base",
        "onSale": true,
        "count": count,
        "sortBy": sort_by,
        "sortDir": sort_dir,
        "start": start
    });
    let body = serde_json::json!({ "query": EPIC_GQL_QUERY, "variables": vars }).to_string();
    let referer = format!("https://store.epicgames.com/{}/", cfg.locale);
    let raw = http_post_json(EPIC_GQL_URL, &body, &referer)?;
    let v: serde_json::Value = serde_json::from_str(&raw).map_err(|e| format!("JSON: {e}"))?;
    if let Some(errs) = v.get("errors").and_then(|e| e.as_array()) {
        if !errs.is_empty() {
            let msgs: Vec<String> = errs
                .iter()
                .filter_map(|e| e.get("message").and_then(|m| m.as_str()).map(String::from))
                .collect();
            return Err(msgs.join("; "));
        }
    }
    let arr = v
        .pointer("/data/Catalog/searchStore/elements")
        .and_then(|e| e.as_array())
        .cloned()
        .unwrap_or_default();
    let mut out = Vec::new();
    for item in arr {
        if let Ok(el) = serde_json::from_value::<EpicEl>(item) {
            out.push(el);
        }
    }
    Ok(out)
}

fn epic_product_slug(el: &EpicEl) -> String {
    if let Some(p) = el.product_slug.as_ref() {
        if !p.is_empty() {
            return p.clone();
        }
    }
    if let Some(cn) = &el.catalog_ns {
        if let Some(ms) = &cn.mappings {
            for m in ms {
                if m.page_type.as_deref() == Some("productHome") {
                    if let Some(s) = &m.page_slug {
                        if !s.is_empty() {
                            return s.clone();
                        }
                    }
                }
            }
            if let Some(m) = ms.first() {
                if let Some(s) = &m.page_slug {
                    if !s.is_empty() {
                        return s.clone();
                    }
                }
            }
        }
    }
    el.url_slug.clone().unwrap_or_default()
}

fn epic_wide_image(el: &EpicEl) -> String {
    let imgs = el.key_images.as_deref().unwrap_or(&[]);
    for wanted in ["OfferImageWide", "featuredMedia", "Thumbnail"] {
        for i in imgs {
            if i.kind.as_deref() == Some(wanted) {
                if let Some(u) = &i.url {
                    if !u.is_empty() {
                        return u.clone();
                    }
                }
            }
        }
    }
    imgs.iter().find_map(|i| i.url.clone()).unwrap_or_default()
}

fn epic_thumb_url(url: &str) -> String {
    // CDN Epic умеет отдавать уменьшенную версию: ?resize=1&w=400
    if url.is_empty() {
        String::new()
    } else if url.contains('?') {
        format!("{url}&resize=1&w=400")
    } else {
        format!("{url}?resize=1&w=400")
    }
}

/// Топ скидок Epic: несколько сортировок (дорогие, дешёвые, новинки) -> сортировка по %.
pub fn fetch_epic_discounts(cfg: &Config, limit: usize) -> Result<Vec<Discount>, String> {
    let mut seen: HashMap<String, Discount> = HashMap::new();
    let mut last_err: Option<String> = None;
    for (sort_by, sort_dir) in [("currentPrice", "DESC"), ("currentPrice", "ASC"), ("releaseDate", "DESC")] {
        let els = match epic_on_sale(cfg, sort_by, sort_dir, 40, 0) {
            Ok(v) => v,
            Err(e) => {
                log(&format!("Epic скидки ({sort_by} {sort_dir}): {e}"));
                last_err = Some(e);
                continue;
            }
        };
        for el in els {
            let total = match el.price.as_ref().and_then(|p| p.total_price.as_ref()) {
                Some(t) => t,
                None => continue,
            };
            let (orig, final_price) = match (total.original_price, total.discount_price) {
                (Some(o), Some(f)) if o > 0 => (o, f),
                _ => continue,
            };
            if final_price <= 0 || final_price >= orig {
                continue; // бесплатное — во вкладку «Халява»
            }
            let pct = ((1.0 - final_price as f64 / orig as f64) * 100.0).round() as i64;
            if pct < 5 {
                continue;
            }
            let id = el.id.clone().unwrap_or_default();
            let key = format!("epic:{id}");
            if seen.contains_key(&key) {
                continue;
            }
            let cur = total
                .currency_code
                .clone()
                .unwrap_or_else(|| cc_currency(&cfg.country).to_string());
            let slug = epic_product_slug(&el);
            let url = if slug.is_empty() {
                String::new()
            } else {
                format!("https://store.epicgames.com/{}/p/{}", cfg.locale, slug)
            };
            seen.insert(
                key.clone(),
                Discount {
                    store: Store::Epic,
                    key,
                    title: el.title.clone().unwrap_or_default(),
                    discount: pct,
                    old_cents: orig,
                    new_cents: final_price,
                    old_text: fmt_money(orig, &cur),
                    new_text: fmt_money(final_price, &cur),
                    currency: cur,
                    url,
                    image: epic_thumb_url(&epic_wide_image(&el)),
                    popularity: 0,
                },
            );
        }
    }
    if seen.is_empty() {
        if let Some(e) = last_err {
            return Err(e);
        }
    }
    // популярность для Epic: ищем те же игры в Steam и берём число отзывов
    if !seen.is_empty() {
        let jobs: Vec<(String, PopSource)> = seen
            .values()
            .map(|d| (format!("e:{}", norm_title(&d.title)), PopSource::EpicTitle(d.title.clone())))
            .collect();
        let pop = resolve_popularity(jobs);
        for d in seen.values_mut() {
            let k = format!("e:{}", norm_title(&d.title));
            d.popularity = *pop.get(&k).unwrap_or(&0);
        }
    }
    let mut items: Vec<Discount> = seen.into_values().collect();
    items.sort_by(|a, b| {
        b.discount
            .cmp(&a.discount)
            .then((b.old_cents - b.new_cents).cmp(&(a.old_cents - a.new_cents)))
    });
    items.truncate(limit);
    Ok(items)
}

// --- бесплатные игры Epic ---
#[derive(Deserialize, Default)]
struct EpicFreeEl {
    id: Option<String>,
    title: Option<String>,
    #[serde(rename = "productSlug")]
    product_slug: Option<String>,
    #[serde(rename = "urlSlug")]
    url_slug: Option<String>,
    price: Option<EpicPrice>,
    promotions: Option<EpicPromotions>,
    #[serde(rename = "catalogNs")]
    catalog_ns: Option<EpicCatalogNs>,
    #[serde(rename = "offerMappings")]
    offer_mappings: Option<Vec<EpicMapping>>,
}

#[derive(Deserialize, Default)]
struct EpicPromotions {
    #[serde(rename = "promotionalOffers")]
    promotional_offers: Option<Vec<EpicPromoGroup>>,
}

#[derive(Deserialize, Default)]
struct EpicPromoGroup {
    #[serde(rename = "promotionalOffers")]
    promotional_offers: Option<Vec<EpicPromo>>,
}

#[derive(Deserialize, Default)]
struct EpicPromo {
    #[serde(rename = "startDate")]
    start_date: Option<String>,
    #[serde(rename = "endDate")]
    end_date: Option<String>,
    #[serde(rename = "discountSetting")]
    discount_setting: Option<EpicDiscountSetting>,
}

#[derive(Deserialize, Default)]
struct EpicDiscountSetting {
    #[serde(rename = "discountPercentage")]
    discount_percentage: Option<f64>,
}

fn epic_free_slug(el: &EpicFreeEl) -> String {
    if let Some(cn) = &el.catalog_ns {
        if let Some(ms) = &cn.mappings {
            for m in ms {
                if m.page_type.as_deref() == Some("productHome") {
                    if let Some(s) = &m.page_slug {
                        if !s.is_empty() {
                            return s.clone();
                        }
                    }
                }
            }
        }
    }
    if let Some(oms) = &el.offer_mappings {
        for m in oms {
            if let Some(s) = &m.page_slug {
                if !s.is_empty() {
                    return s.clone();
                }
            }
        }
    }
    el.product_slug
        .clone()
        .or_else(|| el.url_slug.clone())
        .unwrap_or_default()
}

pub fn fetch_epic_free(cfg: &Config) -> Result<Vec<FreeGame>, String> {
    let url = format!(
        "https://store-site-backend-static.ak.epicgames.com/freeGamesPromotions?locale={}&country={}&allowCountries={}",
        cfg.locale, cfg.country, cfg.country
    );
    let raw = http_get(&url, false)?;
    let v: serde_json::Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let arr = v
        .pointer("/data/Catalog/searchStore/elements")
        .and_then(|x| x.as_array())
        .cloned()
        .unwrap_or_default();
    let now = chrono::Utc::now();
    let mut out: Vec<FreeGame> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for item in arr {
        let el: EpicFreeEl = match serde_json::from_value(item) {
            Ok(e) => e,
            Err(_) => continue,
        };
        let title = el.title.clone().unwrap_or_default();
        // у настоящей халявы итоговая цена 0
        let final_price = el
            .price
            .as_ref()
            .and_then(|p| p.total_price.as_ref())
            .and_then(|t| t.discount_price);
        let final_price = match final_price {
            Some(f) => f,
            None => {
                log(&format!("  пропуск {title}: нет данных о цене"));
                continue;
            }
        };
        if final_price != 0 {
            log(&format!("  пропуск {title}: итоговая цена {final_price}, не ноль"));
            continue;
        }
        let groups = match el.promotions.as_ref().and_then(|p| p.promotional_offers.as_ref()) {
            Some(g) => g,
            None => continue,
        };
        for g in groups {
            for off in g.promotional_offers.as_deref().unwrap_or(&[]) {
                let pct = off
                    .discount_setting
                    .as_ref()
                    .and_then(|d| d.discount_percentage)
                    .unwrap_or(-1.0);
                if pct != 0.0 {
                    continue; // обычная скидка, не халява
                }
                let (s, e) = match (
                    off.start_date.as_deref().and_then(parse_dt),
                    off.end_date.as_deref().and_then(parse_dt),
                ) {
                    (Some(a), Some(b)) => (a, b),
                    _ => continue,
                };
                if !(s <= now && now <= e) {
                    continue;
                }
                let id = el.id.clone().unwrap_or_default();
                if !seen.insert(id.clone()) {
                    continue;
                }
                out.push(FreeGame {
                    store: Store::Epic,
                    title: title.clone(),
                    end: off.end_date.clone(),
                    slug: Some(epic_free_slug(&el)),
                    offer_id: Some(id),
                    appid: None,
                    kind: "game".into(),
                });
            }
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
//  Steam
// ---------------------------------------------------------------------------
fn steam_search_json(cc: &str, locale: &str, extra: &str) -> Result<serde_json::Value, String> {
    let url = format!("{STEAM_SEARCH_URL}?query=&start=0&count=100&{extra}&infinite=1&cc={cc}&l={locale}");
    let raw = http_get(&url, true)?;
    serde_json::from_str(&raw).map_err(|e| format!("JSON: {e}"))
}

/// Строки поиска Steam (specials=1) -> скидки с ценами.
fn parse_steam_discount_rows(results_html: &str, currency: &str) -> Vec<Discount> {
    let row_re = regex::Regex::new(r#"(?s)<a\b[^>]*\bdata-ds-appid="(\d+)"[^>]*>(.*?)</a>"#).unwrap();
    let title_re = regex::Regex::new(r#"(?s)class="title">(.*?)</span>"#).unwrap();
    let disc_re = regex::Regex::new(r#"data-discount="(\d+)""#).unwrap();
    let final_re = regex::Regex::new(r#"data-price-final="(\d+)""#).unwrap();
    let img_re = regex::Regex::new(r#"<img src="([^"]+)""#).unwrap();
    let orig_re = regex::Regex::new(r#"(?s)class="discount_original_price">(.*?)</div>"#).unwrap();
    let fin_re = regex::Regex::new(r#"(?s)class="discount_final_price">(.*?)</div>"#).unwrap();

    let mut out = Vec::new();
    for m in row_re.captures_iter(results_html) {
        let appid = m.get(1).map(|x| x.as_str()).unwrap_or("");
        let inner = m.get(2).map(|x| x.as_str()).unwrap_or("");
        let title = match title_re.captures(inner).and_then(|c| c.get(1)) {
            Some(t) => strip_tags(t.as_str()),
            None => continue,
        };
        let pct: i64 = match disc_re.captures(inner).and_then(|c| c.get(1)).and_then(|x| x.as_str().parse().ok()) {
            Some(v) => v,
            None => continue,
        };
        let html_final: i64 = match final_re.captures(inner).and_then(|c| c.get(1)).and_then(|x| x.as_str().parse().ok()) {
            Some(v) => v,
            None => continue,
        };
        if pct <= 0 {
            continue;
        }
        let mut final_cents = html_final;
        if let Some(f) = fin_re.captures(inner).and_then(|c| c.get(1)).and_then(|x| parse_price_text(x.as_str())) {
            final_cents = f;
        }
        if final_cents <= 0 {
            continue;
        }
        let orig_cents = orig_re
            .captures(inner)
            .and_then(|c| c.get(1))
            .and_then(|x| parse_price_text(x.as_str()))
            .filter(|o| *o > final_cents)
            .unwrap_or_else(|| (final_cents as f64 / (1.0 - pct as f64 / 100.0)).round() as i64);
        let image = img_re
            .captures(inner)
            .and_then(|c| c.get(1))
            .map(|x| html_unescape(x.as_str()))
            .unwrap_or_default();
        out.push(Discount {
            store: Store::Steam,
            key: format!("steam:{appid}"),
            title,
            discount: pct,
            old_cents: orig_cents,
            new_cents: final_cents,
            old_text: fmt_money(orig_cents, currency),
            new_text: fmt_money(final_cents, currency),
            currency: currency.to_string(),
            url: format!("https://store.steampowered.com/app/{appid}/"),
            image,
            popularity: 0,
        });
    }
    out
}

/// Скидки Steam: поиск specials (100 строк) + топ-продажи со скидкой + блок featuredcategories.
pub fn fetch_steam_discounts(cfg: &Config, limit: usize) -> Result<Vec<Discount>, String> {
    let cc = if cfg.steam_country.is_empty() { &cfg.country } else { &cfg.steam_country };
    let locale = &cfg.locale;
    let currency = cc_currency(cc);
    let mut items: HashMap<String, Discount> = HashMap::new();
    let mut last_err: Option<String> = None;

    match steam_search_json(cc, locale, "specials=1") {
        Ok(data) => {
            if let Some(html) = data.get("results_html").and_then(|x| x.as_str()) {
                for d in parse_steam_discount_rows(html, currency) {
                    let appid = d.key.trim_start_matches("steam:").to_string();
                    items.insert(appid, d);
                }
            }
        }
        Err(e) => {
            log(&format!("Steam скидки (поиск): {e}"));
            last_err = Some(e);
        }
    }

    // топ-продажи со скидкой — основа сортировки «по популярности»
    let mut top_appids: Vec<String> = Vec::new();
    match steam_search_json(cc, locale, "specials=1&filter=topsellers") {
        Ok(data) => {
            if let Some(html) = data.get("results_html").and_then(|x| x.as_str()) {
                for d in parse_steam_discount_rows(html, currency) {
                    let appid = d.key.trim_start_matches("steam:").to_string();
                    if !top_appids.contains(&appid) {
                        top_appids.push(appid.clone());
                    }
                    items.entry(appid).or_insert(d);
                }
            }
        }
        Err(e) => log(&format!("Steam скидки (топ-продажи): {e}")),
    }

    let fc_url = format!("https://store.steampowered.com/api/featuredcategories?cc={cc}&l={locale}");
    match http_get(&fc_url, true).and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).map_err(|e| e.to_string())) {
        Ok(fc) => {
            if let Some(list) = fc.pointer("/specials/items").and_then(|x| x.as_array()) {
                for it in list {
                    let appid = match it.get("id") {
                        Some(v) => match v.as_str() {
                            Some(s) => s.to_string(),
                            None => v.as_i64().map(|n| n.to_string()).unwrap_or_default(),
                        },
                        None => continue,
                    };
                    let pct = it.get("discount_percent").and_then(|x| x.as_i64()).unwrap_or(0);
                    let orig = it.get("original_price").and_then(|x| x.as_i64()).unwrap_or(0);
                    let final_price = it.get("final_price").and_then(|x| x.as_i64()).unwrap_or(0);
                    if appid.is_empty() || pct <= 0 || orig <= 0 || final_price <= 0 {
                        continue;
                    }
                    let cur = it
                        .get("currency")
                        .and_then(|x| x.as_str())
                        .unwrap_or(currency)
                        .to_string();
                    let name = it.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    let header = it.get("header_image").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    let entry = items.entry(appid.clone()).or_insert_with(|| Discount {
                        store: Store::Steam,
                        key: format!("steam:{appid}"),
                        title: name.clone(),
                        discount: pct,
                        old_cents: orig,
                        new_cents: final_price,
                        old_text: fmt_money(orig, &cur),
                        new_text: fmt_money(final_price, &cur),
                        currency: cur.clone(),
                        url: format!("https://store.steampowered.com/app/{appid}/"),
                        image: header.clone(),
                        popularity: 0,
                    });
                    entry.title = if name.is_empty() { entry.title.clone() } else { name };
                    entry.discount = pct;
                    entry.old_cents = orig;
                    entry.new_cents = final_price;
                    entry.old_text = fmt_money(orig, &cur);
                    entry.new_text = fmt_money(final_price, &cur);
                    entry.currency = cur;
                    if !header.is_empty() {
                        entry.image = header;
                    }
                }
            }
        }
        Err(e) => {
            log(&format!("Steam скидки (featuredcategories): {e}"));
            if last_err.is_none() {
                last_err = Some(e);
            }
        }
    }

    if items.is_empty() {
        if let Some(e) = last_err {
            return Err(e);
        }
    }

    // популярность Steam: число отзывов по appid (для топ-продаж со скидкой)
    if !top_appids.is_empty() {
        let jobs: Vec<(String, PopSource)> = top_appids
            .iter()
            .take(60)
            .map(|a| (format!("s:{a}"), PopSource::SteamAppid(a.clone())))
            .collect();
        let pop = resolve_popularity(jobs);
        for (appid, d) in items.iter_mut() {
            d.popularity = *pop.get(&format!("s:{appid}")).unwrap_or(&0);
        }
    }

    let mut res: Vec<Discount> = items.into_values().collect();
    res.sort_by(|a, b| {
        b.discount
            .cmp(&a.discount)
            .then((b.old_cents - b.new_cents).cmp(&(a.old_cents - a.new_cents)))
    });
    res.truncate(limit);
    Ok(res)
}

fn steam_app_details(cfg: &Config, appid: &str) -> Result<serde_json::Value, String> {
    let cc = if cfg.steam_country.is_empty() { &cfg.country } else { &cfg.steam_country };
    let url = format!("{STEAM_APPDETAILS_URL}?appids={appid}&cc={cc}&l={}", cfg.locale);
    let raw = http_get(&url, true)?;
    let v: serde_json::Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let entry = v.get(appid).ok_or("нет appid в ответе")?;
    if entry.get("success").and_then(|s| s.as_bool()) != Some(true) {
        return Err("success != true".into());
    }
    entry.get("data").cloned().ok_or_else(|| "нет data".into())
}

fn steam_is_free_license(d: &serde_json::Value) -> bool {
    if let Some(pgs) = d.get("package_groups").and_then(|x| x.as_array()) {
        for pg in pgs {
            if let Some(subs) = pg.get("subs").and_then(|x| x.as_array()) {
                for sub in subs {
                    let is_free = sub.get("is_free_license").and_then(|x| x.as_bool()) == Some(true);
                    let zero = sub.get("price_in_cents_with_discount").and_then(|x| x.as_i64()) == Some(0);
                    if is_free && zero {
                        return true;
                    }
                }
            }
        }
    }
    d.pointer("/price_overview/discount_percent").and_then(|x| x.as_i64()) == Some(100)
}

/// Игры Steam, которые прямо сейчас бесплатны по акции (скидка 100%).
pub fn fetch_steam_free(cfg: &Config) -> Result<Vec<FreeGame>, String> {
    let cc = if cfg.steam_country.is_empty() { &cfg.country } else { &cfg.steam_country };
    let locale = &cfg.locale;
    let data = steam_search_json(cc, locale, "maxprice=free&specials=1")?;
    let html = data.get("results_html").and_then(|x| x.as_str()).unwrap_or("");
    let row_re = regex::Regex::new(r#"(?s)<a\b[^>]*\bdata-ds-appid="(\d+)"[^>]*>(.*?)</a>"#).unwrap();
    let disc_re = regex::Regex::new(r#"data-discount="(\d+)""#).unwrap();
    let final_re = regex::Regex::new(r#"data-price-final="(\d+)""#).unwrap();
    let mut cands: Vec<String> = Vec::new();
    for m in row_re.captures_iter(html) {
        let appid = match m.get(1) {
            Some(x) => x.as_str().to_string(),
            None => continue,
        };
        let inner = m.get(2).map(|x| x.as_str()).unwrap_or("");
        let pct: i64 = disc_re.captures(inner).and_then(|c| c.get(1)).and_then(|x| x.as_str().parse().ok()).unwrap_or(0);
        let final_price: i64 = final_re.captures(inner).and_then(|c| c.get(1)).and_then(|x| x.as_str().parse().ok()).unwrap_or(-1);
        if pct == 100 && final_price == 0 {
            cands.push(appid);
        }
    }

    let allowed: HashSet<String> = cfg.steam_types.iter().map(|t| t.to_lowercase()).collect();
    let mut out = Vec::new();
    for appid in cands {
        std::thread::sleep(Duration::from_millis(700));
        let d = match steam_app_details(cfg, &appid) {
            Ok(d) => d,
            Err(e) => {
                log(&format!("  [Steam] appdetails {appid}: {e}"));
                continue;
            }
        };
        let typ = d.get("type").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
        let name = d.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
        if !steam_is_free_license(&d) {
            log(&format!("  [Steam] {name}: бесплатная лицензия не подтвердилась — пропуск"));
            continue;
        }
        if !allowed.contains(&typ) {
            log(&format!(
                "  [Steam] {name}: тип '{typ}' не входит в steam_types {:?} — пропуск",
                cfg.steam_types
            ));
            continue;
        }
        out.push(FreeGame {
            store: Store::Steam,
            title: name,
            end: None,
            slug: None,
            offer_id: None,
            appid: Some(appid),
            kind: typ,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
//  открытие карточек
// ---------------------------------------------------------------------------
pub fn open_epic_card(slug: &str) -> Result<(), String> {
    if slug.is_empty() {
        return Err("пустой slug".into());
    }
    let url = format!("com.epicgames.launcher://store/p/{slug}");
    log(&format!("открываю: {url}"));
    open::that(&url).map_err(|e| e.to_string())
}

pub fn open_steam_card(appid: &str) -> Result<(), String> {
    if appid.is_empty() {
        return Err("пустой appid".into());
    }
    let uri = format!("steam://url/StoreAppPage/{appid}");
    log(&format!("открываю: {uri}"));
    open::that(&uri).or_else(|_| {
        log("Steam-клиент не открылся — пробую браузер");
        open::that(format!("https://store.steampowered.com/app/{appid}/"))
    })
    .map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
//  сбор халявы
// ---------------------------------------------------------------------------
pub struct CheckOutcome {
    pub free_total: usize,
    pub opened: Vec<(Store, String)>,
    pub failed: Vec<(Store, String)>,
    pub errors: Vec<String>,
}

fn notify_text(opened: &[&FreeGame]) -> Option<(String, String)> {
    if opened.len() == 1 {
        let g = opened[0];
        return Some(match g.store {
            Store::Epic => {
                let body = match g.end.as_deref() {
                    Some(e) => format!("Бесплатно до {}. Карточка открыта — забери игру.", fmt_date_local(e)),
                    None => "Карточка открыта — забери игру.".to_string(),
                };
                (format!("Epic: {}", g.title), body)
            }
            Store::Steam => {
                let suffix = if g.kind == "dlc" { " (DLC)" } else { "" };
                (
                    format!("Steam: {}{suffix}", g.title),
                    "Скидка 100% — бесплатно. Карточка открыта — забери.".to_string(),
                )
            }
        });
    }
    let mut parts: Vec<String> = Vec::new();
    for (name, store) in [("Epic", Store::Epic), ("Steam", Store::Steam)] {
        let titles: Vec<&str> = opened.iter().filter(|g| g.store == store).map(|g| g.title.as_str()).collect();
        if !titles.is_empty() {
            parts.push(format!("{name}: {}", titles.join(", ")));
        }
    }
    Some((
        format!("Халява: {}", opened.len()),
        format!("{}. Карточки открыты — забери.", parts.join(". ")),
    ))
}

fn spawn_notify(title: &str, body: &str) {
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe).arg("--notify").arg(title).arg(body).spawn();
    }
}

/// Полный цикл: витрина -> новые игры -> открыть карточки -> уведомление.
pub fn collect_check(cfg: &Config, force: bool, dry_run: bool, notify: bool) -> CheckOutcome {
    let mut out = CheckOutcome { free_total: 0, opened: vec![], failed: vec![], errors: vec![] };
    let mut free: Vec<FreeGame> = Vec::new();

    match fetch_epic_free(cfg) {
        Ok(v) => {
            for g in &v {
                log(&format!(
                    "  [Epic]  {} | {} | до {}",
                    g.title,
                    g.slug.clone().unwrap_or_default(),
                    g.end.as_deref().map(fmt_date_local).unwrap_or_default()
                ));
            }
            free.extend(v);
        }
        Err(e) => {
            log(&format!("Epic: не смог получить витрину: {e}"));
            out.errors.push(format!("Epic: {e}"));
        }
    }
    if cfg.steam_enabled {
        match fetch_steam_free(cfg) {
            Ok(v) => {
                for g in &v {
                    log(&format!(
                        "  [Steam] {} | app {} | {}",
                        g.title,
                        g.appid.clone().unwrap_or_default(),
                        g.kind
                    ));
                }
                free.extend(v);
            }
            Err(e) => {
                log(&format!("Steam: не смог получить список: {e}"));
                out.errors.push(format!("Steam: {e}"));
            }
        }
    }
    out.free_total = free.len();
    log(&format!("бесплатно сейчас: {}", free.len()));
    if dry_run {
        log("только показал список, карточки не открываю");
        return out;
    }

    let mut state = load_state();
    let todo: Vec<FreeGame> = free
        .into_iter()
        .filter(|g| {
            if force {
                return true;
            }
            match g.store {
                Store::Epic => !state.opened.contains_key(g.offer_id.as_deref().unwrap_or("")),
                Store::Steam => !state.steam_opened.contains_key(g.appid.as_deref().unwrap_or("")),
            }
        })
        .collect();

    if todo.is_empty() {
        log("новых бесплатных игр нет — карточки уже открывались");
        return out;
    }
    let now = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let mut opened_games: Vec<&FreeGame> = Vec::new();
    for g in &todo {
        let res = match g.store {
            Store::Epic => open_epic_card(g.slug.as_deref().unwrap_or("")),
            Store::Steam => open_steam_card(g.appid.as_deref().unwrap_or("")),
        };
        match res {
            Ok(()) => {
                out.opened.push((g.store, g.title.clone()));
                opened_games.push(g);
                match g.store {
                    Store::Epic => {
                        if let Some(id) = &g.offer_id {
                            state.opened.insert(
                                id.clone(),
                                OpenedEntry {
                                    title: g.title.clone(),
                                    end: g.end.clone(),
                                    at: now.clone(),
                                    r#type: None,
                                },
                            );
                        }
                    }
                    Store::Steam => {
                        if let Some(id) = &g.appid {
                            state.steam_opened.insert(
                                id.clone(),
                                OpenedEntry {
                                    title: g.title.clone(),
                                    end: None,
                                    at: now.clone(),
                                    r#type: Some(g.kind.clone()),
                                },
                            );
                        }
                    }
                }
                save_state(&state);
            }
            Err(e) => {
                log(&format!("не удалось открыть {}: {e}", g.title));
                out.failed.push((g.store, g.title.clone()));
            }
        }
        std::thread::sleep(Duration::from_millis(3500));
    }
    log(&format!("открыто карточек: {} из {}", out.opened.len(), todo.len()));

    if notify {
        if let Some((title, body)) = notify_text(&opened_games) {
            spawn_notify(&title, &body);
        } else if !out.failed.is_empty() {
            spawn_notify("Халява", &format!("Нашёл {}, но открыть не смог. Смотри лог.", out.failed.len()));
        }
    }
    out
}

// ---------------------------------------------------------------------------
//  автозапуск (планировщик + HKCU Run)
// ---------------------------------------------------------------------------
fn hide_console(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
}

pub fn ensure_autostart() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_s = exe.to_string_lossy().to_string();
    let arg = format!("\"{exe_s}\" --auto");

    let run_ok = {
        let mut cmd = Command::new("reg");
        cmd.args([
            "add",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "Freebies",
            "/t",
            "REG_SZ",
            "/d",
            &arg,
            "/f",
        ]);
        hide_console(&mut cmd);
        cmd.status().map(|s| s.success()).unwrap_or(false)
    };
    let task_ok = {
        let mut cmd = Command::new("schtasks");
        cmd.args(["/Create", "/TN", "Freebies", "/TR", &arg, "/SC", "DAILY", "/ST", "19:40", "/F"]);
        hide_console(&mut cmd);
        cmd.status().map(|s| s.success()).unwrap_or(false)
    };
    if run_ok && task_ok {
        Ok(())
    } else {
        Err(format!("автозапуск: Run={run_ok}, Task={task_ok}"))
    }
}

pub fn remove_autostart() -> Result<(), String> {
    let mut cmd = Command::new("reg");
    cmd.args(["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "Freebies", "/f"]);
    hide_console(&mut cmd);
    let _ = cmd.status();
    let mut cmd2 = Command::new("schtasks");
    cmd2.args(["/Delete", "/TN", "Freebies", "/F"]);
    hide_console(&mut cmd2);
    let _ = cmd2.status();
    Ok(())
}

// ---------------------------------------------------------------------------
//  превью-картинки 176x84 (RGBA)
// ---------------------------------------------------------------------------
pub const THUMB_W: usize = 176;
pub const THUMB_H: usize = 84;

pub fn load_thumb(url: &str) -> Result<(usize, usize, Vec<u8>), String> {
    if url.is_empty() {
        return Err("пустой url".into());
    }
    let dir = cache_dir();
    let _ = fs::create_dir_all(&dir);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(url, &mut hasher);
    let path = dir.join(format!("{:016x}.img", std::hash::Hasher::finish(&hasher)));
    let bytes = match fs::read(&path) {
        Ok(b) if !b.is_empty() => b,
        _ => {
            let b = http_bytes(url)?;
            let _ = fs::write(&path, &b);
            b
        }
    };
    let img = image::load_from_memory(&bytes).map_err(|e| format!("decode: {e}"))?;
    let rgb = img.to_rgb8();
    let (w, h) = (rgb.width().max(1), rgb.height().max(1));
    let (tw, th) = (THUMB_W as u32, THUMB_H as u32);
    let scale = (tw as f32 / w as f32).max(th as f32 / h as f32);
    let nw = ((w as f32 * scale).ceil() as u32).max(tw);
    let nh = ((h as f32 * scale).ceil() as u32).max(th);
    let resized = image::imageops::resize(&rgb, nw, nh, image::imageops::FilterType::Triangle);
    let x0 = (resized.width() - tw) / 2;
    let y0 = (resized.height() - th) / 2;
    let cropped = image::imageops::crop_imm(&resized, x0, y0, tw, th).to_image();
    let mut rgba = Vec::with_capacity((tw * th * 4) as usize);
    for p in cropped.pixels() {
        rgba.extend_from_slice(&[p[0], p[1], p[2], 255]);
    }
    Ok((tw as usize, th as usize, rgba))
}

/// Уведомление об ошибке/статусе для GUI (через тот же канал, что и всё остальное).
pub type StatusSender = Sender<String>;

#[allow(dead_code)]
pub fn send_status(tx: &StatusSender, msg: impl Into<String>) {
    let _ = tx.send(msg.into());
}

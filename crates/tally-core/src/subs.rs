//! Subtitles from OpenSubtitles.com (REST API v1) and SubDL. Each API key is supplied by the user
//! and kept in the system credential store; nothing here ever writes it down or echoes it.
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::error::{Error, Result};

const API: &str = "https://api.opensubtitles.com/api/v1";
const AGENT: &str = "TidyPlayIPTV v0.1";

#[derive(Debug, Default, Clone)]
pub struct Query {
    pub title: String,
    pub year: Option<i32>,
    /// `movie` or `episode`
    pub kind: String,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    /// Comma separated language codes: `ar,en`
    pub languages: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// `opensubtitles` or `subdl`
    pub provider: String,
    /// Stable id: the OpenSubtitles file id, or a hash of the SubDL link.
    pub file_id: i64,
    /// SubDL only: download path.
    pub link: String,
    pub language: String,
    pub release: String,
    pub downloads: i64,
    pub hearing_impaired: bool,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(std::time::Duration::from_secs(15)))
        .timeout_recv_response(Some(std::time::Duration::from_secs(40)))
        .http_status_as_error(false)
        .build()
        .into()
}

fn fail(what: &str, status: u16, body: &str) -> Error {
    let msg = serde_json::from_str::<Value>(body).ok().and_then(|v| v.get("message").and_then(|m| m.as_str().map(String::from))).unwrap_or_default();
    Error::Http(match status {
        401 | 403 => format!("{what}: the subtitle service refused the key ({msg}). Check the API key in Settings."),
        406 => format!("{what}: the download limit for today is used up. {msg}"),
        429 => format!("{what}: too many requests, try again in a moment."),
        _ => format!("{what}: status {status} {msg}"),
    })
}

fn get_text(key: &str, url: &str, query: &[(&str, String)]) -> Result<String> {
    let mut req = agent().get(url).header("Api-Key", key).header("User-Agent", AGENT).header("Accept", "application/json");
    for (k, v) in query {
        req = req.query(k, v);
    }
    let mut resp = req.call().map_err(|e| Error::Http(format!("could not reach the subtitle service ({e})")))?;
    let status = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().map_err(|e| Error::Http(e.to_string()))?;
    if status >= 400 {
        return Err(fail("search", status, &body));
    }
    Ok(body)
}

pub fn parse_hits(json: &str) -> Vec<Hit> {
    let v: Value = serde_json::from_str(json).unwrap_or(Value::Null);
    let mut out: Vec<Hit> = Vec::new();
    for d in v.get("data").and_then(|d| d.as_array()).into_iter().flatten() {
        let a = &d["attributes"];
        let Some(file) = a["files"].as_array().and_then(|f| f.first()) else { continue };
        let Some(file_id) = file["file_id"].as_i64() else { continue };
        out.push(Hit {
            provider: "opensubtitles".into(),
            link: String::new(),
            file_id,
            language: a["language"].as_str().unwrap_or("").to_string(),
            release: a["release"].as_str().filter(|s| !s.is_empty()).or_else(|| file["file_name"].as_str()).unwrap_or("").to_string(),
            downloads: a["download_count"].as_i64().unwrap_or(0),
            hearing_impaired: a["hearing_impaired"].as_bool().unwrap_or(false),
        });
    }
    out
}

pub fn search_os(key: &str, q: &Query) -> Result<Vec<Hit>> {
    if key.is_empty() {
        return Err(Error::Account("add your OpenSubtitles API key in Settings first".into()));
    }
    let mut p: Vec<(&str, String)> = vec![("query", q.title.clone()), ("languages", q.languages.clone()), ("order_by", "download_count".into()), ("order_direction", "desc".into())];
    if q.kind == "episode" {
        p.push(("type", "episode".into()));
        if let Some(s) = q.season { p.push(("season_number", s.to_string())); }
        if let Some(e) = q.episode { p.push(("episode_number", e.to_string())); }
    } else {
        p.push(("type", "movie".into()));
        if let Some(y) = q.year { p.push(("year", y.to_string())); }
    }
    // the API wants parameters in alphabetical order for cache friendliness; harmless otherwise
    p.sort_by(|a, b| a.0.cmp(b.0));
    let body = get_text(key, &format!("{API}/subtitles"), &p)?;
    Ok(parse_hits(&body))
}

/// Download one subtitle into `dir` (cached by file id, so a second request never goes online).
pub fn download_os(key: &str, file_id: i64, dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("{file_id}.srt"));
    if path.exists() {
        return Ok(path);
    }
    if key.is_empty() {
        return Err(Error::Account("add your OpenSubtitles API key in Settings first".into()));
    }
    let ag = agent();
    let mut resp = ag
        .post(&format!("{API}/download"))
        .header("Api-Key", key)
        .header("User-Agent", AGENT)
        .header("Accept", "application/json")
        .header("Content-Type", "application/json")
        .send(serde_json::json!({ "file_id": file_id, "sub_format": "srt" }).to_string())
        .map_err(|e| Error::Http(format!("could not reach the subtitle service ({e})")))?;
    let status = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().map_err(|e| Error::Http(e.to_string()))?;
    if status >= 400 {
        return Err(fail("download", status, &body));
    }
    let link = serde_json::from_str::<Value>(&body).ok().and_then(|v| v["link"].as_str().map(String::from)).ok_or_else(|| Error::Http("the subtitle service sent no download link".into()))?;
    let mut file = ag.get(&link).header("User-Agent", AGENT).call().map_err(|e| Error::Http(format!("could not download the subtitle ({e})")))?;
    let bytes = file.body_mut().with_config().limit(5_000_000).read_to_vec().map_err(|e| Error::Http(e.to_string()))?;
    // write beside, then rename, so a half-written file is never taken for a cached one
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, &path)?;
    Ok(path)
}

// ---------------------------------------------------------------------------------------------
// SubDL (https://subdl.com): free API key, results arrive as zip archives holding an .srt.

const SUBDL: &str = "https://api.subdl.com/api/v1/subtitles";
const SUBDL_DL: &str = "https://dl.subdl.com";

/// FNV-1a, positive, so a link gets the same id on every run (used as the cache name).
pub fn link_id(link: &str) -> i64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in link.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    (h & 0x7fff_ffff_ffff) as i64
}

fn subdl_lang(c: &str) -> String {
    match c.to_ascii_lowercase().as_str() {
        "arabic" | "ar" => "ar".into(),
        "english" | "en" => "en".into(),
        o => o.to_string(),
    }
}

pub fn parse_subdl(json: &str) -> Vec<Hit> {
    let v: Value = serde_json::from_str(json).unwrap_or(Value::Null);
    let mut out = Vec::new();
    for d in v.get("subtitles").and_then(|d| d.as_array()).into_iter().flatten() {
        let Some(link) = d["url"].as_str().filter(|u| u.ends_with(".zip")) else { continue };
        let lang = d["language"].as_str().or_else(|| d["lang"].as_str()).unwrap_or("");
        let release = d["release_name"].as_str().filter(|s| !s.is_empty()).or_else(|| d["name"].as_str()).unwrap_or("");
        out.push(Hit {
            provider: "subdl".into(),
            file_id: link_id(link),
            link: link.to_string(),
            language: subdl_lang(lang),
            release: release.to_string(),
            downloads: d["downloads"].as_i64().or_else(|| d["download_count"].as_i64()).unwrap_or(0),
            hearing_impaired: d["hi"].as_bool().unwrap_or(false),
        });
    }
    out
}

pub fn search_subdl(key: &str, q: &Query) -> Result<Vec<Hit>> {
    if key.is_empty() {
        return Err(Error::Account("add your SubDL API key in Settings first".into()));
    }
    let mut req = agent()
        .get(SUBDL)
        .header("User-Agent", AGENT)
        .query("api_key", key)
        .query("film_name", &q.title)
        .query("languages", q.languages.to_ascii_uppercase())
        .query("subs_per_page", "30");
    if q.kind == "episode" {
        req = req.query("type", "tv");
        if let Some(s) = q.season { req = req.query("season_number", s.to_string()); }
        if let Some(e) = q.episode { req = req.query("episode_number", e.to_string()); }
    } else {
        req = req.query("type", "movie");
        if let Some(y) = q.year { req = req.query("year", y.to_string()); }
    }
    let mut resp = req.call().map_err(|e| Error::Http(format!("could not reach SubDL ({e})")))?;
    let status = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().map_err(|e| Error::Http(e.to_string()))?;
    if status >= 400 {
        let msg = serde_json::from_str::<Value>(&body).ok().and_then(|v| v["error"].as_str().map(String::from)).unwrap_or_default();
        return Err(Error::Http(match status {
            401 | 403 => format!("SubDL refused the key ({msg}). Check the SubDL API key in Settings."),
            429 => "SubDL: too many requests, try again in a moment.".into(),
            _ => format!("SubDL: status {status} {msg}"),
        }));
    }
    Ok(parse_subdl(&body))
}

/// Pull the first subtitle file out of a SubDL zip.
fn first_subtitle(zip_bytes: &[u8]) -> Result<Vec<u8>> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).map_err(|e| Error::Http(format!("the subtitle archive is damaged ({e})")))?;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| Error::Http(e.to_string()))?;
        let name = f.name().map(|n| n.to_ascii_lowercase()).unwrap_or_default();
        if name.ends_with(".srt") || name.ends_with(".vtt") {
            let mut buf = Vec::new();
            f.by_ref().take(5_000_000).read_to_end(&mut buf)?;
            return Ok(buf);
        }
    }
    Err(Error::Http("no subtitle file inside the archive".into()))
}

pub fn download_subdl(link: &str, dir: &Path) -> Result<PathBuf> {
    if !link.starts_with("/subtitle/") || !link.ends_with(".zip") || link.contains("..") {
        return Err(Error::Http("not a SubDL subtitle link".into()));
    }
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("{}.srt", link_id(link)));
    if path.exists() {
        return Ok(path);
    }
    let mut r = agent().get(&format!("{SUBDL_DL}{link}")).header("User-Agent", AGENT).call().map_err(|e| Error::Http(format!("could not download the subtitle ({e})")))?;
    let bytes = r.body_mut().with_config().limit(10_000_000).read_to_vec().map_err(|e| Error::Http(e.to_string()))?;
    let srt = first_subtitle(&bytes)?;
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, srt)?;
    std::fs::rename(&tmp, &path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_search_results() {
        let j = r#"{"total_count":2,"data":[
          {"id":"1","attributes":{"language":"ar","release":"Movie.2020.1080p","download_count":900,"hearing_impaired":false,"files":[{"file_id":111,"file_name":"a.srt"}]}},
          {"id":"2","attributes":{"language":"en","release":"","download_count":5,"hearing_impaired":true,"files":[{"file_id":222,"file_name":"b.srt"}]}},
          {"id":"3","attributes":{"language":"fr","files":[]}}]}"#;
        let h = parse_hits(j);
        assert_eq!(h.len(), 2);
        assert_eq!(h[0], Hit { provider: "opensubtitles".into(), link: String::new(), file_id: 111, language: "ar".into(), release: "Movie.2020.1080p".into(), downloads: 900, hearing_impaired: false });
        assert_eq!(h[1].release, "b.srt");
        assert!(h[1].hearing_impaired);
        assert!(parse_hits("not json").is_empty());
    }

    #[test]
    fn reads_subdl_results() {
        let j = r#"{"status":true,"subtitles":[
          {"release_name":"Movie.2020.WEB","name":"SUBDL::x","lang":"arabic","language":"AR","url":"/subtitle/1-2.zip"},
          {"release_name":"Other","language":"EN","url":"/subtitle/3-4.zip","hi":true},
          {"release_name":"bad","language":"EN","url":"/x.exe"}]}"#;
        let h = parse_subdl(j);
        assert_eq!(h.len(), 2);
        assert_eq!(h[0].language, "ar");
        assert_eq!(h[0].link, "/subtitle/1-2.zip");
        assert_eq!(h[0].file_id, link_id("/subtitle/1-2.zip"));
        assert!(h[1].hearing_impaired);
        assert!(parse_subdl("nope").is_empty());
    }

    #[test]
    fn takes_the_srt_out_of_a_zip() {
        use std::io::Write;
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default();
            w.start_file("readme.txt", o).unwrap();
            w.write_all(b"hi").unwrap();
            w.start_file("a.srt", o).unwrap();
            w.write_all(b"1\n00:00:01,000 --> 00:00:02,000\nhey\n").unwrap();
            w.finish().unwrap();
        }
        let out = first_subtitle(&buf.into_inner()).unwrap();
        assert!(String::from_utf8(out).unwrap().contains("hey"));
        assert!(download_subdl("/../evil.zip", &std::env::temp_dir()).is_err());
    }

    #[test]
    fn a_cached_file_needs_no_key_or_network() {
        let dir = std::env::temp_dir().join(format!("elara-subs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("7.srt"), "1\n00:00:01,000 --> 00:00:02,000\nhi\n").unwrap();
        assert_eq!(download_os("", 7, &dir).unwrap(), dir.join("7.srt"));
        std::fs::remove_dir_all(&dir).ok();
    }
}

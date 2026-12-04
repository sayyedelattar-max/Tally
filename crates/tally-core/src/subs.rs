//! Subtitles from OpenSubtitles.com (REST API v1). The app's own API key is supplied by the user
//! and kept in the system credential store; nothing here ever writes it down or echoes it.
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::error::{Error, Result};

const API: &str = "https://api.opensubtitles.com/api/v1";
const AGENT: &str = "ElaraIPTV v0.1";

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
    pub file_id: i64,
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
            file_id,
            language: a["language"].as_str().unwrap_or("").to_string(),
            release: a["release"].as_str().filter(|s| !s.is_empty()).or_else(|| file["file_name"].as_str()).unwrap_or("").to_string(),
            downloads: a["download_count"].as_i64().unwrap_or(0),
            hearing_impaired: a["hearing_impaired"].as_bool().unwrap_or(false),
        });
    }
    out
}

pub fn search(key: &str, q: &Query) -> Result<Vec<Hit>> {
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
pub fn download(key: &str, file_id: i64, dir: &Path) -> Result<PathBuf> {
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
        assert_eq!(h[0], Hit { file_id: 111, language: "ar".into(), release: "Movie.2020.1080p".into(), downloads: 900, hearing_impaired: false });
        assert_eq!(h[1].release, "b.srt");
        assert!(h[1].hearing_impaired);
        assert!(parse_hits("not json").is_empty());
    }

    #[test]
    fn a_cached_file_needs_no_key_or_network() {
        let dir = std::env::temp_dir().join(format!("elara-subs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("7.srt"), "1\n00:00:01,000 --> 00:00:02,000\nhi\n").unwrap();
        assert_eq!(download("", 7, &dir).unwrap(), dir.join("7.srt"));
        std::fs::remove_dir_all(&dir).ok();
    }
}

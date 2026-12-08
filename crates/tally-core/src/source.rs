//! Playlists that are not Xtream accounts: a link to an M3U / M3U8 list, or a list the user pasted
//! or picked as a file, plus an optional XMLTV guide link (plain or gzip).

use crate::m3u::parse_m3u;
use crate::model::Channel;
use crate::{Error, Result};
use std::io::{BufRead, BufReader};
use std::time::Duration;

const AGENTS: [&str; 3] = ["VLC/3.0.20 LibVLC/3.0.20", "IPTVSmartersPro", "okhttp/4.12.0"];

/// What an address the user pasted turns out to be.
#[derive(Debug, PartialEq, Eq)]
pub enum Link {
    /// An Xtream account written as a `get.php?username=…&password=…` style address.
    Xtream { host: String, user: String, pass: String },
    /// Any other address: treat it as an M3U list.
    M3u(String),
}

/// Recognise the long Xtream links providers hand out, so the user can paste them as they are.
pub fn classify(link: &str) -> Result<Link> {
    let link = link.trim();
    let link = if link.contains("://") { link.to_string() } else { format!("http://{link}") };
    let u = url::Url::parse(&link).map_err(|_| Error::Account("that is not a valid address".into()))?;
    if !matches!(u.scheme(), "http" | "https") {
        return Err(Error::Account("the address must start with http:// or https://".into()));
    }
    let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
    let file = u.path().rsplit('/').next().unwrap_or("");
    if matches!(file, "get.php" | "player_api.php" | "xmltv.php" | "panel_api.php") {
        if let (Some(user), Some(pass)) = (q.get("username"), q.get("password")) {
            let mut host = format!("{}://{}", u.scheme(), u.host_str().unwrap_or(""));
            if let Some(p) = u.port() {
                host.push_str(&format!(":{p}"));
            }
            let dir = u.path().trim_end_matches(file).trim_end_matches('/');
            host.push_str(dir);
            return Ok(Link::Xtream { host, user: user.clone(), pass: pass.clone() });
        }
    }
    Ok(Link::M3u(link))
}

/// The address without anything secret in it (no query, no login), for showing in lists.
pub fn display(link: &str) -> String {
    match url::Url::parse(link) {
        Ok(u) => format!("{}{}", u.host_str().unwrap_or(""), if u.path() == "/" { "" } else { u.path() }),
        Err(_) => "link".into(),
    }
}

fn scrub(msg: &str, link: &str) -> String {
    msg.replace(link, "the link")
}

/// Open a link for reading. Several client names are tried, because some servers answer only players.
pub fn open(link: &str) -> Result<Box<dyn BufRead>> {
    let mut last = String::new();
    for ua in AGENTS {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .user_agent(ua)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(120)))
            .build()
            .into();
        match agent.get(link).call() {
            Ok(resp) => {
                let body = resp.into_body();
                let mut rd = BufReader::new(body.into_with_config().limit(u64::MAX).reader());
                // gzip files are common for guides
                let gz = rd.fill_buf().map(|b| b.starts_with(&[0x1f, 0x8b])).unwrap_or(false);
                return Ok(if gz { Box::new(BufReader::new(flate2::read::GzDecoder::new(rd))) } else { Box::new(rd) });
            }
            Err(ureq::Error::StatusCode(c)) if c != 403 && c != 404 => return Err(Error::Http(format!("http status: {c}"))),
            Err(ureq::Error::StatusCode(c)) => last = format!("http status: {c}"),
            Err(e) => last = scrub(&e.to_string(), link),
        }
    }
    if ["10050", "10051", "10065"].iter().any(|c| last.contains(&format!("os error {c}"))) {
        return Err(Error::Http("this computer has no internet connection right now. Check the Wi-Fi or the router, then try again.".into()));
    }
    Err(Error::Http(format!("could not open the link ({last}). Check the address and that this computer can open it.")))
}

/// Read every channel of an M3U list (from a link, or from text already in memory).
pub fn read_m3u(mut reader: impl BufRead) -> Result<Vec<Channel>> {
    // a web page or an error message instead of a list
    let head = reader.fill_buf().map(|b| String::from_utf8_lossy(&b[..b.len().min(64)]).trim_start().to_lowercase()).unwrap_or_default();
    if head.starts_with("<!doctype") || head.starts_with("<html") || head.starts_with('{') {
        return Err(Error::Account("the link did not return an M3U list (it returned a web page or data). Check the address.".into()));
    }
    let mut list = Vec::new();
    parse_m3u(reader, |c| list.push(c)).map_err(|e| Error::Http(e.to_string()))?;
    if list.is_empty() {
        return Err(Error::Account("no channels were found in this list. Is it an M3U file?".into()));
    }
    Ok(list)
}

/// Keep only what people look at: from 6 hours ago to 2 days ahead.
pub fn read_guide(reader: impl BufRead, from: i64, to: i64) -> Result<Vec<crate::model::Programme>> {
    let mut keep = Vec::new();
    crate::xmltv::parse_xmltv(reader, |p| {
        if p.stop > from && p.start < to {
            keep.push(p);
        }
    })?;
    Ok(keep)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_xtream_links_become_accounts() {
        let l = classify("http://prov.example:8080/get.php?username=ann&password=p%40ss&type=m3u_plus&output=ts").unwrap();
        assert_eq!(l, Link::Xtream { host: "http://prov.example:8080".into(), user: "ann".into(), pass: "p@ss".into() });
        let l = classify("prov.example/player_api.php?username=a&password=b").unwrap();
        assert!(matches!(l, Link::Xtream { ref host, .. } if host == "http://prov.example"));
    }

    #[test]
    fn other_links_are_lists() {
        assert_eq!(classify("https://x.example/list.m3u8?token=1").unwrap(), Link::M3u("https://x.example/list.m3u8?token=1".into()));
        assert!(classify("ftp://x/y").is_err());
        assert_eq!(display("https://x.example/a/list.m3u?token=SECRET"), "x.example/a/list.m3u");
    }

    #[test]
    fn m3u_text_is_read_and_junk_is_refused() {
        let text = "#EXTM3U\n#EXTINF:-1 group-title=\"News\",Harbor News\nhttp://s/1.m3u8\n";
        assert_eq!(read_m3u(std::io::Cursor::new(text)).unwrap().len(), 1);
        assert!(read_m3u(std::io::Cursor::new("<html>login</html>")).is_err());
        assert!(read_m3u(std::io::Cursor::new("hello")).is_ok()); // a bare line is kept as a channel
        assert!(read_m3u(std::io::Cursor::new("")).is_err());
    }
}

/// Look for an Xtream login inside the stream addresses of an M3U list, e.g.
/// `http://host:8080/live/USER/PASS/123.ts` or `http://host/USER/PASS/123`. All sampled addresses must
/// agree on the server and the login, otherwise nothing is guessed.
pub fn detect_xtream(text: &str) -> Option<(String, String, String)> {
    let mut found: Option<(String, String, String)> = None;
    let mut seen = 0;
    for line in text.lines().map(str::trim).filter(|l| l.starts_with("http://") || l.starts_with("https://")) {
        let u = url::Url::parse(line).ok()?;
        let segs: Vec<&str> = u.path_segments()?.collect();
        let (user, pass) = match segs.as_slice() {
            [kind, user, pass, _] if matches!(*kind, "live" | "movie" | "series") => (*user, *pass),
            [user, pass, last] if !user.is_empty() && !pass.is_empty() && last.split('.').next().is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())) => (*user, *pass),
            _ => return None,
        };
        let mut host = format!("{}://{}", u.scheme(), u.host_str()?);
        if let Some(port) = u.port() {
            host.push_str(&format!(":{port}"));
        }
        let cur = (host, percent_decode(user), percent_decode(pass));
        match &found {
            None => found = Some(cur),
            Some(f) if *f == cur => {}
            Some(_) => return None,
        }
        seen += 1;
        if seen >= 25 {
            break;
        }
    }
    found
}

fn percent_decode(s: &str) -> String {
    url::form_urlencoded::parse(format!("k={}", s.replace('+', "%2B")).as_bytes()).next().map(|(_, v)| v.into_owned()).unwrap_or_else(|| s.to_string())
}

#[cfg(test)]
mod detect_tests {
    use super::detect_xtream;

    #[test]
    fn finds_a_login_inside_stream_addresses() {
        let l = "#EXTM3U\n#EXTINF:-1,A\nhttp://h.tv:8080/live/u1/p%40ss/10.m3u8\n#EXTINF:-1,B\nhttp://h.tv:8080/movie/u1/p%40ss/77.mp4\n";
        assert_eq!(detect_xtream(l), Some(("http://h.tv:8080".into(), "u1".into(), "p@ss".into())));
        assert_eq!(detect_xtream("#EXTM3U\nhttp://h.tv/u/p/5\n").unwrap().1, "u");
        assert!(detect_xtream("http://h.tv/live/a/b/1.ts\nhttp://h.tv/live/c/d/2.ts\n").is_none());
        assert!(detect_xtream("http://s/1.m3u8\nhttp://s/2.m3u8\n").is_none());
    }
}

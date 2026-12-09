//! The user's saved playlists: what the Playlists screen lists, edits and refreshes.
//!
//! Layout inside the app data folder:
//!
//! * `playlists.json`  names, server, username, subscription details (never the password)
//! * `playlist-<id>.db` one channel database per playlist
//!
//! Passwords go through the [`Secrets`] trait, which the desktop app backs with the operating
//! system's credential store. They are never written to the folder.

use crate::xtream::XtreamClient;
use crate::{Error, Result, Store};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Somewhere safe to keep one password per playlist id.
pub trait Secrets: Send + Sync {
    fn get(&self, id: &str) -> Option<String>;
    fn set(&self, id: &str, secret: &str) -> Result<()>;
    fn delete(&self, id: &str);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistMeta {
    pub id: String,
    pub name: String,
    pub host: String,
    pub user: String,
    pub status: String,
    pub expires_at: Option<i64>,
    pub trial: bool,
    pub max_connections: Option<u32>,
    pub active_connections: Option<u32>,
    pub channels: i64,
    pub updated_at: i64,
    /// `xtream` (a provider account) or `m3u` (a list from a link, a file or pasted text).
    pub kind: String,
}

fn write_m3u_header(out: &mut impl std::io::Write) -> std::io::Result<()> {
    writeln!(out, "#EXTM3U")
}

fn attr(v: &str) -> String {
    v.replace(['"', '\r', '\n'], " ")
}

#[allow(clippy::too_many_arguments)]
fn write_m3u_entry(out: &mut impl std::io::Write, name: &str, group: &str, logo: &str, tvg_id: &str, number: Option<i64>, url: &str, full: bool) -> std::io::Result<()> {
    let name = name.replace(['\r', '\n'], " ");
    if full {
        let mut line = String::from("#EXTINF:-1");
        if !tvg_id.is_empty() {
            line.push_str(&format!(" tvg-id=\"{}\"", attr(tvg_id)));
        }
        line.push_str(&format!(" tvg-name=\"{}\"", attr(&name)));
        if !logo.is_empty() {
            line.push_str(&format!(" tvg-logo=\"{}\"", attr(logo)));
        }
        if let Some(n) = number.filter(|n| *n > 0) {
            line.push_str(&format!(" tvg-chno=\"{n}\""));
        }
        if !group.is_empty() {
            line.push_str(&format!(" group-title=\"{}\"", attr(group)));
        }
        writeln!(out, "{line},{name}")?;
    } else {
        writeln!(out, "#EXTINF:-1,{name}")?;
    }
    writeln!(out, "{url}")
}

/// Give a stream address the requested container (`ts` or `m3u8`); empty keeps it as saved.
fn with_ext(url: &str, output: &str) -> String {
    if output.is_empty() {
        return url.to_string();
    }
    let (head, last) = url.rsplit_once('/').unwrap_or(("", url));
    let stem = last.split(['?', '#']).next().unwrap_or(last);
    let stem = stem.rsplit_once('.').map(|(s, _)| s).unwrap_or(stem);
    if head.is_empty() { format!("{stem}.{output}") } else { format!("{head}/{stem}.{output}") }
}

/// An Xtream login (server, user, password).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XtreamLogin {
    pub host: String,
    pub user: String,
    pub pass: String,
}

/// What can be copied or exported from a playlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Links {
    pub m3u: Option<String>,
    pub epg: Option<String>,
    pub xtream: Option<XtreamLogin>,
}

/// Where an M3U list comes from.
pub enum M3uSource {
    Url(String),
    /// The text of the list (pasted, or read from a file the user picked); kept in the app folder.
    Text(String),
}

pub struct Library {
    dir: PathBuf,
    secrets: Box<dyn Secrets>,
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn meta_to_json(m: &PlaylistMeta) -> Value {
    json!({
        "id": m.id, "name": m.name, "host": m.host, "user": m.user, "status": m.status,
        "expires_at": m.expires_at, "trial": m.trial, "max_connections": m.max_connections,
        "active_connections": m.active_connections, "channels": m.channels, "updated_at": m.updated_at, "kind": m.kind,
    })
}

fn meta_from_json(v: &Value) -> Option<PlaylistMeta> {
    let s = |k: &str| v[k].as_str().map(str::to_string);
    Some(PlaylistMeta {
        id: s("id")?,
        name: s("name").unwrap_or_default(),
        host: s("host")?,
        user: s("user").unwrap_or_default(),
        status: s("status").unwrap_or_default(),
        expires_at: v["expires_at"].as_i64(),
        trial: v["trial"].as_bool().unwrap_or(false),
        max_connections: v["max_connections"].as_u64().map(|x| x as u32),
        active_connections: v["active_connections"].as_u64().map(|x| x as u32),
        channels: v["channels"].as_i64().unwrap_or(0),
        updated_at: v["updated_at"].as_i64().unwrap_or(0),
        kind: s("kind").unwrap_or_else(|| "xtream".into()),
    })
}

impl Library {
    pub fn new(dir: impl Into<PathBuf>, secrets: Box<dyn Secrets>) -> Self {
        Self { dir: dir.into(), secrets }
    }

    fn index_path(&self) -> PathBuf {
        self.dir.join("playlists.json")
    }

    fn db_path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("playlist-{id}.db"))
    }

    fn read(&self) -> Result<(Option<String>, Vec<PlaylistMeta>)> {
        let text = match std::fs::read_to_string(self.index_path()) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((None, Vec::new())),
            Err(e) => return Err(e.into()),
        };
        let v: Value = serde_json::from_str(&text).map_err(|_| Error::Account("playlists.json is damaged".into()))?;
        let items = v["items"].as_array().map(|a| a.iter().filter_map(meta_from_json).collect()).unwrap_or_default();
        Ok((v["active"].as_str().map(str::to_string), items))
    }

    fn write(&self, active: &Option<String>, items: &[PlaylistMeta]) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let v = json!({ "active": active, "items": items.iter().map(meta_to_json).collect::<Vec<_>>() });
        let tmp = self.dir.join("playlists.json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&v).unwrap_or_default())?;
        std::fs::rename(&tmp, self.index_path())?;
        Ok(())
    }

    /// The active playlist id and every saved playlist, in the order they were added.
    pub fn list(&self) -> Result<(Option<String>, Vec<PlaylistMeta>)> {
        let (mut active, items) = self.read()?;
        if active.as_ref().is_none_or(|a| !items.iter().any(|m| &m.id == a)) {
            active = items.first().map(|m| m.id.clone());
        }
        Ok((active, items))
    }

    /// Add a playlist (`id` = `None`) or change one. The server is contacted first, and nothing is
    /// saved if the login or the download fails. An empty password keeps the stored one.
    pub fn save(&self, id: Option<&str>, name: &str, host: &str, user: &str, pass: Option<&str>) -> Result<PlaylistMeta> {
        let (host, user) = (host.trim(), user.trim());
        if host.is_empty() || user.is_empty() {
            return Err(Error::Account("the server address and the username are required".into()));
        }
        let (active, mut items) = self.read()?;
        let existing = id.and_then(|i| items.iter().find(|m| m.id == i)).cloned();
        if id.is_some() && existing.is_none() {
            return Err(Error::Account("that playlist no longer exists".into()));
        }
        let id = existing.as_ref().map(|m| m.id.clone()).unwrap_or_else(|| format!("{:x}", now() * 1000 + (items.len() as i64)));
        let pass = match pass.filter(|p| !p.is_empty()) {
            Some(p) => p.to_string(),
            None => self.secrets.get(&id).ok_or_else(|| Error::Account("enter the password".into()))?,
        };

        let client = XtreamClient::new(host, user, &pass);
        let acct = client.account()?;
        let mut list = Vec::new();
        client.playlist(|c| list.push(c))?;

        std::fs::create_dir_all(&self.dir)?;
        // A different account means a different catalogue: start clean.
        if existing.as_ref().is_some_and(|m| m.host != host || m.user != user) {
            self.remove_db(&id);
        }
        let mut store = Store::open(&self.db_path(&id))?;
        let n = store.import_channels(list)?;
        // Movies and series are fetched afterwards (see `sync_titles`): they are large and must not
        // keep the add-playlist screen waiting.
        self.secrets.set(&id, &pass)?;

        let meta = PlaylistMeta {
            id: id.clone(),
            name: if name.trim().is_empty() { host.to_string() } else { name.trim().to_string() },
            host: host.to_string(),
            user: user.to_string(),
            status: acct.status,
            expires_at: acct.expires_at,
            trial: acct.is_trial,
            max_connections: acct.max_connections,
            active_connections: acct.active_connections,
            channels: n as i64,
            updated_at: now(),
            kind: "xtream".into(),
        };
        match items.iter_mut().find(|m| m.id == id) {
            Some(slot) => *slot = meta.clone(),
            None => items.push(meta.clone()),
        }
        let active = active.or_else(|| Some(id));
        self.write(&active, &items)?;
        Ok(meta)
    }

    /// Download the channels again, keeping the saved name, server and password.
    pub fn refresh(&self, id: &str) -> Result<PlaylistMeta> {
        let (_, items) = self.read()?;
        let m = items.iter().find(|m| m.id == id).ok_or_else(|| Error::Account("that playlist no longer exists".into()))?;
        if m.kind == "m3u" {
            let meta = self.reload_m3u(m.clone())?;
            self.reapply_extra_guides(id);
            return Ok(meta);
        }
        let meta = self.save(Some(id), &m.name.clone(), &m.host.clone(), &m.user.clone(), None)?;
        // Keep movies and series current too; a provider without them must not fail the refresh.
        if self.read()?.0.as_deref() == Some(id) {
          if let (Some(client), Some(mut store)) = (self.client()?, self.active_store()?) {
            let _ = sync_titles_into(&client, &mut store);
          }
        }
        self.reapply_extra_guides(id);
        Ok(meta)
    }

    /// A refresh resets the guide ids that were matched by name; put them back (only when the user added extra guides).
    fn reapply_extra_guides(&self, id: &str) {
        if self.read().map(|r| r.0.as_deref() == Some(id)).unwrap_or(false) && !self.guide_sources().is_empty() {
            let _ = self.sync_extra_guides();
        }
    }

    /// Refresh the active playlist when its last download is older than `max_age_secs`.
    /// Returns (channels before, channels after) when a refresh happened. User ordering, favourites,
    /// hidden channels and own categories survive because the import merges by channel id.
    pub fn auto_refresh(&self, max_age_secs: i64) -> Result<Option<(i64, i64)>> {
        let (active, items) = self.read()?;
        let Some(m) = active.and_then(|a| items.into_iter().find(|m| m.id == a)) else { return Ok(None) };
        if now() - m.updated_at < max_age_secs {
            return Ok(None);
        }
        let after = self.refresh(&m.id)?;
        Ok(Some((m.channels, after.channels)))
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        let (active, mut items) = self.read()?;
        items.retain(|m| m.id != id);
        self.remove_db(id);
        self.secrets.delete(id);
        self.secrets.delete(&format!("{id}:epg"));
        let _ = std::fs::remove_file(self.list_path(id));
        let active = if active.as_deref() == Some(id) { items.first().map(|m| m.id.clone()) } else { active };
        self.write(&active, &items)
    }

    pub fn activate(&self, id: &str) -> Result<()> {
        let (_, items) = self.read()?;
        if !items.iter().any(|m| m.id == id) {
            return Err(Error::Account("that playlist no longer exists".into()));
        }
        self.write(&Some(id.to_string()), &items)
    }

    fn list_path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("playlist-{id}.m3u"))
    }

    fn active_meta(&self) -> Result<Option<PlaylistMeta>> {
        let (active, items) = self.list()?;
        Ok(active.and_then(|a| items.into_iter().find(|m| m.id == a)))
    }

    /// Add or change a playlist given as one pasted address. The long `get.php?username=…` links that
    /// providers hand out become a normal Xtream account; anything else is read as an M3U list.
    pub fn save_link(&self, id: Option<&str>, name: &str, link: &str, epg: Option<&str>) -> Result<PlaylistMeta> {
        match crate::source::classify(link)? {
            crate::source::Link::Xtream { host, user, pass } => self.save(id, name, &host, &user, Some(&pass)),
            crate::source::Link::M3u(url) => self.save_m3u(id, name, Some(M3uSource::Url(url)), epg),
        }
    }

    /// Add or change an M3U list. `src` = `None` keeps the saved source (editing the name or the guide);
    /// `epg` = `None` keeps the saved guide link, `Some("")` removes it.
    pub fn save_m3u(&self, id: Option<&str>, name: &str, src: Option<M3uSource>, epg: Option<&str>) -> Result<PlaylistMeta> {
        let (active, mut items) = self.read()?;
        let existing = id.and_then(|i| items.iter().find(|m| m.id == i)).cloned();
        if id.is_some() && existing.is_none() {
            return Err(Error::Account("that playlist no longer exists".into()));
        }
        if existing.is_none() && src.is_none() {
            return Err(Error::Account("give a link, a file or the list text".into()));
        }
        let id = existing.as_ref().map(|m| m.id.clone()).unwrap_or_else(|| format!("{:x}", now() * 1000 + (items.len() as i64)));
        std::fs::create_dir_all(&self.dir)?;
        let (list, host) = match &src {
            Some(M3uSource::Url(u)) => {
                let u = u.trim().to_string();
                (crate::source::read_m3u(crate::source::open(&u)?)?, crate::source::display(&u))
            }
            Some(M3uSource::Text(t)) => (crate::source::read_m3u(std::io::Cursor::new(t.as_bytes()))?, "local list".to_string()),
            None => {
                let m = existing.as_ref().unwrap();
                (self.read_saved_m3u(&id)?, m.host.clone())
            }
        };
        let mut store = Store::open(&self.db_path(&id))?;
        let n = store.import_channels(list)?;
        match &src {
            Some(M3uSource::Url(u)) => {
                self.secrets.set(&id, u.trim())?;
                let _ = std::fs::remove_file(self.list_path(&id));
            }
            Some(M3uSource::Text(t)) => {
                std::fs::write(self.list_path(&id), t)?;
                self.secrets.set(&id, "file")?;
            }
            None => {}
        }
        match epg {
            Some(e) if !e.trim().is_empty() => self.secrets.set(&format!("{id}:epg"), e.trim())?,
            Some(_) => self.secrets.delete(&format!("{id}:epg")),
            None => {}
        }
        let meta = PlaylistMeta {
            id: id.clone(),
            name: if name.trim().is_empty() { host.clone() } else { name.trim().to_string() },
            host,
            user: String::new(),
            status: "M3U".into(),
            expires_at: None,
            trial: false,
            max_connections: None,
            active_connections: None,
            channels: n as i64,
            updated_at: now(),
            kind: "m3u".into(),
        };
        match items.iter_mut().find(|m| m.id == id) {
            Some(slot) => *slot = meta.clone(),
            None => items.push(meta.clone()),
        }
        let active = active.or_else(|| Some(id));
        self.write(&active, &items)?;
        Ok(meta)
    }

    /// The addresses and login behind a playlist, so the user can copy them or move to another app.
    /// `output` is `ts`, `m3u8` or empty (provider default); `plus` asks for the full list with logos and groups.
    pub fn links(&self, id: &str, output: &str, plus: bool) -> Result<Links> {
        let (_, items) = self.read()?;
        let m = items.into_iter().find(|m| m.id == id).ok_or_else(|| Error::Account("that playlist no longer exists".into()))?;
        let secret = self.secrets.get(id);
        if m.kind == "m3u" {
            let epg = self.secrets.get(&format!("{id}:epg"));
            let url = secret.filter(|s| s != "file");
            let xtream = url.as_deref().and_then(|u| match crate::source::classify(u) {
                Ok(crate::source::Link::Xtream { host, user, pass }) => Some(XtreamLogin { host, user, pass }),
                _ => None,
            });
            return Ok(Links { m3u: url, epg, xtream });
        }
        let pass = secret.ok_or_else(|| Error::Account("the saved password is missing; edit the playlist and enter it again".into()))?;
        let base = m.host.trim_end_matches('/');
        let base = if base.contains("://") { base.to_string() } else { format!("http://{base}") };
        let mut get = url::Url::parse(&format!("{base}/get.php")).map_err(|_| Error::Account("the saved server address is not valid".into()))?;
        {
            let mut q = get.query_pairs_mut();
            q.append_pair("username", &m.user).append_pair("password", &pass).append_pair("type", if plus { "m3u_plus" } else { "m3u" });
            if !output.is_empty() {
                q.append_pair("output", output);
            }
        }
        let mut epg = url::Url::parse(&format!("{base}/xmltv.php")).map_err(|_| Error::Account("the saved server address is not valid".into()))?;
        epg.query_pairs_mut().append_pair("username", &m.user).append_pair("password", &pass);
        Ok(Links { m3u: Some(get.to_string()), epg: Some(epg.to_string()), xtream: Some(XtreamLogin { host: m.host.clone(), user: m.user.clone(), pass }) })
    }

    fn client_for(&self, m: &PlaylistMeta) -> Result<Option<XtreamClient>> {
        if m.kind == "m3u" {
            return Ok(None);
        }
        let pass = self.secrets.get(&m.id).ok_or_else(|| Error::Account("the saved password is missing; edit the playlist and enter it again".into()))?;
        Ok(Some(XtreamClient::new(&m.host, &m.user, &pass)))
    }

    /// Write the playlist as an `.m3u` file into `dir` and return its path.
    pub fn export_file(&self, id: &str, dir: &Path, output: &str, plus: bool) -> Result<PathBuf> {
        let (_, items) = self.read()?;
        let m = items.into_iter().find(|m| m.id == id).ok_or_else(|| Error::Account("that playlist no longer exists".into()))?;
        let safe: String = m.name.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' }).collect();
        let safe = safe.trim();
        let name = if safe.is_empty() { "playlist" } else { safe };
        std::fs::create_dir_all(dir)?;
        let mut path = dir.join(format!("{name}.m3u"));
        let mut n = 1;
        while path.exists() {
            n += 1;
            path = dir.join(format!("{name} ({n}).m3u"));
        }
        let tmp = path.with_extension("part");
        if m.kind == "m3u" {
            match self.links(id, output, plus)?.m3u {
                Some(url) => {
                    let mut rd = crate::source::open(&url)?;
                    let mut out = std::fs::File::create(&tmp)?;
                    std::io::copy(&mut rd, &mut out)?;
                }
                None => {
                    std::fs::copy(self.list_path(id), &tmp)?;
                }
            }
        } else {
            // Built from the list already on this computer, so it works even when the provider
            // does not serve `get.php`, and the result matches exactly what the app shows.
            let store = Store::open(&self.db_path(id))?;
            let mut out = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
            write_m3u_header(&mut out)?;
            let mut cursor = None;
            loop {
                let rows = store.channels_after(cursor, 2000)?;
                let Some(last) = rows.last() else { break };
                cursor = Some((last.number.unwrap_or(0), last.id));
                for r in &rows {
                    write_m3u_entry(&mut out, &r.name, &r.group, &r.logo, &r.tvg_id, r.number, &with_ext(&r.url, output), plus)?;
                }
            }
            if let Some(client) = self.client_for(&m)? {
                let mut offset = 0;
                loop {
                    let page = store.titles_in("movie", None, offset, 2000)?;
                    if page.is_empty() {
                        break;
                    }
                    offset += page.len();
                    for t in &page {
                        write_m3u_entry(&mut out, &t.name, &format!("Movies | {}", t.group), &t.poster, "", None, &client.movie_url(&t.ext_id, &t.ext), plus)?;
                    }
                }
            }
            std::io::Write::flush(&mut out)?;
        }
        std::fs::rename(&tmp, &path)?;
        Ok(path)
    }

    /// Make an Xtream account out of an M3U list whose link carries the login (a `get.php?username=…` address).
    pub fn to_xtream(&self, id: &str) -> Result<PlaylistMeta> {
        let (_, items) = self.read()?;
        let m = items.iter().find(|m| m.id == id).ok_or_else(|| Error::Account("that playlist no longer exists".into()))?;
        let name = m.name.clone();
        let Some(x) = self.links(id, "", true)?.xtream.filter(|_| m.kind == "m3u") else {
            return Err(Error::Account("this list's address does not contain an Xtream login, so it cannot be turned into an Xtream account".into()));
        };
        self.save(None, &name, &x.host, &x.user, Some(&x.pass))
    }

    /// Add a plain M3U list that points at an Xtream account's `get.php` address (a lighter list without movies and series).
    pub fn to_m3u(&self, id: &str, output: &str, plus: bool) -> Result<PlaylistMeta> {
        let (_, items) = self.read()?;
        let m = items.iter().find(|m| m.id == id).ok_or_else(|| Error::Account("that playlist no longer exists".into()))?;
        if m.kind == "m3u" {
            return Err(Error::Account("this is already an M3U list".into()));
        }
        let name = format!("{} (M3U)", m.name);
        let url = self.links(id, output, plus)?.m3u.ok_or_else(|| Error::Account("no address to use".into()))?;
        self.save_m3u(None, &name, Some(M3uSource::Url(url)), None)
    }

    fn read_saved_m3u(&self, id: &str) -> Result<Vec<crate::Channel>> {
        match self.secrets.get(id) {
            Some(s) if s == "file" => crate::source::read_m3u(std::io::BufReader::new(std::fs::File::open(self.list_path(id))?)),
            Some(u) => crate::source::read_m3u(crate::source::open(&u)?),
            None => Err(Error::Account("the saved link is missing; edit the playlist and enter it again".into())),
        }
    }

    fn reload_m3u(&self, m: PlaylistMeta) -> Result<PlaylistMeta> {
        let list = self.read_saved_m3u(&m.id)?;
        let mut store = Store::open(&self.db_path(&m.id))?;
        let n = store.import_channels(list)?;
        let (active, mut items) = self.read()?;
        let mut meta = m;
        meta.channels = n as i64;
        meta.updated_at = now();
        if let Some(slot) = items.iter_mut().find(|x| x.id == meta.id) {
            *slot = meta.clone();
        }
        self.write(&active, &items)?;
        Ok(meta)
    }

    /// A client for the active playlist's server, built from the saved login.
    pub fn client(&self) -> Result<Option<XtreamClient>> {
        let (active, items) = self.read()?;
        let Some(m) = active.and_then(|a| items.into_iter().find(|m| m.id == a)).or_else(|| self.read().ok().and_then(|(_, i)| i.into_iter().next())) else {
            return Ok(None);
        };
        if m.kind == "m3u" {
            return Ok(None);
        }
        let pass = self.secrets.get(&m.id).ok_or_else(|| Error::Account("the saved password is missing; edit the playlist and enter it again".into()))?;
        Ok(Some(XtreamClient::new(&m.host, &m.user, &pass)))
    }

    /// Download movies and series for the active playlist (used when they were never fetched).
    pub fn sync_titles(&self) -> Result<usize> {
        let (Some(client), Some(mut store)) = (self.client()?, self.active_store()?) else { return Ok(0) };
        sync_titles_into(&client, &mut store)
    }

    /// Download the programme guide and keep the part people look at: from 6 hours ago to 2 days ahead.
    pub fn sync_guide(&self) -> Result<usize> {
        if let Some(m) = self.active_meta()?.filter(|m| m.kind == "m3u") {
            // an M3U list has a guide only when the user gave an XMLTV link
            let Some(link) = self.secrets.get(&format!("{}:epg", m.id)).filter(|l| !l.is_empty()) else { return Ok(0) };
            let t = now();
            let keep = crate::source::read_guide(crate::source::open(&link)?, t - 6 * 3600, t + 48 * 3600)?;
            let n = match self.active_store()? {
                Some(mut store) => store.import_programmes(keep)?,
                None => 0,
            };
            return Ok(n + self.sync_extra_guides().map(|r| r.0).unwrap_or(0));
        }
        let (Some(client), Some(mut store)) = (self.client()?, self.active_store()?) else { return Ok(0) };
        let t = now();
        let (from, to) = (t - 6 * 3600, t + 48 * 3600);
        let mut keep = Vec::new();
        client.guide(|p| {
            if p.stop > from && p.start < to {
                keep.push(p);
            }
        })?;
        let n = store.import_programmes(keep)?;
        drop(store);
        Ok(n + self.sync_extra_guides().map(|r| r.0).unwrap_or(0))
    }

    // ---- extra guide sources (optional): any XMLTV link the user adds ------------------------

    const GUIDE_SOURCES: &'static str = "guide-sources";

    /// The extra guide links, newest last. They sit in the credential store because a link can carry a token.
    pub fn guide_sources(&self) -> Vec<String> {
        self.secrets.get(Self::GUIDE_SOURCES).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
    }

    pub fn add_guide_source(&self, link: &str) -> Result<()> {
        let link = link.trim();
        if !(link.starts_with("http://") || link.starts_with("https://")) || link.contains('\n') || link.contains(' ') {
            return Err(Error::Account("a guide link must start with http:// or https://".into()));
        }
        let mut all = self.guide_sources();
        if !all.iter().any(|l| l == link) {
            all.push(link.to_string());
        }
        self.secrets.set(Self::GUIDE_SOURCES, &all.join("\n"))
    }

    pub fn remove_guide_source(&self, index: usize) -> Result<()> {
        let mut all = self.guide_sources();
        if index < all.len() {
            all.remove(index);
        }
        if all.is_empty() {
            self.secrets.delete(Self::GUIDE_SOURCES);
            Ok(())
        } else {
            self.secrets.set(Self::GUIDE_SOURCES, &all.join("\n"))
        }
    }

    /// Read the extra guides and attach them to the active list. A channel keeps its own guide when it
    /// has one; channels without are matched to the guide's channels by name. One failing source does not
    /// stop the others. Returns (programmes added, channels newly matched).
    pub fn sync_extra_guides(&self) -> Result<(usize, usize)> {
        let links = self.guide_sources();
        let Some(mut store) = self.active_store()? else { return Ok((0, 0)) };
        let t = now();
        let (from, to) = (t - 6 * 3600, t + 48 * 3600);
        let (mut added, mut matched) = (0, 0);
        for link in links {
            let Ok(rd) = crate::source::open(&link) else { continue };
            let mut progs: Vec<crate::model::Programme> = Vec::new();
            let mut names: std::collections::HashMap<String, Vec<String>> = Default::default();
            let ok = crate::xmltv::parse_xmltv_ex(rd, |p| if p.stop > from && p.start < to { progs.push(p) }, |id, n| { names.insert(id, n); });
            if ok.is_err() || progs.is_empty() {
                continue;
            }
            let chans = store.channel_keys()?;
            // channels whose own guide id has nothing behind it are the ones a name match may fill
            let mut open_rows: Vec<(i64, String)> = Vec::new();
            for (id, tvg, name) in &chans {
                if tvg.is_empty() || !store.has_programmes(tvg)? {
                    open_rows.push((*id, name.clone()));
                }
            }
            let found = crate::guide::match_by_name(&names, &open_rows);
            let pairs: Vec<(i64, String)> = found.into_iter().collect();
            store.set_tvg_ids(&pairs)?;
            matched += pairs.len();
            // keep programmes only for guide ids that some channel now uses
            let used: std::collections::HashSet<String> = store.channel_keys()?.into_iter().map(|c| c.1).filter(|t| !t.is_empty()).collect();
            let mut wanted: std::collections::HashSet<String> = pairs.iter().map(|p| p.1.clone()).collect();
            for (_, tvg, _) in &chans {
                if !tvg.is_empty() && open_rows.iter().any(|r| r.0 == chans.iter().find(|c| &c.1 == tvg).map(|c| c.0).unwrap_or(-1)) {
                    wanted.insert(tvg.clone());
                }
            }
            let keep: Vec<_> = progs.into_iter().filter(|p| used.contains(&p.channel)).collect();
            added += store.add_programmes(keep, &wanted)?;
        }
        Ok((added, matched))
    }

    /// The channel database of the active playlist, if there is one.
    pub fn active_store(&self) -> Result<Option<Store>> {
        match self.list()?.0 {
            Some(id) => Ok(Some(Store::open(&self.db_path(&id))?)),
            None => Ok(None),
        }
    }

    fn remove_db(&self, id: &str) {
        let base = self.db_path(id);
        for suffix in ["", "-wal", "-shm"] {
            let mut p = base.clone().into_os_string();
            p.push(suffix);
            let _ = std::fs::remove_file(Path::new(&p));
        }
    }
}

fn sync_titles_into(client: &XtreamClient, store: &mut Store) -> Result<usize> {
    let mut total = 0;
    let mut last_err = None;
    for kind in ["movie", "series"] {
        let mut list = Vec::new();
        match client.titles(kind, |t| list.push(t)) {
            Ok(_) => total += store.import_titles(kind, list)?,
            Err(e) => last_err = Some(e),
        }
    }
    match (total, last_err) {
        (0, Some(e)) => Err(e),
        _ => Ok(total),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    #[derive(Default, Clone)]
    struct Mem(Arc<Mutex<HashMap<String, String>>>);
    impl Secrets for Mem {
        fn get(&self, id: &str) -> Option<String> {
            self.0.lock().unwrap().get(id).cloned()
        }
        fn set(&self, id: &str, s: &str) -> Result<()> {
            self.0.lock().unwrap().insert(id.into(), s.into());
            Ok(())
        }
        fn delete(&self, id: &str) {
            self.0.lock().unwrap().remove(id);
        }
    }

    /// Answers any number of requests like a small Xtream panel.
    fn panel() -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for conn in l.incoming() {
                let Ok(mut s) = conn else { break };
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let line = req.lines().next().unwrap_or("").to_string();
                let body = if !line.contains("password=secret") {
                    r#"{"user_info":{"auth":0}}"#
                } else if line.contains("action=get_live_categories") {
                    r#"[{"category_id":"1","category_name":"News"}]"#
                } else if line.contains("action=get_live_streams") {
                    r#"[{"num":1,"name":"Harbor News","stream_id":11,"category_id":"1"},{"num":2,"name":"Delta","stream_id":12,"category_id":"1"}]"#
                } else {
                    r#"{"user_info":{"auth":1,"status":"Active","exp_date":"1807812511","is_trial":"0","max_connections":"1","allowed_output_formats":["m3u8"]}}"#
                };
                let r = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
                let _ = s.write_all(r.as_bytes());
            }
        });
        format!("127.0.0.1:{port}")
    }

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tally-lib-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn add_list_edit_refresh_remove() {
        let host = panel();
        let dir = tmp("flow");
        let secrets = Mem::default();
        let lib = Library::new(&dir, Box::new(secrets.clone()));
        assert_eq!(lib.list().unwrap().1.len(), 0);

        let a = lib.save(None, "Home", &host, "u", Some("secret")).unwrap();
        assert_eq!((a.name.as_str(), a.channels, a.status.as_str()), ("Home", 2, "Active"));
        let (active, items) = lib.list().unwrap();
        assert_eq!(active.as_deref(), Some(a.id.as_str()));
        assert_eq!(items.len(), 1);

        // the password lives in the secret store, never in the folder
        assert_eq!(secrets.get(&a.id).as_deref(), Some("secret"));
        let index = std::fs::read_to_string(dir.join("playlists.json")).unwrap();
        assert!(!index.contains("secret"));

        // rename without retyping the password
        let b = lib.save(Some(&a.id), "Living room", &host, "u", None).unwrap();
        assert_eq!(b.id, a.id);
        assert_eq!(b.name, "Living room");
        assert_eq!(lib.list().unwrap().1.len(), 1);

        assert_eq!(lib.refresh(&a.id).unwrap().channels, 2);
        let store = lib.active_store().unwrap().unwrap();
        assert_eq!(store.groups().unwrap(), vec![("News".to_string(), 2)]);

        // a second playlist, then switch and remove
        let c = lib.save(None, "Second", &host, "u2", Some("secret")).unwrap();
        lib.activate(&c.id).unwrap();
        assert_eq!(lib.list().unwrap().0.as_deref(), Some(c.id.as_str()));
        lib.remove(&c.id).unwrap();
        assert_eq!(lib.list().unwrap().0.as_deref(), Some(a.id.as_str()));
        assert!(secrets.get(&c.id).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn links_and_conversions() {
        let host = panel();
        let dir = tmp("conv");
        let lib = Library::new(&dir, Box::new(Mem::default()));
        let a = lib.save(None, "Home", &host, "u", Some("secret")).unwrap();
        let l = lib.links(&a.id, "ts", true).unwrap();
        let m3u = l.m3u.unwrap();
        assert!(m3u.contains("/get.php?") && m3u.contains("username=u") && m3u.contains("password=secret") && m3u.contains("type=m3u_plus") && m3u.contains("output=ts"));
        assert!(l.epg.unwrap().contains("/xmltv.php?username=u&password=secret"));
        assert_eq!(l.xtream.unwrap().pass, "secret");
        assert!(!lib.links(&a.id, "", false).unwrap().m3u.unwrap().contains("output="));
        // an Xtream account cannot be "converted" to Xtream, an M3U text list has no login to convert
        assert!(lib.to_xtream(&a.id).is_err());
        let text = "#EXTM3U\n#EXTINF:-1,One\nhttp://s/1.m3u8\n";
        let t = lib.save_m3u(None, "Pasted", Some(M3uSource::Text(text.into())), None).unwrap();
        assert!(lib.to_xtream(&t.id).is_err());
        assert!(lib.links(&t.id, "", true).unwrap().m3u.is_none());
        assert!(lib.to_m3u(&t.id, "", true).is_err());
        // an Xtream account exports from the local list, with the requested stream format, no get.php needed
        let xo = tmp("conv-x");
        let xf = lib.export_file(&a.id, &xo, "m3u8", true).unwrap();
        let body = std::fs::read_to_string(&xf).unwrap();
        assert!(body.starts_with("#EXTM3U"));
        assert!(body.contains("group-title=\"News\"") && body.contains(",Harbor News"));
        assert!(body.lines().any(|l| l.ends_with(".m3u8")), "{body}");
        let basic = std::fs::read_to_string(lib.export_file(&a.id, &xo, "", false).unwrap()).unwrap();
        assert!(!basic.contains("group-title"));
        let _ = std::fs::remove_dir_all(&xo);
        // a list saved from a text file exports as a file
        let out = tmp("conv-out");
        let f = lib.export_file(&t.id, &out, "", true).unwrap();
        assert!(std::fs::read_to_string(&f).unwrap().contains("One"));
        let f2 = lib.export_file(&t.id, &out, "", true).unwrap();
        assert_ne!(f, f2);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&out);
    }

    fn fmt_time(t: i64) -> String {
        // UTC, XMLTV style
        let days = t.div_euclid(86400);
        let rem = t.rem_euclid(86400);
        let z = days + 719468;
        let era = z.div_euclid(146097);
        let doe = z.rem_euclid(146097);
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = if m <= 2 { y + 1 } else { y };
        format!("{y:04}{m:02}{d:02}{:02}{:02}{:02} +0000", rem / 3600, rem % 3600 / 60, rem % 60)
    }

    #[test]
    fn an_extra_guide_fills_channels_that_have_none() {
        use std::io::{Read, Write};
        let xml = format!(
            "<tv><channel id=\"bein2.qa\"><display-name>beIN SPORTS 2</display-name></channel>\
             <programme start=\"{a}\" stop=\"{b}\" channel=\"bein2.qa\"><title>Al Ahly vs Zamalek</title></programme></tv>",
            a = fmt_time(now() - 600),
            b = fmt_time(now() + 3600)
        );
        let srv = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = srv.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for _ in 0..4 {
                if let Ok((mut s, _)) = srv.accept() {
                    let mut b = [0u8; 2048];
                    let _ = s.read(&mut b);
                    let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", xml.len(), xml);
                }
            }
        });
        let dir = tmp("extra-guide");
        let lib = Library::new(&dir, Box::new(Mem::default()));
        let text = "#EXTM3U\n#EXTINF:-1,AR| beIN Sports 2 HD\nhttp://s/1.ts\n#EXTINF:-1,Quiet\nhttp://s/2.ts\n";
        lib.save_m3u(None, "L", Some(M3uSource::Text(text.into())), None).unwrap();
        assert!(lib.add_guide_source("not a link").is_err());
        lib.add_guide_source(&format!("http://127.0.0.1:{port}/g.xml")).unwrap();
        assert_eq!(lib.guide_sources().len(), 1);
        let (added, matched) = lib.sync_extra_guides().unwrap();
        assert_eq!((added, matched), (1, 1));
        let st = lib.active_store().unwrap().unwrap();
        let ch = st.channel_keys().unwrap().into_iter().find(|c| c.2.contains("beIN")).unwrap();
        assert_eq!(ch.1, "bein2.qa");
        assert_eq!(st.now_next("bein2.qa", now()).unwrap().0.unwrap().title, "Al Ahly vs Zamalek");
        assert_eq!(crate::smart::coverage(&st, now()).unwrap(), (1, 2));
        lib.remove_guide_source(0).unwrap();
        assert!(lib.guide_sources().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn m3u_from_text_and_from_a_link() {
        let dir = tmp("m3u");
        let secrets = Mem::default();
        let lib = Library::new(&dir, Box::new(secrets.clone()));
        let text = "#EXTM3U\n#EXTINF:-1 group-title=\"News\",Harbor News\nhttp://s/1.m3u8\n#EXTINF:-1 group-title=\"News\",Delta\nhttp://s/2.m3u8\n";
        let a = lib.save_m3u(None, "Pasted", Some(M3uSource::Text(text.into())), None).unwrap();
        assert_eq!((a.kind.as_str(), a.channels), ("m3u", 2));
        assert!(lib.client().unwrap().is_none());
        assert_eq!(lib.refresh(&a.id).unwrap().channels, 2);
        // rename without touching the list
        let b = lib.save_m3u(Some(&a.id), "Renamed", None, Some("")).unwrap();
        assert_eq!((b.name.as_str(), b.channels), ("Renamed", 2));

        // a link that serves a list
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for conn in l.incoming() {
                let Ok(mut s) = conn else { break };
                let mut buf = [0u8; 2048];
                let _ = s.read(&mut buf);
                let body = "#EXTM3U\n#EXTINF:-1,One\nhttp://s/1\n";
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).as_bytes());
            }
        });
        let c = lib.save_link(None, "Linked", &format!("http://127.0.0.1:{port}/list.m3u?token=SECRET"), None).unwrap();
        assert_eq!((c.kind.as_str(), c.channels, c.host.as_str()), ("m3u", 1, "127.0.0.1/list.m3u"));
        let index = std::fs::read_to_string(dir.join("playlists.json")).unwrap();
        assert!(!index.contains("SECRET"));
        assert!(secrets.get(&c.id).unwrap().contains("SECRET"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wrong_password_saves_nothing() {
        let host = panel();
        let dir = tmp("bad");
        let lib = Library::new(&dir, Box::new(Mem::default()));
        assert!(lib.save(None, "x", &host, "u", Some("nope")).is_err());
        assert_eq!(lib.list().unwrap().1.len(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

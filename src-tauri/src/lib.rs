mod hq;

use serde::Serialize;
use std::sync::Arc;
use tally_core::library::{Library, PlaylistMeta, Secrets};
use tally_core::proxy::Proxy;
use tally_core::store::ChannelRow;
use tally_core::{Error, Result};
use tauri::{Manager, State};

type Lib<'a> = State<'a, Arc<Library>>;

/// Passwords live in the Windows Credential Manager, one entry per playlist.
struct Keychain;

impl Keychain {
    fn entry(id: &str) -> std::result::Result<keyring::Entry, keyring::Error> {
        keyring::Entry::new("app.tally.player", id)
    }
}

impl Secrets for Keychain {
    fn get(&self, id: &str) -> Option<String> {
        Self::entry(id).ok()?.get_password().ok()
    }
    fn set(&self, id: &str, secret: &str) -> Result<()> {
        Self::entry(id)
            .and_then(|e| e.set_password(secret))
            .map_err(|e| Error::Account(format!("could not store the password in the system credential store: {e}")))
    }
    fn delete(&self, id: &str) {
        if let Ok(e) = Self::entry(id) {
            let _ = e.delete_credential();
        }
    }
}

// What the UI receives. Never contains passwords or stream addresses.

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlaylistDto {
    id: String,
    name: String,
    host: String,
    user: String,
    status: String,
    expires_at: Option<i64>,
    trial: bool,
    max_connections: Option<u32>,
    active_connections: Option<u32>,
    channels: i64,
    updated_at: i64,
    kind: String,
}

impl From<PlaylistMeta> for PlaylistDto {
    fn from(m: PlaylistMeta) -> Self {
        Self {
            id: m.id,
            name: m.name,
            host: m.host,
            user: m.user,
            status: m.status,
            expires_at: m.expires_at,
            trial: m.trial,
            max_connections: m.max_connections,
            active_connections: m.active_connections,
            channels: m.channels,
            updated_at: m.updated_at,
            kind: m.kind,
        }
    }
}

#[derive(Serialize)]
struct RegistryDto {
    active: Option<String>,
    items: Vec<PlaylistDto>,
}

#[derive(Serialize)]
struct GroupDto {
    name: String,
    count: i64,
    hidden: bool,
    /// Set when this category is one quality of a family ("BEIN SPORT HQ 4M" → "BEIN SPORT").
    family: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChannelDto {
    id: i64,
    tvg_id: String,
    name: String,
    group: String,
    logo: String,
    number: Option<i64>,
    fav: bool,
    hidden: bool,
}

impl From<ChannelRow> for ChannelDto {
    fn from(c: ChannelRow) -> Self {
        Self { id: c.id, tvg_id: c.tvg_id, name: c.name, group: c.group, logo: c.logo, number: c.number, fav: c.fav, hidden: c.hidden }
    }
}

#[derive(Serialize)]
struct ChannelPage {
    rows: Vec<ChannelDto>,
    /// Pass back as `after` to get the next page; `None` when there is no more.
    next: Option<(i64, i64)>,
}

/// Run blocking work (network, SQLite) off the UI thread and turn errors into text.
async fn blocking<T, F>(f: F) -> std::result::Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || f().map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn playlists_list(lib: Lib<'_>) -> std::result::Result<RegistryDto, String> {
    let lib = lib.inner().clone();
    blocking(move || {
        let (active, items) = lib.list()?;
        Ok(RegistryDto { active, items: items.into_iter().map(Into::into).collect() })
    })
    .await
}

/// Add (`id` empty) or edit a playlist. Contacts the server first; nothing is saved on failure.
#[tauri::command]
async fn playlist_save(
    lib: Lib<'_>,
    id: Option<String>,
    name: String,
    host: String,
    user: String,
    pass: Option<String>,
) -> std::result::Result<PlaylistDto, String> {
    let lib = lib.inner().clone();
    blocking(move || Ok(lib.save(id.as_deref(), &name, &host, &user, pass.as_deref())?.into())).await
}

/// Add (`id` empty) or edit a playlist that is not an Xtream login: a pasted address, a file or pasted text.
/// A long Xtream address (`…get.php?username=…&password=…`) is turned into an Xtream account.
/// Leave `link` and `text` empty when only the name or the guide link changes.
#[tauri::command]
async fn playlist_save_m3u(
    lib: Lib<'_>,
    id: Option<String>,
    name: String,
    link: Option<String>,
    text: Option<String>,
    epg: Option<String>,
) -> std::result::Result<PlaylistDto, String> {
    let lib = lib.inner().clone();
    blocking(move || {
        let link = link.filter(|l| !l.trim().is_empty());
        let text = text.filter(|t| !t.trim().is_empty());
        let m = match (link, text) {
            (Some(l), _) => lib.save_link(id.as_deref(), &name, &l, epg.as_deref())?,
            (None, Some(t)) => {
                // a list exported from an Xtream account carries the login in its addresses:
                // restore the full account (expiry, movies, series) instead of a bare list
                let login = if id.is_none() { tally_core::source::detect_xtream(&t) } else { None };
                match login.and_then(|(h, u, p)| lib.save(None, &name, &h, &u, Some(&p)).ok()) {
                    Some(m) => m,
                    None => lib.save_m3u(id.as_deref(), &name, Some(tally_core::library::M3uSource::Text(t)), epg.as_deref())?,
                }
            }
            (None, None) => lib.save_m3u(id.as_deref(), &name, None, epg.as_deref())?,
        };
        Ok(m.into())
    })
    .await
}

#[derive(Serialize)]
struct XtreamLoginDto {
    host: String,
    user: String,
    pass: String,
}

#[derive(Serialize)]
struct LinksDto {
    m3u: Option<String>,
    epg: Option<String>,
    xtream: Option<XtreamLoginDto>,
}

/// The addresses and login of a playlist, only when the user opens the "move or copy" panel.
#[tauri::command]
async fn playlist_links(lib: Lib<'_>, id: String, output: String, plus: bool) -> std::result::Result<LinksDto, String> {
    let lib = lib.inner().clone();
    blocking(move || {
        let l = lib.links(&id, &output, plus)?;
        Ok(LinksDto { m3u: l.m3u, epg: l.epg, xtream: l.xtream.map(|x| XtreamLoginDto { host: x.host, user: x.user, pass: x.pass }) })
    })
    .await
}

/// Save the playlist as an .m3u file in the Downloads folder; returns where it went.
#[tauri::command]
async fn playlist_export_file(app: tauri::AppHandle, lib: Lib<'_>, id: String, output: String, plus: bool) -> std::result::Result<String, String> {
    let dir = app.path().download_dir().or_else(|_| app.path().app_data_dir()).map_err(|e| e.to_string())?;
    let lib = lib.inner().clone();
    blocking(move || Ok(lib.export_file(&id, &dir, &output, plus)?.to_string_lossy().into_owned())).await
}

#[tauri::command]
async fn playlist_to_xtream(lib: Lib<'_>, id: String) -> std::result::Result<PlaylistDto, String> {
    let lib = lib.inner().clone();
    blocking(move || Ok(lib.to_xtream(&id)?.into())).await
}

#[tauri::command]
async fn playlist_to_m3u(lib: Lib<'_>, id: String, output: String, plus: bool) -> std::result::Result<PlaylistDto, String> {
    let lib = lib.inner().clone();
    blocking(move || Ok(lib.to_m3u(&id, &output, plus)?.into())).await
}

#[tauri::command]
async fn playlist_refresh(lib: Lib<'_>, id: String) -> std::result::Result<PlaylistDto, String> {
    let lib = lib.inner().clone();
    blocking(move || Ok(lib.refresh(&id)?.into())).await
}

#[tauri::command]
async fn playlist_auto_refresh(lib: Lib<'_>, max_age_secs: i64) -> std::result::Result<Option<(i64, i64)>, String> {
    let lib = lib.inner().clone();
    blocking(move || Ok(lib.auto_refresh(max_age_secs)?)).await
}

#[tauri::command]
async fn playlist_remove(lib: Lib<'_>, id: String) -> std::result::Result<(), String> {
    let lib = lib.inner().clone();
    blocking(move || lib.remove(&id)).await
}

#[tauri::command]
async fn playlist_activate(lib: Lib<'_>, id: String) -> std::result::Result<(), String> {
    let lib = lib.inner().clone();
    blocking(move || lib.activate(&id)).await
}

#[tauri::command]
async fn live_groups(lib: Lib<'_>, show_hidden: Option<bool>) -> std::result::Result<Vec<GroupDto>, String> {
    let lib = lib.inner().clone();
    blocking(move || match lib.active_store()? {
        Some(s) => {
            let list = s.groups_ex(show_hidden.unwrap_or(false))?;
            let mut per: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
            for (name, _, _) in &list {
                *per.entry(tally_core::quality::family(name).to_uppercase()).or_default() += 1;
            }
            Ok(list
                .into_iter()
                .map(|(name, count, hidden)| {
                    let f = tally_core::quality::family(&name);
                    let family = (per.get(&f.to_uppercase()).copied().unwrap_or(0) >= 2).then_some(f);
                    GroupDto { name, count, hidden, family }
                })
                .collect())
        }
        None => Ok(Vec::new()),
    })
    .await
}

/// One page of channels: a search when `query` is given, otherwise the list in channel-number order,
/// optionally limited to one group.
#[tauri::command]
async fn live_channels(
    lib: Lib<'_>,
    group: Option<String>,
    query: Option<String>,
    after: Option<(i64, i64)>,
    limit: usize,
) -> std::result::Result<ChannelPage, String> {
    let lib = lib.inner().clone();
    blocking(move || {
        let Some(store) = lib.active_store()? else {
            return Ok(ChannelPage { rows: Vec::new(), next: None });
        };
        let limit = limit.clamp(1, 500);
        let q = query.unwrap_or_default();
        if !q.trim().is_empty() {
            let rows = store.search(&q, limit)?.channels;
            return Ok(ChannelPage { rows: rows.into_iter().map(Into::into).collect(), next: None });
        }
        let rows = match group.as_deref().filter(|g| !g.is_empty()) {
            Some(g) => store.channels_in_group_after(g, after, limit)?,
            None => store.channels_after(after, limit)?,
        };
        let next = if rows.len() == limit { rows.last().and_then(|c| c.number.map(|n| (n, c.id))) } else { None };
        Ok(ChannelPage { rows: rows.into_iter().map(Into::into).collect(), next })
    })
    .await
}

/// Channels in a chosen order (`provider`, `az`, `mine`), paged by offset.
#[tauri::command]
async fn live_channels_sorted(lib: Lib<'_>, group: Option<String>, mode: String, show_hidden: bool, offset: usize, limit: usize) -> std::result::Result<Vec<ChannelDto>, String> {
    let lib = lib.inner().clone();
    blocking(move || {
        let Some(store) = lib.active_store()? else { return Ok(Vec::new()) };
        let rows = store.channels_sorted(group.as_deref().filter(|g| !g.is_empty()), &mode, show_hidden, offset, limit.clamp(1, 6000))?;
        Ok(rows.into_iter().map(Into::into).collect())
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VariantDto {
    channel: ChannelDto,
    label: String,
    score: f64,
    hevc: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MergedDto {
    key: String,
    name: String,
    /// The favourite quality of this channel (0 when not asked for).
    selected: i64,
    variants: Vec<VariantDto>,
}

/// One entry per channel, with its qualities folded in. Nothing is stored: the provider's list is untouched.
#[tauri::command]
async fn live_channels_merged(lib: Lib<'_>, group: Option<String>, groups: Option<Vec<String>>, query: Option<String>, show_hidden: bool, across: Option<bool>, lines: Option<bool>) -> std::result::Result<Vec<MergedDto>, String> {
    let lib = lib.inner().clone();
    blocking(move || {
        let Some(store) = lib.active_store()? else { return Ok(Vec::new()) };
        let mut rows = match groups.filter(|g| !g.is_empty()) {
            // a family: every quality category is read and folded together
            Some(list) => {
                let mut all = Vec::new();
                for g in &list {
                    all.extend(store.channels_sorted(Some(g.as_str()), "provider", show_hidden, 0, 8000)?);
                }
                all
            }
            None => store.channels_sorted(group.as_deref().filter(|g| !g.is_empty()), "provider", show_hidden, 0, 8000)?,
        };
        if let Some(q) = query.as_deref().map(|q| q.trim().to_lowercase()).filter(|q| !q.is_empty()) {
            rows.retain(|c| c.name.to_lowercase().contains(&q));
        }
        Ok(tally_core::quality::merge_with(rows, across.unwrap_or(true), lines.unwrap_or(true))
            .into_iter()
            .map(|m| MergedDto {
                key: m.key,
                name: m.name,
                selected: 0,
                variants: m.variants.into_iter().map(|v| VariantDto { channel: v.channel.into(), label: v.label, score: v.score, hevc: v.hevc }).collect(),
            })
            .collect())
    })
    .await
}

/// Favourites as channels: every quality of a favourite channel folded into one entry, in the user's order.
#[tauri::command]
async fn live_favorites_merged(lib: Lib<'_>) -> std::result::Result<Vec<MergedDto>, String> {
    let lib = lib.inner().clone();
    blocking(move || {
        let Some(store) = lib.active_store()? else { return Ok(Vec::new()) };
        Ok(store
            .favorites_merged()?
            .into_iter()
            .map(|(m, selected)| MergedDto {
                key: m.key,
                name: m.name,
                selected,
                variants: m.variants.into_iter().map(|v| VariantDto { channel: v.channel.into(), label: v.label, score: v.score, hevc: v.hevc }).collect(),
            })
            .collect())
    })
    .await
}

#[tauri::command]
async fn reorder_channels(lib: Lib<'_>, ids: Vec<i64>) -> std::result::Result<(), String> {
    let lib = lib.inner().clone();
    blocking(move || match lib.active_store()? {
        Some(mut s) => s.reorder_channels(&ids),
        None => Ok(()),
    })
    .await
}

#[tauri::command]
async fn set_hidden(lib: Lib<'_>, id: i64, hidden: bool) -> std::result::Result<(), String> {
    let lib = lib.inner().clone();
    blocking(move || match lib.active_store()? {
        Some(s) => s.set_hidden(id, hidden),
        None => Ok(()),
    })
    .await
}

#[tauri::command]
async fn reorder_groups(lib: Lib<'_>, names: Vec<String>) -> std::result::Result<(), String> {
    let lib = lib.inner().clone();
    blocking(move || match lib.active_store()? {
        Some(mut s) => s.reorder_groups(&names),
        None => Ok(()),
    })
    .await
}

#[tauri::command]
async fn set_group_hidden(lib: Lib<'_>, name: String, hidden: bool) -> std::result::Result<(), String> {
    let lib = lib.inner().clone();
    blocking(move || match lib.active_store()? {
        Some(s) => s.set_group_hidden(&name, hidden),
        None => Ok(()),
    })
    .await
}

#[tauri::command]
async fn set_favorite(lib: Lib<'_>, id: i64, fav: bool) -> std::result::Result<(), String> {
    let lib = lib.inner().clone();
    blocking(move || match lib.active_store()? {
        Some(s) => s.set_favorite(id, fav),
        None => Ok(()),
    })
    .await
}

#[derive(Serialize)]
struct PlayDto {
    /// A local address served by the app's own proxy. The provider's address and password never leave Rust.
    url: String,
}

#[tauri::command]
async fn play_channel(lib: Lib<'_>, proxy: State<'_, Proxy>, id: i64) -> std::result::Result<PlayDto, String> {
    let (lib, proxy) = (lib.inner().clone(), proxy.inner().clone());
    blocking(move || {
        let store = lib.active_store()?.ok_or_else(|| Error::Account("no playlist".into()))?;
        let ch = store.channel_by_id(id)?.ok_or_else(|| Error::Account("channel not found".into()))?;
        proxy.new_session();
        Ok(PlayDto { url: proxy.live_url_for(&ch.url) })
    })
    .await
}

#[tauri::command]
async fn diagnose_channel(lib: Lib<'_>, proxy: State<'_, Proxy>, id: i64) -> std::result::Result<String, String> {
    let (lib, proxy) = (lib.inner().clone(), proxy.inner().clone());
    blocking(move || {
        let store = lib.active_store()?.ok_or_else(|| Error::Account("no playlist".into()))?;
        let ch = store.channel_by_id(id)?.ok_or_else(|| Error::Account("channel not found".into()))?;
        let mut report = tally_core::proxy::diagnose(&ch.url);
        let last = proxy.last_problem();
        if !last.is_empty() {
            report.push_str(&format!("\nlast problem seen while playing: {last}"));
        }
        Ok(report)
    })
    .await
}

// ---- movies and series

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TitleDto {
    kind: String,
    id: String,
    name: String,
    group: String,
    poster: String,
    plot: String,
    rating: f64,
    year: String,
    ext: String,
}

fn title_dto(t: tally_core::model::Title, proxy: &Proxy) -> TitleDto {
    TitleDto {
        kind: t.kind,
        id: t.ext_id,
        name: t.name,
        group: t.group,
        poster: if t.poster.starts_with("http") { proxy.url_for(&t.poster) } else { String::new() },
        plot: t.plot,
        rating: t.rating,
        year: t.year,
        ext: t.ext,
    }
}

#[derive(Serialize)]
struct RowDto {
    /// Empty for the "recently added" row; the UI gives it a localised name.
    name: String,
    recent: bool,
    count: i64,
    items: Vec<TitleDto>,
}

/// Shelves for the Movies / Series screens: recently added first, then each category.
/// Downloads the catalogue first if this playlist never had it.
#[tauri::command]
async fn title_rows(lib: Lib<'_>, proxy: State<'_, Proxy>, kind: String, per_row: usize, max_rows: usize) -> std::result::Result<Vec<RowDto>, String> {
    let (lib, proxy) = (lib.inner().clone(), proxy.inner().clone());
    blocking(move || {
        let Some(mut store) = lib.active_store()? else { return Ok(Vec::new()) };
        if store.title_count(&kind)? == 0 {
            lib.sync_titles()?;
            store = lib.active_store()?.ok_or_else(|| Error::Account("no playlist".into()))?;
        }
        let mut rows = Vec::new();
        let recent = store.titles_recent(&kind, per_row)?;
        if !recent.is_empty() {
            rows.push(RowDto { name: String::new(), recent: true, count: store.title_count(&kind)?, items: recent.into_iter().map(|t| title_dto(t, &proxy)).collect() });
        }
        for (g, count) in store.title_groups(&kind)?.into_iter().take(max_rows) {
            let items = store.titles_in(&kind, Some(&g), 0, per_row)?;
            rows.push(RowDto { name: g, recent: false, count, items: items.into_iter().map(|t| title_dto(t, &proxy)).collect() });
        }
        Ok(rows)
    })
    .await
}

/// A category as a grid (paged), or search results when `query` is set.
#[tauri::command]
async fn title_page(lib: Lib<'_>, proxy: State<'_, Proxy>, kind: String, group: Option<String>, query: Option<String>, offset: usize, limit: usize) -> std::result::Result<Vec<TitleDto>, String> {
    let (lib, proxy) = (lib.inner().clone(), proxy.inner().clone());
    blocking(move || {
        let Some(store) = lib.active_store()? else { return Ok(Vec::new()) };
        let list = match query.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
            Some(q) => store.titles_search(&kind, q, limit)?,
            None if group.is_none() && offset == 0 && limit == 0 => Vec::new(),
            None => store.titles_in(&kind, group.as_deref(), offset, limit)?,
        };
        Ok(list.into_iter().map(|t| title_dto(t, &proxy)).collect())
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EpisodeDto {
    id: String,
    season: u32,
    number: u32,
    title: String,
    plot: String,
    duration: String,
    ext: String,
}

#[derive(Serialize)]
struct SeriesDto {
    name: String,
    plot: String,
    episodes: Vec<EpisodeDto>,
}

#[tauri::command]
async fn series_detail(lib: Lib<'_>, id: String) -> std::result::Result<SeriesDto, String> {
    let lib = lib.inner().clone();
    blocking(move || {
        let client = lib.client()?.ok_or_else(|| Error::Account("no playlist".into()))?;
        let d = client.series_detail(&id)?;
        Ok(SeriesDto {
            name: d.name,
            plot: d.plot,
            episodes: d.episodes.into_iter().map(|e| EpisodeDto { id: e.id, season: e.season, number: e.number, title: e.title, plot: e.plot, duration: e.duration, ext: e.ext }).collect(),
        })
    })
    .await
}

/// `kind` is `movie` or `episode`. The address stays here; the UI only receives the local one.
#[tauri::command]
async fn play_title(lib: Lib<'_>, proxy: State<'_, Proxy>, kind: String, id: String, ext: String) -> std::result::Result<PlayDto, String> {
    let (lib, proxy) = (lib.inner().clone(), proxy.inner().clone());
    blocking(move || {
        let client = lib.client()?.ok_or_else(|| Error::Account("no playlist".into()))?;
        let url = if kind == "movie" { client.movie_url(&id, &ext) } else { client.episode_url(&id, &ext) };
        proxy.new_session();
        Ok(PlayDto { url: proxy.url_for(&url) })
    })
    .await
}

// ---- high-quality player (libmpv)

#[tauri::command]
fn hq_available(hq: State<'_, Arc<hq::Hq>>) -> bool {
    hq.available()
}

#[tauri::command]
fn hq_play(
    app: tauri::AppHandle,
    hq: State<'_, Arc<hq::Hq>>,
    lib: Lib<'_>,
    proxy: State<'_, Proxy>,
    items: Vec<hq::Item>,
    index: usize,
    options: hq::Options,
) -> std::result::Result<(), String> {
    hq.inner().play(&app, lib.inner(), proxy.inner(), items, index, options).map_err(|e| e.to_string())
}

/// Open one of the few known sign-up pages in the system browser (never an arbitrary address).
#[tauri::command]
fn open_help_page(url: String) -> std::result::Result<(), String> {
    const OK: [&str; 4] = ["https://www.opensubtitles.com/", "https://subdl.com/", "https://opensubtitles.com/", "https://www.subdl.com/"];
    if !OK.iter().any(|p| url.starts_with(p)) {
        return Err("address not allowed".into());
    }
    #[cfg(windows)]
    let r = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", &url]).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(&url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(&url).spawn();
    r.map(|_| ()).map_err(|e| e.to_string())
}

const SUBS_KEY: &str = "opensubtitles-key";
const SUBDL_KEY: &str = "subdl-key";

fn subs_slot(provider: &str) -> std::result::Result<&'static str, String> {
    match provider {
        "opensubtitles" => Ok(SUBS_KEY),
        "subdl" => Ok(SUBDL_KEY),
        _ => Err("unknown subtitle provider".into()),
    }
}

#[tauri::command]
fn subs_key_set(provider: String, key: String) -> std::result::Result<(), String> {
    let slot = subs_slot(&provider)?;
    let key = key.trim().to_string();
    if key.is_empty() {
        Keychain.delete(slot);
        return Ok(());
    }
    Keychain.set(slot, &key).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct SubsStatus {
    opensubtitles: bool,
    subdl: bool,
}

#[tauri::command]
fn subs_key_status() -> SubsStatus {
    let has = |k: &str| Keychain.get(k).is_some_and(|v| !v.is_empty());
    SubsStatus { opensubtitles: has(SUBS_KEY), subdl: has(SUBDL_KEY) }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SubHitDto {
    provider: String,
    file_id: i64,
    link: String,
    language: String,
    release: String,
    downloads: i64,
    hearing_impaired: bool,
}

#[derive(Serialize)]
struct SubsFound {
    hits: Vec<SubHitDto>,
    errors: Vec<String>,
}

/// Ask every provider that has a key; one failing never hides what the others found.
#[tauri::command]
async fn subs_search(title: String, year: Option<i32>, kind: String, season: Option<u32>, episode: Option<u32>, languages: String) -> std::result::Result<SubsFound, String> {
    blocking(move || {
        let q = tally_core::subs::Query { title, year, kind, season, episode, languages };
        let mut hits = Vec::new();
        let mut errors = Vec::new();
        let mut asked = 0;
        if let Some(k) = Keychain.get(SUBS_KEY).filter(|k| !k.is_empty()) {
            asked += 1;
            match tally_core::subs::search_os(&k, &q) { Ok(h) => hits.extend(h), Err(e) => errors.push(e.to_string()) }
        }
        if let Some(k) = Keychain.get(SUBDL_KEY).filter(|k| !k.is_empty()) {
            asked += 1;
            match tally_core::subs::search_subdl(&k, &q) { Ok(h) => hits.extend(h), Err(e) => errors.push(e.to_string()) }
        }
        if asked == 0 {
            return Err(Error::Account("add a subtitle API key in Settings first".into()));
        }
        hits.sort_by(|a, b| b.downloads.cmp(&a.downloads));
        let hits = hits.into_iter().map(|h| SubHitDto { provider: h.provider, file_id: h.file_id, link: h.link, language: h.language, release: h.release, downloads: h.downloads, hearing_impaired: h.hearing_impaired }).collect();
        Ok(SubsFound { hits, errors })
    })
    .await
}

/// Download (or reuse the cached copy of) one subtitle; returns where it is on this computer.
#[tauri::command]
async fn subs_download(app: tauri::AppHandle, provider: String, file_id: i64, link: String) -> std::result::Result<String, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("subs");
    blocking(move || {
        let path = if provider == "subdl" {
            tally_core::subs::download_subdl(&link, &dir)?
        } else {
            let key = Keychain.get(SUBS_KEY).unwrap_or_default();
            tally_core::subs::download_os(&key, file_id, &dir)?
        };
        Ok(path.to_string_lossy().into_owned())
    })
    .await
}

/// Read a downloaded subtitle file (only from the app's own subtitle folder) so the built-in player can show it.
#[tauri::command]
async fn subs_read(app: tauri::AppHandle, path: String) -> std::result::Result<String, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("subs");
    blocking(move || {
        let dir = std::fs::canonicalize(&dir)?;
        let file = std::fs::canonicalize(&path)?;
        if !file.starts_with(&dir) {
            return Err(Error::Account("not a subtitle file of this app".into()));
        }
        let bytes = std::fs::read(&file)?;
        if bytes.len() > 4_000_000 {
            return Err(Error::Account("subtitle file is too large".into()));
        }
        let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(&bytes);
        Ok(String::from_utf8_lossy(bytes).into_owned())
    })
    .await
}

#[tauri::command]
fn hq_stop(hq: State<'_, Arc<hq::Hq>>) {
    hq.stop();
}

#[tauri::command]
async fn forget_watch(lib: Lib<'_>, kind: String, ids: Vec<String>) -> std::result::Result<(), String> {
    let lib = lib.inner().clone();
    blocking(move || match lib.active_store()? {
        Some(s) => {
            for id in ids {
                s.forget_watch(&kind, &id)?;
            }
            Ok(())
        }
        None => Ok(()),
    })
    .await
}

#[tauri::command]
async fn record_watch(lib: Lib<'_>, kind: String, id: String) -> std::result::Result<(), String> {
    let lib = lib.inner().clone();
    blocking(move || match lib.active_store()? {
        Some(s) => s.record_watch(&kind, &id),
        None => Ok(()),
    })
    .await
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct HomeDto {
    last_live: Option<ChannelDto>,
    now_title: String,
    next_title: String,
    now_stop: i64,
    now_start: i64,
    recent_live: Vec<ChannelDto>,
    favorites: Vec<ChannelDto>,
    recent_merged: Vec<MergedDto>,
    favorites_merged: Vec<MergedDto>,
    continue_titles: Vec<TitleDto>,
    new_movies: Vec<TitleDto>,
    new_series: Vec<TitleDto>,
    live_count: i64,
    movie_count: i64,
    series_count: i64,
}

fn merged_dto(m: tally_core::quality::Merged, selected: i64) -> MergedDto {
    MergedDto {
        key: m.key,
        name: m.name,
        selected,
        variants: m.variants.into_iter().map(|v| VariantDto { channel: v.channel.into(), label: v.label, score: v.score, hevc: v.hevc }).collect(),
    }
}

#[derive(serde::Deserialize)]
struct TopicIn {
    id: String,
    name: String,
    aliases: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AiringDto {
    topic: String,
    topic_name: String,
    title: String,
    start: i64,
    stop: i64,
    fixture: bool,
    channel: ChannelDto,
}

/// Optional: programmes in the guide that name one of the user's teams, from now to `hours` ahead.
#[tauri::command]
async fn smart_airing(lib: Lib<'_>, topics: Vec<TopicIn>, hours: i64) -> std::result::Result<Vec<AiringDto>, String> {
    let lib = lib.inner().clone();
    blocking(move || {
        let Some(s) = lib.active_store()? else { return Ok(vec![]) };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let topics: Vec<tally_core::smart::Topic> = topics.into_iter().take(20).map(|t| tally_core::smart::Topic { id: t.id, name: t.name, aliases: t.aliases.into_iter().take(12).collect() }).collect();
        let found = tally_core::smart::airing(&s, &topics, now, now + hours.clamp(1, 12) * 3600, 12)?;
        Ok(found.into_iter().map(|a| AiringDto { topic: a.topic, topic_name: a.topic_name, title: a.programme.title, start: a.programme.start, stop: a.programme.stop, fixture: a.fixture, channel: a.channel.into() }).collect())
    })
    .await
}

#[derive(Serialize)]
struct GuideSourceDto {
    index: usize,
    /// Only the site name: the link itself may carry a token and never goes to the UI.
    site: String,
}

fn site_of(link: &str) -> String {
    let rest = link.split("://").nth(1).unwrap_or("");
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("");
    if host.is_empty() { "guide".into() } else { host.to_string() }
}

#[tauri::command]
fn guide_sources_list(lib: Lib<'_>) -> Vec<GuideSourceDto> {
    lib.guide_sources().iter().enumerate().map(|(index, l)| GuideSourceDto { index, site: site_of(l) }).collect()
}

#[tauri::command]
fn guide_sources_add(lib: Lib<'_>, link: String) -> std::result::Result<(), String> {
    lib.add_guide_source(&link).map_err(|e| e.to_string())
}

#[tauri::command]
fn guide_sources_remove(lib: Lib<'_>, index: usize) -> std::result::Result<(), String> {
    lib.remove_guide_source(index).map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExtraGuideDto {
    programmes: usize,
    matched: usize,
}

/// Read the extra guide links now and attach them to the active list.
#[tauri::command]
async fn guide_extra_sync(lib: Lib<'_>) -> std::result::Result<ExtraGuideDto, String> {
    let lib = lib.inner().clone();
    blocking(move || {
        let (programmes, matched) = lib.sync_extra_guides()?;
        Ok(ExtraGuideDto { programmes, matched })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CoverageDto {
    with_guide: i64,
    total: i64,
}

/// How many of the active list's channels have programme data to show.
#[tauri::command]
async fn epg_coverage(lib: Lib<'_>) -> std::result::Result<CoverageDto, String> {
    let lib = lib.inner().clone();
    blocking(move || {
        let Some(s) = lib.active_store()? else { return Ok(CoverageDto { with_guide: 0, total: 0 }) };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let (with_guide, total) = tally_core::smart::coverage(&s, now)?;
        Ok(CoverageDto { with_guide, total })
    })
    .await
}

/// Everything the Home launcher shows, in one call. Never downloads: empty shelves just stay empty.
#[tauri::command]
async fn home_data(lib: Lib<'_>, proxy: State<'_, Proxy>) -> std::result::Result<HomeDto, String> {
    let (lib, proxy) = (lib.inner().clone(), proxy.inner().clone());
    blocking(move || {
        let Some(s) = lib.active_store()? else {
            return Ok(HomeDto { last_live: None, now_title: String::new(), next_title: String::new(), now_stop: 0, now_start: 0, recent_live: vec![], favorites: vec![], recent_merged: vec![], favorites_merged: vec![], continue_titles: vec![], new_movies: vec![], new_series: vec![], live_count: 0, movie_count: 0, series_count: 0 });
        };
        let mut recent_live: Vec<ChannelDto> = Vec::new();
        let mut recent_ids: Vec<i64> = Vec::new();
        for r in s.recent_watched("live", 12)? {
            if let Ok(id) = r.parse::<i64>() {
                recent_ids.push(id);
                if let Some(c) = s.channel_by_id(id)? { recent_live.push(c.into()); }
            }
        }
        let last_live = recent_live.first().map(|c| ChannelDto { id: c.id, tvg_id: c.tvg_id.clone(), name: c.name.clone(), group: c.group.clone(), logo: c.logo.clone(), number: c.number, fav: c.fav, hidden: c.hidden });
        let mut cont: Vec<(String, String)> = Vec::new();
        for kind in ["movie", "series"] {
            for r in s.recent_watched(kind, 12)? { cont.push((kind.to_string(), r)); }
        }
        let mut continue_titles = Vec::new();
        for (k, id) in cont {
            if let Some(t) = s.title(&k, &id)? { continue_titles.push(title_dto(t, &proxy)); }
        }
        let (mut now_title, mut next_title, mut now_start, mut now_stop) = (String::new(), String::new(), 0, 0);
        if let Some(c) = &last_live {
            if !c.tvg_id.is_empty() {
                let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
                let (n, x) = s.now_next(&c.tvg_id, t)?;
                if let Some(n) = n.filter(|n| n.start <= t) { now_title = n.title; now_start = n.start; now_stop = n.stop; }
                if let Some(x) = x { next_title = x.title; }
            }
        }
        Ok(HomeDto {
            now_title, next_title, now_start, now_stop,
            last_live,
            recent_merged: {
                let rows: Vec<_> = recent_ids.iter().skip(1).filter_map(|id| s.channel_by_id(*id).ok().flatten()).collect();
                s.merged_for(rows)?.into_iter().map(|(m, sel)| merged_dto(m, sel)).collect()
            },
            favorites_merged: s.favorites_merged()?.into_iter().take(14).map(|(m, sel)| merged_dto(m, sel)).collect(),
            recent_live: recent_live.into_iter().skip(1).collect(),
            favorites: s.favorites()?.into_iter().take(14).map(Into::into).collect(),
            continue_titles,
            new_movies: s.titles_recent("movie", 14)?.into_iter().map(|t| title_dto(t, &proxy)).collect(),
            new_series: s.titles_recent("series", 14)?.into_iter().map(|t| title_dto(t, &proxy)).collect(),
            live_count: s.channel_count()?,
            movie_count: s.title_count("movie")?,
            series_count: s.title_count("series")?,
        })
    })
    .await
}

#[tauri::command]
async fn bulk_channels(lib: Lib<'_>, ids: Vec<i64>, action: String, group: Option<String>) -> std::result::Result<(), String> {
    let lib = lib.inner().clone();
    blocking(move || {
        let Some(mut s) = lib.active_store()? else { return Ok(()) };
        match action.as_str() {
            "favorite" => s.set_favorites(&ids, true),
            "unfavorite" => s.set_favorites(&ids, false),
            "hide" => s.set_hidden_many(&ids, true),
            "unhide" => s.set_hidden_many(&ids, false),
            "move" => s.move_channels(&ids, group.as_deref().unwrap_or("")),
            _ => Err(Error::Account("unknown action".into())),
        }
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GuideStatus {
    count: i64,
    newest: i64,
}

#[tauri::command]
async fn guide_status(lib: Lib<'_>) -> std::result::Result<GuideStatus, String> {
    let lib = lib.inner().clone();
    blocking(move || match lib.active_store()? {
        Some(s) => {
            let (count, newest) = s.guide_info()?;
            Ok(GuideStatus { count, newest })
        }
        None => Ok(GuideStatus { count: 0, newest: 0 }),
    })
    .await
}

#[tauri::command]
async fn guide_sync(lib: Lib<'_>) -> std::result::Result<usize, String> {
    let lib = lib.inner().clone();
    blocking(move || lib.sync_guide()).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgDto {
    start: i64,
    stop: i64,
    title: String,
    desc: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GuideRowDto {
    channel: ChannelDto,
    progs: Vec<ProgDto>,
}

/// Channels with their programmes between `from` and `to` (unix seconds).
/// `source` is `fav`, `all` or `group:<name>`.
#[tauri::command]
async fn guide_rows(lib: Lib<'_>, source: String, from: i64, to: i64, offset: usize, limit: usize) -> std::result::Result<Vec<GuideRowDto>, String> {
    let lib = lib.inner().clone();
    blocking(move || {
        let Some(s) = lib.active_store()? else { return Ok(Vec::new()) };
        let (fav, group) = match source.as_str() {
            "fav" => (true, None),
            "all" => (false, None),
            g => (false, g.strip_prefix("group:")),
        };
        let chans = s.guide_channels(fav, group, from, to, offset, limit.clamp(1, 200))?;
        let mut out = Vec::new();
        for c in chans {
            let progs = s
                .guide_window(&c.tvg_id, from, to)?
                .into_iter()
                .map(|p| ProgDto { start: p.start, stop: p.stop, title: p.title, desc: p.desc })
                .collect();
            out.push(GuideRowDto { channel: c.into(), progs });
        }
        Ok(out)
    })
    .await
}

#[tauri::command]
async fn live_favorites(lib: Lib<'_>) -> std::result::Result<Vec<ChannelDto>, String> {
    let lib = lib.inner().clone();
    blocking(move || match lib.active_store()? {
        Some(s) => Ok(s.favorites()?.into_iter().map(Into::into).collect()),
        None => Ok(Vec::new()),
    })
    .await
}

#[tauri::command]
async fn reorder_favorites(lib: Lib<'_>, ids: Vec<i64>) -> std::result::Result<(), String> {
    let lib = lib.inner().clone();
    blocking(move || match lib.active_store()? {
        Some(mut s) => s.reorder_favorites(&ids),
        None => Ok(()),
    })
    .await
}

#[tauri::command]
fn core_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            app.manage(Arc::new(Library::new(dir, Box::new(Keychain))));
            app.manage(Proxy::start().map_err(|e| e.to_string())?);
            // the player library may sit next to the app or in its resources
            let mut dirs = Vec::new();
            if let Ok(exe) = std::env::current_exe() {
                if let Some(d) = exe.parent() {
                    dirs.push(d.to_path_buf());
                    dirs.push(d.join("resources"));
                }
            }
            if let Ok(r) = app.path().resource_dir() {
                dirs.push(r.clone());
                dirs.push(r.join("resources"));
            }
            app.manage(Arc::new(hq::Hq::new(dirs)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            record_watch,
            forget_watch,
            bulk_channels,
            guide_status,
            guide_sync,
            guide_rows,
            home_data,
            smart_airing,
            epg_coverage,
            guide_sources_list,
            guide_sources_add,
            guide_sources_remove,
            guide_extra_sync,
            playlists_list,
            playlist_save,
            playlist_save_m3u,
            playlist_links,
            playlist_export_file,
            playlist_to_xtream,
            playlist_to_m3u,
            playlist_refresh,
            playlist_auto_refresh,
            playlist_remove,
            playlist_activate,
            live_groups,
            live_channels,
            live_channels_sorted,
            live_channels_merged,
            live_favorites_merged,
            reorder_channels,
            set_hidden,
            reorder_groups,
            set_group_hidden,
            set_favorite,
            play_channel,
            diagnose_channel,
            hq_available,
            hq_play,
            hq_stop,
            open_help_page,
            subs_key_set,
            subs_key_status,
            subs_search,
            subs_download,
            subs_read,
            title_rows,
            title_page,
            series_detail,
            play_title,
            live_favorites,
            reorder_favorites,
            core_version
        ])
        .run(tauri::generate_context!())
        .expect("error while running TidyPlay IPTV");
}

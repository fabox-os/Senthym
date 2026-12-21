//! A person's own Subsonic/Ampache-compatible server (Navidrome, Airsonic, Nextcloud Music...)
//! as a music source: sign in once, their songs are found alongside YouTube Music's and
//! SoundCloud's in search, and play straight from the server (issue
//! [#6](https://github.com/fabox-os/Senthym/issues/6)).
//!
//! Talks the [Subsonic API](http://www.subsonic.org/pages/api.jsp) (every server named in the
//! issue implements it, Ampache included via its own Subsonic-compatible endpoint), the same
//! `/rest/...` requests any Subsonic client sends, token-authenticated so the password itself is
//! never sent again once saved. Verified against a real local server (Navidrome) while this was
//! built, not only read from the spec — every endpoint used here (`ping`, `search3`,
//! `getArtists`, `getAlbum`, `stream`, `getCoverArt`) was called for real and checked against
//! what it actually returned.
//!
//! The server address, username and password are kept in their own file
//! (`subsonic.json` in the data folder, like `spotify.json`), not in the main library file.

use crate::model::*;
use serde_json::Value;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

const CLIENT: &str = "senthym";
const API_VERSION: &str = "1.16.1";

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Auth {
    /// e.g. "https://music.example.com" — no trailing slash, no `/rest` (added per request).
    pub server: String,
    pub username: String,
    pub password: String,
}

static AUTH: Mutex<Option<Auth>> = Mutex::new(None);

fn auth_path() -> std::path::PathBuf {
    crate::store::data_dir().join("subsonic.json")
}

pub fn load_auth() -> Option<Auth> {
    let a: Option<Auth> = std::fs::read_to_string(auth_path()).ok().and_then(|s| serde_json::from_str(&s).ok());
    *AUTH.lock().unwrap() = a.clone().filter(|a| !a.server.is_empty());
    a
}

fn save_auth(a: &Auth) {
    if let Ok(s) = serde_json::to_string(a) {
        let p = auth_path();
        let _ = std::fs::write(&p, s);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
        }
    }
    *AUTH.lock().unwrap() = Some(a.clone());
}

pub fn connected() -> bool {
    AUTH.lock().unwrap().as_ref().map(|a| !a.server.is_empty()).unwrap_or(false)
}

pub fn current() -> Option<Auth> {
    AUTH.lock().unwrap().clone()
}

pub fn disconnect() {
    let _ = std::fs::remove_file(auth_path());
    *AUTH.lock().unwrap() = None;
}

/// A fresh random salt for the token (`token = md5(password + salt)`), per the Subsonic spec's
/// recommended auth, so the password itself crosses the wire only once, when first saved.
fn salt() -> String {
    use rand::Rng;
    rand::thread_rng().sample_iter(rand::distributions::Alphanumeric).take(12).map(char::from).collect()
}

fn token(password: &str, salt: &str) -> String {
    use md5::{Digest, Md5};
    let digest = Md5::digest(format!("{password}{salt}").as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// The `u=...&t=...&s=...&v=...&c=...&f=json` suffix every request needs.
fn auth_query(a: &Auth) -> String {
    let s = salt();
    let t = token(&a.password, &s);
    format!("u={}&t={t}&s={s}&v={API_VERSION}&c={CLIENT}&f=json", urlencoding::encode(&a.username))
}

fn base_url(a: &Auth) -> String {
    format!("{}/rest", a.server.trim_end_matches('/'))
}

fn get(a: &Auth, endpoint: &str, extra: &str) -> Result<Value, String> {
    let url = format!("{}/{endpoint}.view?{}{}", base_url(a), auth_query(a), extra);
    let resp = ureq::get(&url).timeout(Duration::from_secs(15)).call().map_err(|e| e.to_string())?;
    let v: Value = resp.into_json().map_err(|e| e.to_string())?;
    let r = &v["subsonic-response"];
    if r["status"].as_str() != Some("ok") {
        let msg = r["error"]["message"].as_str().unwrap_or("the server refused the request").to_string();
        return Err(msg);
    }
    Ok(v)
}

/// Checks a server address and sign-in without saving anything — used by the "Connect" button in
/// Settings so a mistake is caught before it's kept.
pub fn ping(server: &str, username: &str, password: &str) -> Result<(), String> {
    let server = server.trim();
    if server.is_empty() || username.trim().is_empty() {
        return Err("Enter a server address and a username.".into());
    }
    let a = Auth { server: server.to_string(), username: username.trim().to_string(), password: password.to_string() };
    get(&a, "ping", "").map(|_| ())
}

/// Checks a server and, if it answers, saves it as the connected server.
pub fn connect(server: &str, username: &str, password: &str) -> Result<(), String> {
    let server = server.trim().trim_end_matches('/').to_string();
    ping(&server, username, password)?;
    save_auth(&Auth { server, username: username.trim().to_string(), password: password.to_string() });
    Ok(())
}

fn with_auth<T>(f: impl FnOnce(&Auth) -> Result<T, String>) -> Result<T, String> {
    let a = current().ok_or_else(|| "Not connected to a server".to_string())?;
    f(&a)
}

/// Where a song streams from (its address on the server, with its own, short-lived auth).
pub fn stream_url(id: &str) -> Option<String> {
    let a = current()?;
    Some(format!("{}/stream.view?{}&id={id}", base_url(&a), auth_query(&a)))
}

/// The song's (or album's, or artist's) cover picture, if the server has one.
pub fn cover_url(id: &str) -> Option<String> {
    let a = current()?;
    Some(format!("{}/getCoverArt.view?{}&id={id}&size=500", base_url(&a), auth_query(&a)))
}

fn song_track(s: &Value, cover: Option<String>) -> Track {
    let id = s["id"].as_str().unwrap_or("").to_string();
    Track {
        source: Source::Subsonic(id.clone()),
        title: s["title"].as_str().unwrap_or("").to_string(),
        artist: s["artist"].as_str().unwrap_or("").to_string(),
        artist_id: s["artistId"].as_str().map(String::from),
        album: s["album"].as_str().unwrap_or("").to_string(),
        album_id: s["albumId"].as_str().map(String::from),
        duration_ms: s["duration"].as_u64().unwrap_or(0) * 1000,
        thumb: cover.or_else(|| cover_url(&id)),
    }
}

fn song_item(s: &Value) -> Item {
    let id = s["id"].as_str().unwrap_or("").to_string();
    let t = song_track(s, None);
    Item { kind: ItemKind::Song, id: format!("sub:{id}"), title: t.title.clone(), subtitle: format!("Song • {}", t.artist), thumb: t.thumb.clone(), track: Some(t) }
}

/// Songs matching `query` on the server, in the same shape search results from every other
/// source already use, so they merge straight into the one search list.
pub fn search(query: &str) -> Result<Vec<Item>, String> {
    with_auth(|a| {
        let v = get(a, "search3", &format!("&query={}&songCount=25&artistCount=0&albumCount=0", urlencoding::encode(query)))?;
        let songs = v["subsonic-response"]["searchResult3"]["song"].as_array().cloned().unwrap_or_default();
        Ok(songs.iter().map(song_item).collect())
    })
}

/// Every artist on the server, alphabetically (`getArtists`, grouped by the server into letter
/// buckets already — flattened here into one list).
pub fn artists() -> Result<Vec<Item>, String> {
    with_auth(|a| {
        let v = get(a, "getArtists", "")?;
        let mut out = vec![];
        for group in v["subsonic-response"]["artists"]["index"].as_array().cloned().unwrap_or_default() {
            for ar in group["artist"].as_array().cloned().unwrap_or_default() {
                let id = ar["id"].as_str().unwrap_or("").to_string();
                let name = ar["name"].as_str().unwrap_or("").to_string();
                let albums = ar["albumCount"].as_u64().unwrap_or(0);
                out.push(Item {
                    kind: ItemKind::Artist,
                    id: format!("sub-artist:{id}"),
                    title: name.clone(),
                    subtitle: format!("{albums} album{}", if albums == 1 { "" } else { "s" }),
                    thumb: ar["coverArt"].as_str().map(|c| cover_url(c)).unwrap_or(None).or_else(|| cover_url(&id)),
                    track: None,
                });
            }
        }
        Ok(out)
    })
}

/// An artist's albums (`getArtist`).
pub fn albums_for_artist(artist_id: &str) -> Result<Vec<Item>, String> {
    with_auth(|a| {
        let v = get(a, "getArtist", &format!("&id={artist_id}"))?;
        let albums = v["subsonic-response"]["artist"]["album"].as_array().cloned().unwrap_or_default();
        Ok(albums
            .iter()
            .map(|al| {
                let id = al["id"].as_str().unwrap_or("").to_string();
                let year = al["year"].as_u64().map(|y| format!(" • {y}")).unwrap_or_default();
                Item {
                    kind: ItemKind::Album,
                    id: format!("sub-album:{id}"),
                    title: al["name"].as_str().unwrap_or("").to_string(),
                    subtitle: format!("Album{year}"),
                    thumb: cover_url(&id),
                    track: None,
                }
            })
            .collect())
    })
}

/// An album's songs, in track order (`getAlbum`).
pub fn album_songs(album_id: &str) -> Result<Vec<Track>, String> {
    with_auth(|a| {
        let v = get(a, "getAlbum", &format!("&id={album_id}"))?;
        let mut songs = v["subsonic-response"]["album"]["song"].as_array().cloned().unwrap_or_default();
        songs.sort_by_key(|s| s["track"].as_u64().unwrap_or(0));
        Ok(songs.iter().map(|s| song_track(s, None)).collect())
    })
}

/// The song's audio, downloaded once and cached like any other source's
/// (`helper::audio_cache`/`helper::cached`, just a plain authenticated HTTP download — the
/// server already serves a direct, playable stream, so there is nothing for yt-dlp to do here).
pub fn fetch(id: &str) -> Result<PathBuf, String> {
    if let Some(p) = crate::helper::cached(&format!("sub_{id}")) {
        return Ok(p);
    }
    let url = stream_url(id).ok_or_else(|| "Not connected to a server".to_string())?;
    let resp = ureq::get(&url).timeout(Duration::from_secs(120)).call().map_err(|e| e.to_string())?;
    let ext = match resp.content_type() {
        "audio/flac" => "flac",
        "audio/ogg" | "audio/vorbis" => "ogg",
        "audio/mp4" | "audio/aac" | "audio/x-m4a" => "m4a",
        "audio/opus" => "opus",
        _ => "mp3",
    };
    let dir = crate::helper::audio_cache();
    let tmp = dir.join(format!("sub_{id}.{ext}.part"));
    let dest = dir.join(format!("sub_{id}.{ext}"));
    let mut file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
    std::io::copy(&mut resp.into_reader().take(200 * 1024 * 1024), &mut file).map_err(|e| e.to_string())?;
    drop(file);
    std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

//! Extra music sources, all usable without any developer key:
//! - SoundCloud: public tracks, searched and played through the yt-dlp helper.
//! - Google account (YouTube Music): the sign-in already saved in the person's browser is read by
//!   yt-dlp; with it, YouTube Music requests are made as that account, so its liked songs,
//!   playlists, albums and artists can be saved into the app's own library.

use crate::model::*;
use crate::store::data_dir;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

// ---------------------------------------------------------------- SoundCloud

/// SoundCloud Go+ songs only give a 30-second preview to free listeners; those are left out.
pub const SOUNDCLOUD_PREVIEW_SECONDS: f64 = 30.5;

pub fn soundcloud_search(query: &str) -> Result<Vec<Item>, String> {
    let bin = crate::helper::ensure()?;
    let out = crate::sys::cmd(bin)
        .args(["-q", "--no-warnings", "--flat-playlist", "-J", &format!("scsearch25:{query}")])
        .output()
        .map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| "SoundCloud didn't answer".to_string())?;
    let mut items = vec![];
    for e in v["entries"].as_array().cloned().unwrap_or_default() {
        let dur = e["duration"].as_f64().unwrap_or(0.0);
        if dur > 0.0 && dur < SOUNDCLOUD_PREVIEW_SECONDS {
            continue;
        }
        let url = e["webpage_url"].as_str().or(e["url"].as_str()).unwrap_or("").to_string();
        if url.is_empty() {
            continue;
        }
        let thumb = e["thumbnails"].as_array().and_then(|a| {
            a.iter().find(|t| t["id"].as_str() == Some("t500x500")).or_else(|| a.last()).and_then(|t| t["url"].as_str()).map(String::from)
        });
        let title = e["title"].as_str().unwrap_or("").to_string();
        let artist = e["uploader"].as_str().unwrap_or("").to_string();
        let track = Track {
            source: Source::Url(url.clone()),
            title: title.clone(),
            artist: artist.clone(),
            artist_id: None,
            album: "SoundCloud".into(),
            album_id: None,
            duration_ms: (dur * 1000.0) as u64,
            thumb: thumb.clone(),
        };
        items.push(Item { kind: ItemKind::Song, id: url, title, subtitle: format!("SoundCloud • {artist}"), thumb, track: Some(track) });
    }
    Ok(items)
}

// ---------------------------------------------------------------- Google account (YouTube Music)

const NOT_SIGNED_IN: &str = "YouTube says this browser isn't signed in. Sign in to music.youtube.com there, then connect again.";

/// Set when the last library sync failed because YouTube no longer accepts the saved sign-in
/// (as opposed to there being no connection).
static REJECTED: AtomicBool = AtomicBool::new(false);

pub fn sign_in_rejected() -> bool {
    REJECTED.load(Ordering::SeqCst)
}

const NO_SIGN_IN: &str = "No Google sign-in found in that browser. Sign in to music.youtube.com there first, then try again.";

#[derive(Clone)]
struct GoogleSession {
    cookie_header: String,
    sapisid: String,
}

static SESSION: Mutex<Option<GoogleSession>> = Mutex::new(None);

fn cookie_file() -> std::path::PathBuf {
    data_dir().join("youtube-cookies.txt")
}

/// How many times the person signed out: a refresh that was already running must not sign them back in.
static SIGN_OUTS: AtomicU64 = AtomicU64::new(0);

/// Read the YouTube sign-in from a browser (through yt-dlp) and keep it for YouTube Music requests.
/// The sign-in already saved is only replaced once the new one is known to work.
pub fn connect_google(browser: &str) -> Result<(), String> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let sign_outs = SIGN_OUTS.load(Ordering::SeqCst);
    let bin = crate::helper::ensure()?;
    // yt-dlp refuses a cookie file that already exists but is empty ("does not look like a Netscape
    // format cookies file"), which is what a failed attempt can leave behind. So write to a fresh
    // file and only move it into place once it has a working sign-in in it.
    let path = cookie_file();
    let fresh = path.with_extension("new");
    let _ = std::fs::remove_file(&fresh);
    let out = crate::sys::cmd(bin)
        .args(["--cookies-from-browser", browser, "--cookies"])
        .arg(&fresh)
        .args(["-q", "--no-warnings", "--skip-download", "--flat-playlist", "--playlist-items", "1", "https://music.youtube.com/playlist?list=LM"])
        .output()
        .map_err(|e| e.to_string())?;
    let text = std::fs::read_to_string(&fresh).unwrap_or_default();
    if text.is_empty() {
        let _ = std::fs::remove_file(&fresh);
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err.lines().filter(|l| l.contains("ERROR")).last().unwrap_or("couldn't read the browser's sign-in").replace("ERROR: ", "");
        return Err(crate::helper::browser_help(browser, &line));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&fresh, std::fs::Permissions::from_mode(0o600));
    }
    let checked = parse_session(&text, chrono::Utc::now().timestamp())
        .ok_or_else(|| NO_SIGN_IN.to_string())
        .and_then(|s| check_signed_in(&s).map(|()| s));
    let session = match checked {
        Ok(s) if SIGN_OUTS.load(Ordering::SeqCst) == sign_outs => s,
        other => {
            let _ = std::fs::remove_file(&fresh);
            return Err(other.err().unwrap_or_else(|| "Signed out".into()));
        }
    };
    std::fs::rename(&fresh, &path).map_err(|e| e.to_string())?;
    *SESSION.lock().unwrap() = Some(session);
    Ok(())
}

/// YouTube stopped accepting the saved sign-in (browsers renew it all the time, a saved copy goes
/// stale): read it again from the same browser. True when a request is worth repeating.
/// Tried at most once a minute; callers that arrive meanwhile wait and share the answer.
pub fn refresh_google() -> bool {
    static LAST: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, ok)) = *last {
        if at.elapsed() < Duration::from_secs(60) {
            return ok && google_connected();
        }
    }
    let browser = crate::helper::browser();
    if browser.is_empty() || !google_connected() {
        return false;
    }
    let result = connect_google(&browser);
    match &result {
        Ok(()) => eprintln!("[senthym] YouTube sign-in renewed from the browser"),
        Err(e) => eprintln!("[senthym] couldn't renew the YouTube sign-in: {e}"),
    }
    *last = Some((Instant::now(), result.is_ok()));
    result.is_ok()
}

/// The original's `YouTube.validateLogin`: ask the account menu (WEB_REMIX) and check the reply
/// has the active-account header, or an account name that isn't the "Sign in" prompt.
fn check_signed_in(session: &GoogleSession) -> Result<(), String> {
    let v = crate::ytm::account_menu_text(&session_headers(session))?;
    if v.contains("activeAccountHeaderRenderer") || (v.contains("accountName") && !v.contains("Sign in")) {
        Ok(())
    } else {
        Err(NOT_SIGNED_IN.into())
    }
}

/// The sign-in in a cookie file: only the cookies a browser would send to music.youtube.com and
/// that have not expired. None when there is no Google session among them.
fn parse_session(text: &str, now: i64) -> Option<GoogleSession> {
    let mut pairs: Vec<(String, String)> = vec![];
    for line in text.lines() {
        let line = line.strip_prefix("#HttpOnly_").unwrap_or(line);
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 7 || !matches!(f[0].trim_start_matches('.'), "youtube.com" | "music.youtube.com") {
            continue;
        }
        // 0 means "until the browser closes", not expired.
        if f[4].parse::<i64>().map(|until| until > 0 && until < now).unwrap_or(false) {
            continue;
        }
        if !pairs.iter().any(|(n, _)| n == f[5]) {
            pairs.push((f[5].to_string(), f[6].to_string()));
        }
    }
    let value = |name: &str| pairs.iter().find(|(n, v)| n == name && !v.is_empty()).map(|(_, v)| v.clone());
    let sapisid = value("SAPISID").or_else(|| value("__Secure-3PAPISID"))?;
    let cookie_header = pairs.iter().map(|(n, v)| format!("{n}={v}")).collect::<Vec<_>>().join("; ");
    Some(GoogleSession { cookie_header, sapisid })
}

/// Load a previously saved sign-in; Err when there is none or it has no Google session.
pub fn load_google() -> Result<(), String> {
    let text = std::fs::read_to_string(cookie_file()).map_err(|_| "Not signed in with Google".to_string())?;
    // (Expired entries are kept here: an old sign-in still counts as connected, so it can be renewed.)
    let session = parse_session(&text, 0);
    let found = session.is_some();
    *SESSION.lock().unwrap() = session;
    if found {
        Ok(())
    } else {
        Err(NO_SIGN_IN.into())
    }
}

pub fn google_connected() -> bool {
    SESSION.lock().unwrap().is_some()
}

pub fn disconnect_google() {
    SIGN_OUTS.fetch_add(1, Ordering::SeqCst);
    *SESSION.lock().unwrap() = None;
    // Remove the file (an empty one would make the next sign-in attempt fail).
    let _ = std::fs::remove_file(cookie_file());
}

/// Headers that make a YouTube Music request count as the signed-in account (SAPISIDHASH).
pub fn google_headers() -> Option<(String, String)> {
    SESSION.lock().unwrap().as_ref().map(session_headers)
}

fn session_headers(s: &GoogleSession) -> (String, String) {
    use sha1::Digest;
    let ts = chrono::Utc::now().timestamp();
    let origin = "https://music.youtube.com";
    let hash = sha1::Sha1::digest(format!("{ts} {} {origin}", s.sapisid).as_bytes());
    let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    (s.cookie_header.clone(), format!("SAPISIDHASH {ts}_{hex}"))
}

pub struct GoogleLibrary {
    pub liked: Vec<Track>,
    /// `liked` is the whole list, so a song missing from it really isn't liked.
    pub liked_complete: bool,
    pub playlists: Vec<Item>,
    pub albums: Vec<Item>,
    pub artists: Vec<Item>,
}

/// The signed-in account's YouTube Music library.
pub fn google_library() -> Result<GoogleLibrary, String> {
    if !google_connected() {
        return Err("Not signed in with Google".into());
    }
    // A stale sign-in gets an empty, signed-out library rather than an error: renew it and ask again.
    let result = match fetch_google_library() {
        Err(_) if refresh_google() => fetch_google_library(),
        other => other,
    };
    let session = SESSION.lock().unwrap().clone();
    let rejected = result.is_err()
        && session.map(|s| matches!(check_signed_in(&s), Err(e) if e == NOT_SIGNED_IN || e == crate::ytm::SIGN_IN_REFUSED)).unwrap_or(false);
    REJECTED.store(rejected, Ordering::SeqCst);
    result
}

fn fetch_google_library() -> Result<GoogleLibrary, String> {
    let (liked, liked_complete) = crate::ytm::playlist("VLLM").map(|p| (p.tracks, !p.cut_off)).unwrap_or_default();
    let grid = |id: &str| -> Vec<Item> { crate::ytm::category(id, None).map(|s| s.into_iter().flat_map(|x| x.items).collect()).unwrap_or_default() };
    let playlists: Vec<Item> = grid("FEmusic_liked_playlists").into_iter().filter(|i| i.kind == ItemKind::Playlist && i.id != "VLLM" && !i.id.is_empty()).collect();
    let albums: Vec<Item> = grid("FEmusic_liked_albums").into_iter().filter(|i| i.kind == ItemKind::Album).collect();
    let artists: Vec<Item> = grid("FEmusic_library_corporate_artists").into_iter().filter(|i| i.kind == ItemKind::Artist).collect();
    if liked.is_empty() && playlists.is_empty() && albums.is_empty() && artists.is_empty() {
        return Err("YouTube Music didn't return a library for this account. Check you're signed in to music.youtube.com in that browser.".into());
    }
    Ok(GoogleLibrary { liked, liked_complete, playlists, albums, artists })
}

#[cfg(test)]
mod session_tests {
    use super::parse_session;

    fn line(domain: &str, until: &str, name: &str, value: &str) -> String {
        format!("{domain}\tTRUE\t/\tTRUE\t{until}\t{name}\t{value}\n")
    }

    #[test]
    fn only_live_cookies_for_youtube_music_are_sent() {
        let text = line("accounts.youtube.com", "0", "OTHER", "x")
            + &line("notyoutube.com", "0", "BAD", "x")
            + &line(".youtube.com", "100", "OLD", "x")
            + &line("#HttpOnly_.youtube.com", "5000", "SID", "s")
            + &line(".youtube.com", "0", "SAPISID", "abc");
        let s = parse_session(&text, 1000).unwrap();
        assert_eq!(s.cookie_header, "SID=s; SAPISID=abc");
        assert_eq!(s.sapisid, "abc");
    }

    #[test]
    fn no_google_session_without_the_api_cookie() {
        assert!(parse_session(&line(".youtube.com", "0", "SID", "s"), 1000).is_none());
    }
}

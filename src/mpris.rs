//! MPRIS2 (`org.mpris.MediaPlayer2`) on Linux: lets media keys, KDE's PlasMusic Toolbar,
//! `playerctl` and anything else that talks to D-Bus control Senthym and see what's playing
//! (issue [#10](https://github.com/fabox-os/Senthym/issues/10)).
//!
//! The MPRIS object (`mpris_server::Player`) is not `Send` — it is built once and lives on one
//! dedicated background thread, which also runs the small executor that drives it; nothing about
//! it ever touches the main (UI) thread. The two threads meet over two plain channels:
//!
//! - **D-Bus → App** ([`Command`], delivered as `Msg::Mpris`): a control a person or a client sent
//!   (their media key, a widget's button) is turned straight into a message on the app's own
//!   existing channel, by the callback itself, so it is applied the same way a click in the UI
//!   would be — no extra hop through this module.
//! - **App → D-Bus** ([`Handle::update`]): the main thread calls this whenever what MPRIS clients
//!   should see has changed (a new song, play/pause, a seek, volume, shuffle, repeat); it is a
//!   cheap, non-blocking send into an async channel the background thread drains.
//!
//! Position itself needs neither channel: `mpris_server::Player::set_position` only updates a
//! plain `Cell` for the next time a client asks (per the MPRIS spec, a player must not send a
//! property-changed signal for it), so the main thread hands the latest position along with every
//! [`Update`] instead of sending it on its own.
//!
//! Linux only: the spec itself is D-Bus-specific, so every item here compiles away to nothing on
//! Windows and macOS, and `start` / `Handle::update` are the one thing the rest of the app calls,
//! unconditionally, on every platform.

/// What the app tells MPRIS clients about: the current song, playback and settings.
pub struct Update {
    pub playing: bool,
    pub position_ms: u64,
    pub shuffle: bool,
    /// This app only ever repeats the current song, never the whole queue (no "repeat all").
    pub repeat_one: bool,
    pub volume: f32,
    /// `None` when nothing is loaded.
    pub track: Option<TrackInfo>,
}

pub struct TrackInfo {
    /// Stable per-song id (the track's own library key), used to build its D-Bus object path.
    pub key: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub art_url: Option<String>,
    pub duration_ms: u64,
}

/// A control a person or an MPRIS client (media keys, a desktop widget) asked for.
#[derive(Debug, Clone)]
pub enum Command {
    PlayPause,
    Play,
    Pause,
    Stop,
    Next,
    Previous,
    /// Seek by this many milliseconds, forwards or back, from the playing position.
    SeekBy(i64),
    /// Jump to this position (ms), only if `track_key` still names the playing song (a client
    /// may be acting on a track that has since changed; the MPRIS spec says to ignore it then).
    SetPosition { track_key: String, position_ms: u64 },
    SetVolume(f32),
    SetShuffle(bool),
    /// Repeat the current song (`true`), or not (`false`) — this app has no "repeat all".
    SetRepeatOne(bool),
    /// Bring the window to the front (a client's "show player" action).
    Raise,
}

/// A valid D-Bus object path segment: letters, digits and underscores only. Lossy (several keys
/// can fold to the same sanitised form), so only ever used to check "is this still that song",
/// never to recover the original key.
pub fn sanitize_key(s: &str) -> String {
    let out: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    if out.is_empty() {
        "_".into()
    } else {
        out
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::{sanitize_key, Command, TrackInfo, Update};
    use mpris_server::{LoopStatus, Metadata, PlaybackStatus, Player, Time, TrackId};
    use std::sync::mpsc::Sender;

    /// A handle the main thread keeps: send it an [`Update`] whenever something MPRIS clients
    /// should see has changed.
    pub struct Handle {
        updates: async_channel::Sender<Update>,
    }

    impl Handle {
        pub fn update(&self, u: Update) {
            let _ = self.updates.try_send(u);
        }
    }

    fn track_id(key: &str) -> TrackId {
        TrackId::try_from(format!("/io/github/fabox_os/Senthym/track/{}", sanitize_key(key))).unwrap_or(TrackId::NO_TRACK)
    }

    fn metadata(t: &TrackInfo) -> Metadata {
        let mut b = Metadata::builder().trackid(track_id(&t.key)).length(Time::from_millis(t.duration_ms as i64)).title(t.title.clone()).artist([t.artist.clone()]);
        if !t.album.is_empty() {
            b = b.album(t.album.clone());
        }
        if let Some(url) = &t.art_url {
            b = b.art_url(url.clone());
        }
        b.build()
    }

    /// Starts the D-Bus service on its own thread and returns a handle to it. Every control a
    /// client sends is turned into `to_msg(Command)` and placed on `tx` — the app's own existing
    /// message channel — right there in the callback; applying it then happens the same way the
    /// app applies anything else that arrives on that channel.
    pub fn start<M, F>(tx: Sender<M>, to_msg: F) -> Option<Handle>
    where
        M: Send + 'static,
        F: Fn(Command) -> M + Send + Clone + 'static,
    {
        let (updates_tx, updates_rx) = async_channel::unbounded::<Update>();
        std::thread::Builder::new().name("mpris".into()).spawn(move || run(tx, to_msg, updates_rx)).ok()?;
        Some(Handle { updates: updates_tx })
    }

    fn run<M, F>(tx: Sender<M>, to_msg: F, updates: async_channel::Receiver<Update>)
    where
        M: Send + 'static,
        F: Fn(Command) -> M + Send + Clone + 'static,
    {
        // `Player` is `!Send`: everything that touches it, the channel receiver above included,
        // stays on this one thread, driven by a small local executor (`async-executor`, already
        // in the dependency tree via zbus's own default runtime).
        let local = async_executor::LocalExecutor::new();
        let result: mpris_server::zbus::Result<()> = futures_lite::future::block_on(local.run(async {
            let player = Player::builder("senthym")
                .identity("Senthym")
                .desktop_entry("io.github.fabox_os.Senthym")
                .can_quit(false)
                .can_raise(true)
                .can_set_fullscreen(false)
                .has_track_list(false)
                .can_go_next(true)
                .can_go_previous(true)
                .can_play(true)
                .can_pause(true)
                .can_seek(true)
                .can_control(true)
                .playback_status(PlaybackStatus::Stopped)
                .build()
                .await?;
            // One sender per callback, each wrapping the app's own channel via `to_msg`.
            macro_rules! wire {
                ($connect:ident, $cmd:expr) => {{
                    let (tx, to_msg) = (tx.clone(), to_msg.clone());
                    player.$connect(move |_p| {
                        let _ = tx.send(to_msg($cmd));
                    });
                }};
            }
            wire!(connect_play_pause, Command::PlayPause);
            wire!(connect_play, Command::Play);
            wire!(connect_pause, Command::Pause);
            wire!(connect_stop, Command::Stop);
            wire!(connect_next, Command::Next);
            wire!(connect_previous, Command::Previous);
            wire!(connect_raise, Command::Raise);
            {
                let (tx, to_msg) = (tx.clone(), to_msg.clone());
                player.connect_seek(move |_p, t| {
                    let _ = tx.send(to_msg(Command::SeekBy(t.as_millis())));
                });
            }
            {
                let (tx, to_msg) = (tx.clone(), to_msg.clone());
                player.connect_set_position(move |_p, id, t| {
                    // `TrackId` is only an object path; recover the (sanitised) key we embedded in
                    // it so the app can check it is still the song that's playing before it seeks.
                    let track_key = id.to_string().rsplit('/').next().unwrap_or("").to_string();
                    let _ = tx.send(to_msg(Command::SetPosition { track_key, position_ms: t.as_millis().max(0) as u64 }));
                });
            }
            {
                let (tx, to_msg) = (tx.clone(), to_msg.clone());
                player.connect_set_volume(move |_p, v| {
                    let _ = tx.send(to_msg(Command::SetVolume(v as f32)));
                });
            }
            {
                let (tx, to_msg) = (tx.clone(), to_msg.clone());
                player.connect_set_shuffle(move |_p, on| {
                    let _ = tx.send(to_msg(Command::SetShuffle(on)));
                });
            }
            {
                let (tx, to_msg) = (tx.clone(), to_msg.clone());
                player.connect_set_loop_status(move |_p, s| {
                    let _ = tx.send(to_msg(Command::SetRepeatOne(s == LoopStatus::Track)));
                });
            }
            local.spawn(player.run()).detach();
            while let Ok(u) = updates.recv().await {
                apply_update(&player, u).await;
            }
            Ok(())
        }));
        if let Err(e) = result {
            eprintln!("[senthym] MPRIS: couldn't start the D-Bus player ({e}); media keys and desktop widgets won't see Senthym");
        }
    }

    async fn apply_update(player: &Player, u: Update) {
        player.set_position(Time::from_millis(u.position_ms as i64));
        let status = if u.track.is_none() {
            PlaybackStatus::Stopped
        } else if u.playing {
            PlaybackStatus::Playing
        } else {
            PlaybackStatus::Paused
        };
        // Each of these is a real D-Bus round trip (unlike `set_position` above); none should
        // realistically fail once the connection is up, but a dropped bus mid-session shouldn't
        // be silent either, so the first failure of a batch is logged once, not per property.
        let results = [
            player.set_playback_status(status).await,
            player.set_shuffle(u.shuffle).await,
            player.set_loop_status(if u.repeat_one { LoopStatus::Track } else { LoopStatus::None }).await,
            player.set_volume(u.volume as f64).await,
            player.set_metadata(u.track.as_ref().map(metadata).unwrap_or_default()).await,
        ];
        if let Some(Err(e)) = results.into_iter().find(|r| r.is_err()) {
            eprintln!("[senthym] MPRIS: couldn't update what clients see ({e})");
        }
    }
}

#[cfg(target_os = "linux")]
pub use linux::{start, Handle};

/// Everywhere but Linux: the spec is D-Bus-specific, so there is nothing to start, and every
/// `Handle` call is a no-op — the app's own calls need no `#[cfg]` of their own either way.
#[cfg(not(target_os = "linux"))]
mod stub {
    use super::{Command, Update};
    use std::sync::mpsc::Sender;

    pub struct Handle;

    impl Handle {
        pub fn update(&self, _u: Update) {}
    }

    pub fn start<M, F>(_tx: Sender<M>, _to_msg: F) -> Option<Handle>
    where
        M: Send + 'static,
        F: Fn(Command) -> M + Send + Clone + 'static,
    {
        None
    }
}

#[cfg(not(target_os = "linux"))]
pub use stub::{start, Handle};

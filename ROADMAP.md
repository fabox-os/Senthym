# Senthym — Roadmap

**Your Music. Your Freedom.**

Senthym is a Linux desktop music player written in Rust with eframe/egui. It streams
YouTube Music, plays local files, shows synced lyrics and music videos, and follows the look and feel of the
Spotify desktop app.

> Naming: the product, crate, binary (`senthym`), window title, app id and data folder
> (`~/.local/share/senthym`) are all **Senthym**. The folders of the earlier name are moved over on the first start.

**Version 1.1.8** (2026-12-21). 1.1.7 came out on 2026-12-10, 1.1.5 and 1.1.6 on 2026-11-24, 1.1.1 to 1.1.4 on 2026-11-11, 1.1 on 2026-11-10 and 1.0 was the first release (2026-11-08). Everything is listed in the changelog.

Legend: ✅ done · 🔧 in progress · ⬜ planned

---

## 1. Interface (Spotify-style)

- ✅ Home, search, library, artist, album, playlist and now-playing screens rebuilt after the Spotify desktop UI
- ✅ Top bar: history arrows, Home, pill search box, Browse button, account
- ✅ Search dropdown: recent searches with covers, artist / song matches, keyboard navigation, suggestions
- ✅ Picking an artist in the dropdown opens the artist page
- ✅ Recent searches saved and shown with the item's cover
- ✅ Search shows each song once (the same song from YouTube Music and SoundCloud is merged; other versions stay)
- ✅ Browse all: genre and mood tiles with covers behind them
- ✅ Library rail (collapsed) and full library grid, "+ Create" menu, expand button, filters and search
- ✅ Followed artists and saved albums / playlists listed right after your own playlists (before synced lists)
- ✅ Your own playlists listed first, newest first; playlist cover and "Edit details" dialog (name, description, cover)
- ✅ Playlist rows: grey only on hover, no double highlight; "⋯" menu per song
- ✅ Hide a song in a playlist (greyed, skipped by playback, Undo)
- ✅ Equalizer bars and highlight for the playing song and the playing playlist in the rail
- ✅ Round "+" (add to Liked) with green check, sized for the player bar and for song rows
- ✅ Now-playing panel on the right: cover or video, related music videos with arrows, "In this video", About the artist, Credits
- ✅ Follow / Following button for every artist in Credits
- ✅ Artist page: face-cropped banner, "⋯" menu (Unfollow, Don't play this artist, Go to artist radio, Report, Share → Copy link / Embed)
- ✅ Lyrics button toggles back to the previous page
- ✅ Removed: sleep timer, arrow next to volume, library icon in the top right, "Ctrl L" hint in the search box
- ✅ Right-to-left scripts (Arabic) reshaped into their joined letterforms and put in correct reading order before drawing — egui 0.28 does neither on its own; titles, names, descriptions and lyrics all go through it (`src/shaping.rs`, issue [#8](https://github.com/fabox-os/Senthym/issues/8))
- ⬜ Revisit once egui's own bidi support lands (upstream tracking: emilk/egui#2517) — may let the interim reshaping/reordering step be simplified or dropped

## 2. Playback speed

- ✅ Fast path: direct address from yt-dlp + parallel ranged downloads
- ✅ Plain request first, signed-in route (cookies + JS runtime) only as a fallback; the two best routes are raced
- ✅ Prefetch: hover, visible rows, next two songs, top search results; queue capped, paused while a song loads
- ✅ Searches and playlists open instantly with a loading shell and prefetch
- ✅ A song that can't be fetched plays from another source at once (SoundCloud, another YouTube Music upload) instead of being skipped
- ✅ Audio version preferred over clips and VEVO uploads
- ⬜ Keep a short list of recent yt-dlp failures to skip bad routes faster

## 2b. Autoplay and taste

- ✅ Autoplay blends the radios of the last few songs chosen (not just the one playing), newest choice weighing most, so it follows the person's taste the way Spotify's does
- ✅ A style switch swings the blend within a couple of songs instead of staying locked to the first song of the session
- ✅ Skipping an autoplay song early (under 45 s) puts that artist's songs aside for 45 minutes; choosing it again (even from the queue) brings it straight back
- ✅ Several autoplay songs skipped in a row drops what autoplay queued ahead and blends again from the person's latest choice
- ✅ Taste (the last few choices) is saved and picked up again on the next run
- ✅ Developer check: `--debug-taste "song one|song two|..."` prints the blended autoplay for a given taste (`src/taste.rs`, unit tests included)

## 3. Music video

- ✅ Video-first playback with "Switch to audio" / "Switch to video"
- ✅ Official videos only (never lyric, audio, cover, karaoke or visualizer uploads), maximum 1080p
- ✅ Real upload title check (oEmbed) so official videos listed under a bare title are found
- ✅ Performance films (Acoustic Version, Live, Sessions) stand in when the song has no studio video; remixes and other cuts never match
- ✅ Every video pick verified against the song: artist named in the video's artist line, upload title or channel name, and the song's title present — a wrong artist's video can never show (unit tests in `ytm.rs`)
- ✅ Videos on the artist's own channel (UGC) found and shown, not only label (OMV) videos; a video played from search always shows its own picture
- ✅ A Spotify library song is checked for a video too, against its YouTube Music match, the same verified way as a YouTube song — not only songs played directly from YouTube Music
- ✅ A different spelling of the same artist or title (VÆB / VAEB, a colon instead of a dash) still counts as a match; the artist and title are still both confirmed either way
- ✅ A video the person picked themselves (search, a related video, a playlist row) always shows that exact video; it is no longer re-run through the "is this official" check meant for deciding whether to attach a video automatically to a plain song
- ✅ A song's audio never waits for its video: the video is looked up fully in the background and only attaches its picture once found, so a song starts exactly as fast with the video setting on or off
- ✅ Adaptive quality, quality menu (Auto, 1080p … 240p), seamless quality switching
- ✅ Near-instant quality changes (all quality addresses from one lookup; the picture starts from the right piece of the file)
- ✅ Quality changes always land (the new picture takes over with its first frame); seeks and a hidden window no longer lower the quality
- ✅ Mini player, fullscreen, expanded Now-playing view
- ✅ Cover shown while the picture loads; no leftover frame from the previous song
- ✅ Lyrics offset for video audio
- ✅ No volume riding in the video version: the volume leveller was removed and the song keeps its own audio under the picture
- ✅ "Related music videos" over the picture; black bars in clips cropped; quality starts on Auto
- ⬜ The video's own, separately-mixed sound (gain-matched, `audio::engine::set_path_gain`) swapped in once found, without delaying the song's start — dropped for now so the video lookup never blocks playback; the song plays its own audio throughout in the meantime
- ⬜ Optional: studio sound under the picture when the video is the same cut as the song
- ⬜ Remember the quality choice per song

## 4. Accounts and library

- ✅ YouTube / Google sign-in through the app (fresh cookie file, removed on sign-out)
- ✅ Synced YouTube Music library (liked, playlists, albums, artists)
- ✅ Follow, like and save work signed in and signed out
- ✅ Liked songs follow the YouTube Music account: one "Liked Songs" list (this computer + the account), hearts are sent to the account, and a new computer gets them after signing in
- ✅ Playback goes on while the window is minimized: a background heartbeat notices the end of a song and starts the next one without a redraw (and Windows is asked not to slow the minimized app down)
- ✅ A playlist you just made sits right after the fixed entries and opens at once; saving the library retries when Windows has the file busy
- ✅ A YouTube song with no cover uses its video's picture instead of a letter
- ✅ Deezer is no longer a source (old libraries that hold Deezer songs still load and play)
- ✅ Song menus (the "⋯" button and right-click) are compact and Spotify-like: small text, tight rows, soft square highlight, no round button behind the dots
- ✅ Same look on every system: Noto Sans and DejaVu Sans come with the program, system fonts are used for Chinese / Japanese / Korean and 【 】 marks; the "⋯" and search arrows are drawn as shapes
- ✅ The streaming engine is set up when Senthym starts and on demand (Connect account, SoundCloud search), so a fresh install works at once; clear message if it can't download or, on Windows, won't start (Visual C++ Redistributable)
- ✅ Browser sign-in on Windows, macOS and Linux: installed browsers detected, the default one pre-selected, the list opens on the welcome window, clear help when a browser keeps its sign-in locked
- ⬜ Optional: push follows to the YouTube account (needs Google account permissions)
- ⬜ Spotify library: keep as optional

## 4b. Your own server (Subsonic / Ampache)

- ✅ Connect a Subsonic or Ampache-compatible server (Navidrome, Airsonic, Nextcloud Music...) in Settings → Accounts, token-authenticated (the password is never sent again once saved) — issue [#6](https://github.com/fabox-os/Senthym/issues/6), `src/subsonic.rs`
- ✅ Its songs are found in search, merged with the same song found on YouTube Music or SoundCloud (no duplicate rows), and play straight from the server
- ✅ Artist and album browsing (`getArtists`, `getArtist`, `getAlbum`) — implemented and checked against a real server, but has no page of its own in the app yet
- ✅ Verified against a real local server (Navidrome) while this was built: connecting, searching, streaming and browsing were all called for real and checked against what the server actually returned, not only read from the API spec
- ⬜ A dedicated "Your server" library page (artists → albums → songs), using the already-working browse functions, alongside Local files and Downloads in the sidebar
- ⬜ Playlists stored on the server

## 5. Security and stability

- ✅ Rename to Senthym with automatic move of the saved library, cookies, covers and cache

- ✅ yt-dlp updates verified with SHA-256 checksums; temp file cleanup
- ✅ ffmpeg only reads https addresses with a protocol whitelist; picture size capped at 1920x1080
- ✅ Picture memory capped (count and about 450 MB)
- ✅ Panic log in `~/.local/share/senthym/crash.log`
- ✅ Space toggles play once (no double toggle with a focused button)
- ⬜ Find and fix the silent crash reported on 2026-11-07 (no trace yet; crash log will show panics)
- ⬜ Reduce per-frame video texture cost at 1080p

## 5b. Desktop integration

**Linux**
- ✅ MPRIS2 (`org.mpris.MediaPlayer2`): media keys, KDE's PlasMusic Toolbar, `playerctl` and any other D-Bus client can see what's playing and control it (play/pause, next/previous, seek, volume, shuffle, repeat-one, raise) — issue [#10](https://github.com/fabox-os/Senthym/issues/10), `src/mpris.rs`; verified live over a real D-Bus session, not only by its unit-level logic
- ⬜ A `Seeked` D-Bus signal on an explicit jump, so clients that show a live position resync immediately instead of waiting for their own next poll (position itself is already correct either way — MPRIS clients poll `Position`, which is always fresh)
- ⬜ A `TrackList` interface, if a client ever wants to show the queue rather than only the current song

**Windows**
- ✅ SMTC (`SystemMediaTransportControls`): the media flyout, hardware media keys and third-party "notch" widgets (Nock) can see what's playing and control it (play/pause, next/previous, seek, the flyout's own seek bar) — issue [#9](https://github.com/fabox-os/Senthym/issues/9), `src/smtc.rs`
- ⬜ Confirmed on a real Windows machine: this project's build and test environment is Linux-only, so this was checked by a full cross-compile and link for a Windows target (`x86_64-pc-windows-gnu`) against the real `souvlaki`/`windows-rs` bindings, never by watching the actual flyout or a widget like Nock pick it up — that check is still owed
- ⬜ macOS: `MPNowPlayingInfoCenter` (also via `souvlaki`), the same idea once there's a way to check it

## 6. Packaging

- ✅ Linux: .deb, .rpm, AppImage, Flatpak
- ✅ Windows: single .exe (fetches ffmpeg on first start)
- ✅ macOS: universal .dmg (Apple silicon + Intel)
- ⬜ Apple notarization, Windows code signing
- ✅ Linux ARM64 packages (.deb, .rpm, AppImage, Flatpak) next to x86_64
- ✅ Update check and one-click update from GitHub releases (Settings and a notice card), keeping the library and sign-in
- ✅ How a copy was installed is detected in layers, not from one clue alone: a package manager is asked directly by name when the folder a copy runs from doesn't say, and an AppImage is also recognised by the mount path it always runs from, not only an environment variable a launcher can drop — real installs that used to fall through to "no package, open the releases page" are now correctly matched (`src/update.rs`); when none of them can pin down exactly how Senthym got here, the plain AppImage is still offered rather than nothing
- ✅ The Flatpak build now has the one permission (`--talk-name=org.freedesktop.Flatpak`) its self-update needs to run `flatpak install` on the host through `flatpak-spawn --host` at all — without it the call was always refused
- ✅ In-app update tried on real Windows and Linux machines
- ⬜ Test the macOS update step, and the hardened Linux detection above, on real installs of each kind (verified here against the real GitHub release's checksums and sizes, and a real local dpkg query, but not by actually installing Senthym as a .deb/.rpm/Flatpak/AppImage on a machine and updating it)
- ⬜ Try the new browser detection, sign-in and first-run engine setup on a real macOS machine (Windows 10 is tested)

## Next

1. ⬜ Test and polish the macOS build
2. ⬜ Per-song video quality memory
3. ⬜ Follow sync to the YouTube account
4. ⬜ Crash investigation and long-run performance tests
5. ⬜ Faster fallback (remember sources that failed, try the next one sooner)

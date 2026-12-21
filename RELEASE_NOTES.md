# Senthym 1.1.8

**Your Music. Your Freedom.** Connect your own Subsonic/Ampache server, control playback from Windows' media flyout and Linux's media keys/KDE widget, fixed Arabic text, and a real fix for updates that used to just open a web page.

## Packages
Linux (x86_64 and ARM64): `.deb`, `.rpm`, AppImage, Flatpak · Windows: `.exe` · macOS: universal `.dmg`

## Added
✨ Your own Subsonic or Ampache-compatible server (Navidrome, Airsonic, Nextcloud Music...) as a music source: connect it in Settings → Accounts, and its songs show up in search, play from the server, and merge with the same song found elsewhere
✨ Windows: media flyout, hardware media keys and "notch" widgets like Nock can now see what's playing and control it (SMTC)
✨ Linux: Senthym now registers as an MPRIS2 player, so media keys, KDE's PlasMusic Toolbar and `playerctl` can see what's playing and control it

## Fixed
🛠️ Checking for updates could open the GitHub releases page instead of downloading and installing the update, even on a properly installed copy. Detection of how Senthym was installed is now more thorough, and when it still can't tell, it offers the AppImage (installs nothing, runs anywhere) instead of just a link. Also fixed: the Flatpak build was missing the permission its self-update needs to run at all.
🛠️ Arabic (and other right-to-left scripts) rendered with disconnected letters and in the wrong reading direction, across titles, names, descriptions and lyrics

## Known limitations
❌ The macOS app is not notarized (first launch: right-click, Open), and its in-app update has not been tried on a real install yet
❌ Chrome, Edge and Brave on Windows may refuse to share their sign-in with other programs; Firefox is the reliable choice there
❌ Only the first 500 liked songs of your account are loaded
❌ Only YouTube Music songs can be liked on the account; local and Spotify songs stay on that computer
❌ The hardened update detection and the Flatpak self-update permission are checked against the real GitHub release and a real local package manager query, but not by actually installing Senthym as a .deb/.rpm/Flatpak/AppImage on a machine and updating it
❌ Subsonic/Ampache artist and album browsing beyond search works but isn't yet reachable from its own page in the app
❌ Windows SMTC support is cross-compile-checked but not run-checked on an actual Windows machine

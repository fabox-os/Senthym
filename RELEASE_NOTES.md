# Senthym 1.1.7

**Your Music. Your Freedom.** Full screen shows the video again, and YouTube Music likes no longer fail when your sign-in goes stale.

## Packages
Linux (x86_64 and ARM64): `.deb`, `.rpm`, AppImage, Flatpak · Windows: `.exe` · macOS: universal `.dmg`

## Fixed
🛠️ Full screen showed a black screen instead of the music video
🛠️ Liking a song could fail with "error 401": the sign-in is now renewed from your browser automatically, with a Reconnect button in Settings if that isn't possible
🛠️ Likes that can't be sent are kept and sent later instead of being lost
🛠️ A sync can no longer remove likes from this computer when your account's list didn't arrive whole
🛠️ Long messages are readable again

## Known limitations
❌ The macOS app is not notarized (first launch: right-click, Open), and its in-app update has not been tried on a real install yet
❌ Chrome, Edge and Brave on Windows may refuse to share their sign-in with other programs; Firefox is the reliable choice there
❌ Only the first 500 liked songs of your account are loaded
❌ Only YouTube Music songs can be liked on the account; local and Spotify songs stay on that computer

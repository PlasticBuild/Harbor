# Harbor Cast TV 0.2.0

[Windows host](https://github.com/PlasticBuild/Harbor-DNS/releases/download/cast-v0.2.0/Harbor-Cast-Windows-0.2.0.zip) · [Roku channel](https://github.com/PlasticBuild/Harbor-DNS/releases/download/cast-v0.2.0/Harbor-Cast-Roku-0.2.0.zip) · [Previous desktop sharing build](https://github.com/PlasticBuild/Harbor-DNS/releases/tag/cast-v0.1.0)

This preview uses a separate Brave profile on Windows 11 x64 and a full-screen Roku launcher with 16 services. After pairing, opening the channel reconnects and starts a background browser. Regular desktop windows, keyboard, mouse and system audio stay out of the stream. Audio from the TV browser can also be audible on the PC. The PC must stay awake, signed in and connected to your trusted home network.

**Limits**  Some providers reject headless browsers, require an additional sign-in or show a black screen for protected video. This app cannot guarantee playback, bypass DRM or remove commercials. Browser pop-ups, new tabs, password prompts and text input may require the PC. The TV session is a single browser tab. A site can expire its login.

## One-time setup

1. Install Brave Browser or Brave Origin. Extract the Windows ZIP to a permanent writable NTFS folder. Close any older Cast host. Run **1-Sign-in.cmd**. In the separate Brave window, use the account shortcuts and sign in directly on the websites you use. Close all of those TV profile windows when done. Keep your everyday browser open if you like.
2. Run **2-Start.cmd**. Allow the first-run FFmpeg download if needed. This fetches Gyan's [Windows essentials ZIP](https://github.com/GyanD/codexffmpeg/releases/tag/9.1) and verifies its pinned SHA-256 before extracting ffmpeg.exe. You can also provide your own compatible ffmpeg.exe beside HarborCast.exe. Note the private PC IPv4 address and eight-digit pairing code.
3. Use the [Roku developer installer](https://developer.roku.com/dev/docs/developer-setup) to upload the Roku ZIP intact. Installing replaces the current sideloaded channel. Both halves must use version 0.2.0. Open Harbor Cast, press OK and enter the address and code. Pair within five minutes. The host requests minimization when paired.
4. Run **3-Enable-startup.cmd** and confirm to have the host start minimized at Windows sign-in. Keep the extracted folder in place. To disable startup, open shell:startup from Windows Run and remove the Harbor Cast TV shortcut.

## Use your remote

Open Harbor Cast. Pick a service with the arrows and OK. It opens in full-screen preview. This is a lower-latency silent view for navigation. Press Star after a few seconds for 720p HLS with audio. Live playback lags several seconds, so switch to preview for precise control.

| Button | Function |
| --- | --- |
| Arrows and OK | Navigate the launcher, then send arrows and Enter |
| Replay | Switch between keys and pointer mode |
| Arrows and OK in pointer mode | Move the green square and click at its center |
| Fast forward / rewind | Tab / Escape |
| Play/pause | Space, depending on the page |
| Star | Switch preview and live video |
| Back | Return to services, then disconnect |

## Connection and privacy

- Use a trusted private LAN only. TCP 8796 carries unencrypted local HTTP including the first pairing, session URLs, video and controls. Never forward the port to the internet. Anyone with the paired Roku can use the signed-in TV accounts. Do not type passwords through the channel.
- The host saves pairing data and the dedicated TVBrowser profile under LocalAppData/HarborCast. The channel remembers the host address and a random key in its registry. Reconnect uses a one-time HMAC-SHA256 challenge. The browser control endpoint is local to Windows. FFmpeg writes a rolling set of segments in a temporary folder and normal shutdown removes that folder. Forced shutdown can leave temporary files.
- The host stays available after Back. F9 closes the host. Close it before using **1-Sign-in.cmd** again. Use **Forget-Roku.cmd** to revoke the pairing without clearing the browser profile. Restart the host and use Replay on the pairing screen to enter a fresh code.
- If the PC address changed, press Star on the pairing screen to update it. A DHCP reservation helps keep it stable. To specify an adapter, run HarborCast.exe followed by its private IPv4 address. Guest Wi-Fi, client isolation, VPN routing and Windows Firewall can prevent pairing. Allow access only on your trusted Private network.
- A lost connection times out after about 18 seconds. A failed browser launch may mean a TV sign-in window is still open. Close that window and press OK to retry.

## Development and testing

Build with cargo build --release --locked and cargo test --release --locked on Windows. Copy the resulting harbor-cast.exe as HarborCast.exe next to Accounts.html and the CMD files. From roku, validate with BrighterScript 0.73.10 and run brs 0.45.0 with components/Controls.brs and ../ControlsTest.brs. ZIP manifest, components and source at the archive root.

PowerShell 7 smoke.ps1 takes a directory with HarborCast.exe, ffmpeg.exe and ffprobe.exe. It uses loopback, a temporary Brave profile, a local sample page and a quiet test tone. It checks pairing, challenge reuse rejection, reconnect, browser clicks and keys, preview and HLS output. Physical Roku UI, Windows startup after reboot, real account sessions and commercial streaming playback require device testing.

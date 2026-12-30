# Harbor for Windows and Roku

Use your Roku remote to browse streaming websites in a dedicated background Brave process running on your Windows PC. Harbor Cast shows that browser on your TV and sends your remote input back to the PC. Your regular desktop stays out of the stream.

**[Download Harbor for Windows 11 x64](https://github.com/PlasticBuild/Harbor-DNS/releases/download/v0.6.10/Harbor.exe)** · [Release notes and SHA-256](https://github.com/PlasticBuild/Harbor-DNS/releases/tag/v0.6.10) · [TV setup and remote guide](TV-GUIDE.md)

> **Stable 0.6.10** includes Harbor Cast 0.4.3. Local browser streaming and simulated Roku installation have been tested. Physical Roku playback and commercial streaming accounts are unverified. A service may reject sign-in, show black video or play ads. Harbor does not bypass DRM or remove ads embedded in video.

> **Updating Roku** — Leave the paired Roku on Home with Developer Mode enabled. Harbor checks for channel updates when the TV host starts and every 15 minutes while paired and idle. For a manual update choose **Roku TV → Find Roku / install or update**.

Scan the QR code on the service screen and enter the TV code to use the phone trackpad and keyboard. If your phone cannot verify the local certificate, use the Roku remote or **Roku TV → Open TV view** on the PC. Live playback targets 720p at 30 fps. In a signed-out emulator test, SponsorBlock skipped a marked segment but YouTube playback stopped near the first minute. A pre-roll ad also appeared. Signed-in playback remains unverified.

## Get the TV running

You need a Windows PC that stays awake and signed in, a Roku with Developer Mode enabled, and a trusted home network. Ethernet and Wi-Fi can share the same router. Leave your Roku on its usual Wi-Fi. The TV feature works without changing DNS or turning on a hotspot.

1. **On the Roku**, [enable Developer Mode](https://developer.roku.com/dev/docs/developer-setup) and set a developer password. Roku has one developer app slot. Installing Harbor replaces its current sideload.
2. **On Windows**, save Harbor.exe in a permanent folder you can write to. Open it as a standard user and choose **Roku TV → Set up / start TV**. Harbor prepares the encoder and a browser, then searches for Roku devices.
3. **Choose the Roku** by serial number, enter its developer password and confirm installation. Leave automatic channel updates checked. If discovery misses it, enter its IP from **Settings → Network → About**.
4. **On the TV**, open Harbor Cast, confirm the PC address and enter the pairing code shown in Harbor. Choose **Roku TV → Start Harbor at Windows sign-in** on the PC to keep the host available in the tray.

The PC creates the channel package with its own public certificate. There is no separate Roku download. For device changes, timeouts and manual installation, see the [pairing guide](TV-GUIDE.md).

## Sign in ahead of time

In the desktop app choose **Sign in to streaming services**, select a service and sign in directly on the service’s website in an app-style popup. Harbor downloads a dedicated Brave runtime on first use. No separate browser installation is required. Close the popup and verification windows to resume TV access. The TV browser reuses that profile while the service keeps you signed in. See [desktop and remote sign-in](TV-GUIDE.md#3-sign-in-on-the-pc-or-tv).

## Optional TV extensions

Select **TV extensions** on the Windows dashboard. Choose Dark Reader for dark web pages or SponsorBlock for community-marked YouTube sponsor segments. Both are off by default. Confirm each download, then disconnect and reconnect Harbor Cast. Select a checked item to turn it off.

Choose **TV extensions → Add to Harbor… Chrome Web Store** to browse more. Review permissions on the store page before adding anything. The store may say **Add to Brave** or **Add to Chrome**. Install only trusted extensions because they can access signed-in pages. Use **Manage store extensions** to remove them. Close all TV profile windows to resume the Roku host. Avoid duplicate installations of the two built-in options. Some extensions require a visible toolbar and cannot be used with the remote.

Harbor verifies pinned [Dark Reader](https://github.com/darkreader/darkreader/releases/tag/v4.9.138) and [SponsorBlock](https://github.com/ajayyy/SponsorBlock/releases/tag/6.1.7) packages. Dark Reader can read and modify all sites in the TV session. SponsorBlock contacts its segment service for YouTube. Extensions run only during TV browsing and playback. The desktop sign-in popup starts with extensions disabled. They do not remove platform-inserted ads.

## Using the remote

Choose from 16 website shortcuts, including Hulu, Netflix, Disney+, Prime Video and YouTube. These open websites on the PC. Your existing Roku app logins stay separate. Brave keeps a dedicated TV profile, so a website can keep you signed in between sessions.

| To do this | Press |
| --- | --- |
| Move and select | Arrows and **OK** |
| Switch to a pointer | **Replay** |
| Type or enlarge a sign-in QR code offered by the site | **Rewind** |
| Switch between silent preview and video with sound | **Star** |
| Leave fullscreen, go back through pages, then return to services and disconnect | **Back** |

Anyone controlling the paired Roku can use sites signed in to that browser profile. Pair only on a trusted network. See [controls, sign-in and privacy](TV-GUIDE.md#4-remote-controls).

## Automatic updates

**Upgrading?** Harbor 0.6.2 preview receives the stable build automatically. The 0.5.0 DNS updater installs it on exit. For a manual upgrade, quit Harbor from the tray and replace Harbor.exe in the same folder to preserve startup settings.

| Component | What happens automatically |
| --- | --- |
| Windows | Harbor checks GitHub at startup and every 12 hours for a newer signed stable release. It verifies the release signature and executable hash, waits for an idle TV host, then restarts in the tray. |
| Roku | The updated host checks the selected Roku at startup and every 15 minutes while paired and idle. It installs a newer bundled channel only over an older Harbor Cast. |
| AdGuard DNS rules | When enabled, the filter uses a separate cache. Harbor checks freshness hourly and refreshes rules after six hours. |

Use **More → Check for updates** to check now and reopen **More** for status. Run Harbor without administrator privileges. Manual DNS sessions defer restart until stopped. Automatic hotspot users may briefly lose connectivity during restart. Quitting explicitly leaves Harbor closed. A backup of the old executable remains beside it. Release signatures are separate from Windows publisher signing, so Windows may show an unknown publisher warning.

## Optional DNS filtering

Harbor began as a Rust DNS filter. The dashboard still supports PC-only filtering, Windows Mobile Hotspot and an existing LAN, plus nine DNS presets, block counters and estimated savings. DNS can block separate ad or tracker domains. It cannot distinguish an ad from a program served through the same domain.

[DNS setup, firewall and recovery](DNS-GUIDE.md) · [Previous DNS-only release](https://github.com/PlasticBuild/Harbor-DNS/releases/tag/v0.5.0)

## Source and testing

- [Windows app](src/) contains the Rust dashboard, tray, DNS and hotspot controls, plus embedded Windows PowerShell helpers.
- [TV host](cast/README.md) covers the browser, capture, encoding and local streaming tests. [Harbor Cast](cast/roku/) is the BrightScript channel.
- [Release process](tools/README.md) covers signing, update selection and restart tests.
- [Earlier standalone Roku reader](harbor-rsg/README.md) is a separate experiment. [Release history](https://github.com/PlasticBuild/Harbor-DNS/releases) preserves older builds.

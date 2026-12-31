# Harbor TV on Roku

**Local test build for Windows 11 x64.** Extract the ZIP to a writable folder and keep Harbor.exe and Harbor.update together.

If Harbor Cast is missing, open **Roku TV → Find Roku / install or update** on the PC and select **Install Harbor**. Automatic channel updates only upgrade an existing Harbor Cast installation.

Harbor 0.6.12 combines the Windows DNS app and a background Brave browser for Roku. Open **Roku TV** in Harbor to set up the channel. The PC does the processing and must stay powered on, awake, signed in and connected to the same home network. No DNS changes, hotspot or separate Cast launcher are required.

A local Brave test page worked with remote typing, QR enlargement and streaming. Physical Roku installation and commercial streaming accounts have not been tested. Some services reject background browsers or show black video. Harbor does not remove in-stream ads or bypass protected playback.

## 1. Set up the PC once

1. Save Harbor.exe in a permanent writable folder. Exit older Harbor and Harbor Cast hosts. If you use Harbor DNS, restore any network settings that depend on the old host before retiring it. Stop the previous standalone Cast startup shortcut if you enabled it.
2. Run Harbor normally as a standard Windows user. Choose **Roku TV → Set up / start TV**. Review the setup message and choose OK. Windows may show an unknown publisher warning.
3. Harbor prepares FFmpeg (about 119 MB) and its own Brave runtime (about 264 MB). It checks the downloads against pinned SHA-256 values before extraction. No manual component install is necessary. Check **Roku TV → TV status and pairing code** for progress.
4. The installer opens and searches the local network. To reopen it later, select **Roku TV → Find Roku / install or update**.
5. For hands-free startup, check **Roku TV → Start Harbor at Windows sign-in**. Close the dashboard to keep Harbor in the tray. Quitting Harbor stops the TV host. The TV setting is remembered separately from DNS filtering.

## 2. Install and pair the Roku

1. Connect Roku and Windows to the same trusted home LAN. Follow [Roku’s Developer Mode setup](https://developer.roku.com/dev/docs/developer-setup), set a unique developer password and let the Roku restart.
2. Click **Find again**. Check the serial against **Settings → System → About**. If the list is empty, type the Roku IP from **Settings → Network → About**. Harbor uses [Roku discovery and device queries](https://developer.roku.com/dev/docs/external-control-api). Guest network isolation, blocked multicast or restricted mobile app control can prevent detection. Entering an IP skips multicast, but device queries must still work.
3. Enter the **developer password** you set on Roku. Keep **Save for automatic Harbor channel updates on this Roku** checked for hands-free upgrades. Select **Install Harbor** and confirm the device. Roku has one developer slot. This replaces any existing sideloaded app, including Harbor Reader. Store apps are unaffected.
4. Choose **Verify on Roku** to check the device without uploading or entering the password. If Harbor Cast is missing, click **Install Harbor**. Once verified, choose **Open on Roku**. This checks whether Harbor Cast actually opened. Close the installer and enter the eight-digit code on your TV. Expired codes refresh automatically while the pairing window is open. Reopen **Roku TV → TV status and pairing code** for a fresh code after expiration. The Roku developer installer uses the plain IP address without port 8060.
5. If Windows Firewall asks, allow Harbor only on your trusted **Private** network. The Roku developer installer uses Digest authentication over local HTTP on TCP 80. Device queries use TCP 8060, discovery uses UDP 1900 and the TV host uses TCP 8796. Never forward these ports through the router.

### Automatic Windows and channel updates

Harbor checks GitHub at startup and every 12 hours. A standard user running from a writable folder receives signed stable releases automatically. Harbor waits for the TV to be idle and manual DNS sessions to end, then restarts in the tray. Use **More → Check for updates** for an immediate check. See [update details](README.md#automatic-updates).

This Windows release includes Harbor Cast **0.4.5**. When you run a newer Windows build with a newer channel, Harbor checks your selected Roku at TV host startup and every 15 minutes while paired and idle. Keep Developer Mode enabled. Harbor checks the saved serial and looks for the same device if its IP changed. It skips an empty slot, another app, an unknown or newer version, or a running developer channel.

Windows protects the developer password under your Windows account using DPAPI. **Roku TV → Disable automatic Roku updates** removes this saved password. **Forget paired Roku** also revokes TV pairing. To change devices or credentials, run **Find Roku / install or update** again.

For manual installation, open **Roku TV → Open Roku ZIP folder**, visit **http://&lt;Roku-IP&gt;** on the PC and sign in as **rokudev** with the developer password. Upload **Harbor-TV-0.4.5.zip** from this PC and choose Install or Replace. The ZIP contains this PC’s public certificate and local address. Keep it private.

## Control the same session from your phone or PC

Connect Harbor Cast on Roku and leave the streaming service list open.

- **Phone** — On the same home Wi-Fi, scan the QR at the top right or type the displayed HTTPS address including port 8796. Verify that the address matches the PC. Harbor uses a local certificate that phones may reject. If the browser cannot verify it, use the Roku remote or PC view. Keep browser security enabled.
- **Pair** — Enter the eight digits shown on the TV. This code is separate from initial Roku setup and provider sign-in. One phone can control the session. Use Disconnect before closing the page. If you lose the page or pairing locks, disconnect Harbor Cast on Roku and reconnect. Phone access expires after 30 minutes without input.
- **Navigate** — Choose a service, slide one finger to move, tap to click, or scroll with two fingers. Focus a search field on the TV, type on the phone and tap Send, then Enter. Use desktop sign-in for passwords.
- **PC** — Choose **Roku TV → Open TV view**. Select a service from the dropdown if the browser view is blank. Move and click the mouse, scroll or type in the active service. Escape goes back. The view shows the shared browser. Roku menus and TV audio stay on the TV. Close the window to keep watching on Roku.

## 3. Sign in on the PC or TV

**YouTube in 0.6.12** — When YouTube shows a refresh error after playback starts, Harbor tries to reopen the same video near the last position. Signed-out YouTube playback may still stop around the first minute. A refresh can interrupt playback and may fail. Harbor tries to restore fullscreen if you were using it. Another retry requires at least 10 seconds of progress since the previous attempt. If YouTube still stops playing, press Back until you reach the launcher and Back again to end the session. On your PC choose **Sign in to streaming services → YouTube → OK**, select **Sign in** on YouTube, then close the popup and reopen Harbor on Roku. Anyone using the paired Roku can use this account. Signing in may help, but we have not verified that it fixes playback. SponsorBlock skips some community-marked segments. YouTube can still show ads.

### Before watching

Choose **Sign in to streaming services** and select a service. You can do this before pairing. Enter your credentials on the service’s website in the sign-in popup. Complete any verification and choose **Stay signed in** when offered. Close the popup and any verification windows when done. Normal playback runs in the background. A provider may open an external authentication window or display its web address. Repeat for other services.

An enabled TV host pauses during desktop sign-in and resumes afterward. Check **TV status and pairing code** for a fresh code if pairing was pending. The paired Roku can use the same signed-in TV profile. Your ordinary browser profile and native Roku apps stay separate. Each service decides when to ask you to sign in again. To revoke access, sign out on the service’s website in this profile.

### From the couch

Use the arrows to choose a service and **OK** to open its website. Choose the website’s own Sign In button. Use **Replay** to switch to the pointer if arrows miss it. Fast Forward advances to the next control.

### Use a phone with a QR code

1. If the website offers QR sign-in, display its code. Leave just one code visible.
2. Press **Rewind → Enlarge sign-in QR code**. Harbor looks for a code in the visible page and redraws it on the TV. The enlarged view closes after 45 seconds. Reopen it for a refreshed code.
3. Check the displayed website and the destination on your phone. Only approve the expected service, account and device. Never share a photograph of a sign-in code. Press **OK** or **Back** to return to the page.

Harbor never invents a provider code or follows the QR link. A website may show a download or promotional code instead. Only scan a code that the service identifies as sign-in. If the service offers QR only in its native app, use the keyboard instead.

### Use the remote keyboard

1. Focus the email field. Press **Rewind → On-screen keyboard**. Check the website shown above the keys. If the domain is unexpected, press Back.
2. Use the arrows and **OK** to enter each character. Choose **Next** or Fast Forward to advance. Reopen the keyboard on the password field. If email and password appear on separate pages, select the website’s Continue button first.
3. Use **Replay** for uppercase, **Star** for symbols, **Rewind** to delete and **Play** for Enter. **Done** closes the keyboard without submitting. The keyboard supports printable ASCII. Password masking is controlled by the website.
4. Choose **Stay signed in** or the equivalent on the service if available. Complete any verification it requests. Brave keeps its own TV profile between sessions. The service decides how long the login lasts. Harbor has no password vault or guaranteed password autofill.

Typing goes to the focused field on an HTTPS page. Cross-origin sign-in frames, pop-ups, passkeys, CAPTCHAs, some two-factor prompts and unsupported characters may prevent remote sign-in. Don't enter account details in Harbor’s pairing screen.

## TV browser defaults

This preview seeds new TV profiles with global Brave Shields settings, nine enabled filter lists and one disabled list. It also disables Facebook and Twitter embeds. Brave downloads supported filter lists separately. Matching the settings does not guarantee that every list is available or that ads embedded in video will disappear.

Harbor leaves existing profiles alone. The preset includes no accounts, cookies, history, custom site rules or Origin license information. Standard Brave handles its own media permissions and component prompts.

## Optional TV extensions

Select **TV extensions** on the Windows dashboard. Choose Dark Reader for dark web pages or SponsorBlock for community-marked YouTube sponsor segments. Both are off by default. Confirm each download, then disconnect and reconnect Harbor Cast. Select a checked item to turn it off.

Choose **TV extensions → Add to Harbor… Chrome Web Store** to browse more. Review permissions on the store page before adding anything. The store may say **Add to Brave** or **Add to Chrome**. Install only trusted extensions because they can access signed-in pages. Use **Manage store extensions** to remove them. Close all TV profile windows to resume the Roku host. Avoid duplicate installations of the two built-in options. Some extensions require a visible toolbar and cannot be used with the remote.

Harbor verifies pinned [Dark Reader](https://github.com/darkreader/darkreader/releases/tag/v4.9.138) and [SponsorBlock](https://github.com/ajayyy/SponsorBlock/releases/tag/6.1.7) packages. Dark Reader can read and modify all sites in the TV session. SponsorBlock contacts its segment service for YouTube. Extensions run only during TV browsing and playback. The desktop sign-in popup starts with extensions disabled. They do not remove platform-inserted ads.

## 4. Remote controls

| Button | When browsing | When typing |
| --- | --- | --- |
| Arrows | Move the focus highlight or pointer | Select a key |
| OK | Activate or click | Send selected character |
| Replay | Toggle arrows and pointer | Toggle Shift |
| Rewind | Open keyboard and QR options | Delete |
| Fast Forward | Tab to next control | Next field |
| Play/Pause | Send Space to the website | Enter |
| Star | Toggle preview and live video | Toggle symbols |
| Back | Leave fullscreen, go back a page, return to services, then disconnect | Close keyboard |

Selecting a service starts live video with stereo sound automatically. Harbor targets 720p at 30 fps. The TV may lag by several seconds. During interaction, a faster preview briefly covers the buffered video. Star switches to silent preview and back. Harbor lowers its own browser audio on the PC while capturing it for the TV. You may briefly hear PC audio when playback begins or if capture fails.

## Connection and privacy

- Only the TV browser is streamed. The host uses a local browser control connection and Windows process audio capture. The PC and Roku use HTTPS with the public certificate supplied in the generated ZIP. The first pairing exchanges a device key. Reconnections use a fresh challenge. Windows protects the local pairing and certificate keys using DPAPI.
- Anyone who controls the paired Roku can access your signed-in services. To revoke access choose **Roku TV → Forget paired Roku**. This stops the host and removes the local device pairing. It leaves the Brave profile and service accounts intact. Sign out of services separately if needed.
- The TV profile is under `%LOCALAPPDATA%\HarborCast\TVBrowser`. The app sends individual key presses. It does not save a typed password or read the value of a login field. Screens and visible account information can appear in temporary video segments. Normal disconnect removes that session’s temporary directory. A crash can leave files behind.
- The built-in browser option uses a pinned release. Keep Harbor updated. Never upload browser data, a generated pairing ZIP, certificate keys or device keys to GitHub.

## If something goes wrong

| Symptom | What to try |
| --- | --- |
| Connection fails | Check Harbor’s TV status, Wi-Fi, VPN, guest isolation and firewall. A Public network profile may block incoming connections. |
| PC address changed | Press Star on the connection screen. Enter the new PC address. Reserve an address in your router if possible. |
| New PC or Windows account | Generate and install its own ZIP. Press Replay on the connection screen for fresh pairing. |
| No keyboard | Select a visible text field first. Switch to pointer mode or try Tab. An embedded or custom field may be unsupported. |
| No QR found | Show one complete, clear code on the provider’s page. You can also scan the original directly from the TV. |
| TV stopped after changing DNS | The TV browser requires normal user privileges. Some DNS modes restart Harbor as administrator. Return to normal mode before starting TV. |
| Site loads but video stays black | The provider may require its native Roku app. Harbor cannot guarantee protected playback. |
| No sound | If in silent preview, press Star for live playback. Check that the site player is unmuted. Process audio capture may be unavailable on your configuration. |

For testing, use a public website before signing into any accounts. Report the Roku model, OS version and failing step in GitHub issues. Leave out pairing codes, screenshots of logins, URLs containing tokens and personal details.

# Harbor Cast 0.1.0 • Windows to Roku preview

[Windows host](https://github.com/PlasticBuild/Harbor-DNS/releases/download/cast-v0.1.0/Harbor-Cast-Windows-0.1.0.zip) · [Roku channel](https://github.com/PlasticBuild/Harbor-DNS/releases/download/cast-v0.1.0/Harbor-Cast-Roku-0.1.0.zip)

The PC stays on and runs your regular browser. Sign in locally before sharing. Harbor Cast does not read browser credentials, install extensions, remove ads or decrypt video. Services can restrict screen capture. Protected video may be black even when menus and audio work.

## Set up once

1. Put both devices on the same trusted private LAN. Do not use shared or guest Wi-Fi. The host binds one private IPv4 address on TCP 8796. Allow the host through Windows Firewall on **Private** networks only if needed. Avoid port forwarding. If Windows reports Public, verify that this really is your own trusted home network before changing the profile. Guest isolation, VPN routing and a second adapter can prevent a connection.
2. On Windows 11 x64, extract the Windows ZIP into a writable NTFS folder. Run HarborCast.exe as a regular user. On first launch, Y downloads the [Gyan FFmpeg 9.1 essentials build](https://github.com/GyanD/codexffmpeg/releases/tag/9.1) and checks a pinned SHA-256 before installing ffmpeg.exe alongside the host. The download is about 119 MB. You can instead provide an FFmpeg build with gdigrab, libx264 and AAC. This preview is unsigned.
3. Follow [Roku developer setup](https://developer.roku.com/dev/docs/developer-setup). Upload the Roku ZIP intact using the Roku Development Application Installer. Roku has one sideload slot. Installing Cast replaces Harbor Reader or another sideloaded channel. Store-installed apps are unaffected. Save your previous package first.

## Connect each time

1. Start the host. Note the PC address and eight-digit pairing code. For a different adapter, launch HarborCast.exe with its private IPv4 address as the only argument.
2. Open Harbor Cast on Roku. Press OK, enter the PC address without a port, then enter the code. Only the PC address is saved on Roku. The host allows six guesses within a five-minute pairing window.
3. Verify the paired IP shown on the PC belongs to your Roku. If it does not, press F9. Otherwise maximize Brave, Chrome, Edge, Firefox, Opera or Vivaldi on your main monitor and press F8 within two minutes. Hide private notifications first. The entire primary display and default Windows output sound are shared, including overlays and other applications' audio.
4. Navigate in the silent preview. Press the star button after about five seconds for live 720p video with sound. Video can lag several seconds. Use preview for more responsive control. If audio loopback is unavailable, the host streams silence.
5. Press Back on Roku or F9 on Windows to stop. Leaving the approved browser window ends the session. A disconnected Roku times out after about 20 seconds. Restart the host for another session.

| Roku remote | Browser or session action |
| --- | --- |
| Arrows | Arrow keys or move pointer |
| OK | Enter or left click inside the browser |
| Replay (curved arrow) | Switch keys and pointer modes |
| Star | Switch silent preview and live video |
| Play/Pause | Space, depending on the focused page control |
| Fast forward | Tab to next control |
| Rewind | Escape |
| Back | End sharing |

**Privacy**  This preview uses plain HTTP on the local network. The pairing code and temporary URL are not encrypted. Use it only on a network you trust. Do not enter passwords during a session. The host writes rolling video segments and a preview to a temporary HarborCast folder and attempts to remove them on normal exit. A crash or forced close can leave files. No automatic startup or firewall changes.

## Check without sharing

Run HarborCast.exe --demo and pair normally to see a moving test pattern and hear a test tone in video mode. This mode does not capture your screen, record system sound or send PC input. Lower TV volume before switching to video. The PC host, packaging, preview, synthetic HLS and remote mapping were tested off-device. Physical Roku playback, live desktop capture, Windows loopback and browser input need device testing.

## Build and test

Use stable Rust on Windows x64. Run cargo test --release --locked and cargo build --release --locked in cast. Rename the release binary HarborCast.exe. Run the PowerShell 7 smoke test with the host, ffmpeg.exe and ffprobe.exe in one folder, passing that folder as the first argument. It binds only to loopback. From roku, run BrighterScript 0.73.10 with --createPackage false --copyToStaging false and run brs 0.45.0 with components/Controls.brs and ../ControlsTest.brs. ZIP manifest, components and source at the archive root. This channel uses standard BrightScript and SceneGraph, with no RSG 2 dependency.

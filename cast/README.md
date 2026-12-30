# Harbor TV component

[User guide and download](../TV-GUIDE.md) · [Previous standalone build](https://github.com/PlasticBuild/Harbor-DNS/releases/tag/cast-v0.2.0)

Harbor TV is compiled into the main Windows application. Build from the repository root with a Rust Windows toolchain, a compatible C compiler for ring, and Cargo. No public universal Roku ZIP is used. The embedded BrightScript source and a per-installation public CA certificate are packaged together by the app. The private key remains local. The package also includes the host IPv4 address for first pairing. The Rust app launches the embedded src/roku.ps1 in Windows PowerShell for SSDP discovery, the installer dialog and channel updates. The installer test uses synthetic device responses and a temporary Windows-protected test value.

## Developer checks

Run from the repository root.

```powershell
cargo build --release --locked
cargo test --release --locked
powershell.exe -NoProfile -STA -File tests/roku.ps1
cargo test --manifest-path cast/Cargo.toml --release --locked
cargo build --example tv_local --release --locked
node cast/test-tv.cjs target/release/examples/tv_local.exe
```

The last check uses Node 24 and 7-Zip. It runs on loopback in a fresh temporary profile and can fetch the pinned runtime components. Pass an optional path to a local ffmpeg.exe as the second argument. The test creates a quiet tone, renders a synthetic page, verifies TLS trust, types sample text, requests an enlarged QR, verifies HLS output and reconnects. A separate Rust test compares the original QR modules with the enlarged output and rejects ambiguous patterns.

To validate the Roku source, run BrighterScript 0.73.10 from cast/roku with --createPackage false --copyToStaging false. Run brs 0.45.0 from that same directory with components/Controls.brs ../ControlsTest.brs and components/Keyboard.brs ../KeyboardTest.brs. These checks do not emulate the Roku installer, network stack or video hardware.

The files in legacy-0.2 are retained for historical reference only. They are not needed by the Windows application.

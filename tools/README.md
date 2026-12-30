# Publishing Harbor TV previews

Run the commands from the repository root in Windows PowerShell. Use a new three-part Windows package version in Cargo.toml for every release. For a channel change also bump cast/Cargo.toml and cast/roku/manifest together and update the fixture filename. Refresh and review both Cargo lockfiles before building.

```powershell
cargo test --release --locked
cargo test --manifest-path cast/Cargo.toml --release --locked
powershell.exe -NoProfile -File tests/updates.ps1
powershell.exe -NoProfile -STA -File tests/roku.ps1
cargo build --release --locked
```

Follow [TV integration checks](../cast/README.md) before publishing. Copy the release executable into an empty staging directory as Harbor.exe. The signing step requires the release owner's existing Windows user and local CNG key.

```powershell
powershell.exe -NoProfile -File tools/sign-preview.ps1 -Image staging/Harbor.exe
```

Upload Harbor.exe and Harbor.update together in a GitHub draft prerelease tagged **vX.Y.Z-preview.1** matching the package version. Include the checksum, notices and TV guide. Verify each asset before publishing as a prerelease. Keep the stable DNS release separate. Never upload local Roku packages, private keys or browser profiles.

Harbor checks the 50 most recent GitHub releases for this project, skips drafts and incomplete releases, and selects the highest matching preview version. The embedded public key verifies an RSA signature over the preview identifier, version and SHA-256. A different tag, modified image or older version cannot trigger installation. A missing or invalid update leaves the current app running.

The updater stages the image in the same folder. Once the app signals a restart and exits, the updater checks both files again, swaps them and starts Harbor with --tray. Explicit Quit closes the pipe without a restart request. A failed process launch triggers an attempt to restore and start the previous binary. This does not detect crashes after a successful launch.

Keep the signing account and machine available. The private key is non-exportable. The initialization switch is for a new trust chain only. Losing the signing key requires a new manually installed trust anchor.

# Harbor • DNS filtering and Roku TV

**[Download Harbor 0.6.1 preview for Windows 11 x64](https://github.com/PlasticBuild/Harbor-DNS/releases/download/v0.6.1-preview.1/Harbor.exe)** · [TV setup and remote guide](TV-GUIDE.md) · [Preview checksums](https://github.com/PlasticBuild/Harbor-DNS/releases/tag/v0.6.1-preview.1)

One Windows app now handles the DNS dashboard, TV setup, pairing, background Brave and the Roku channel package. Run Harbor.exe normally, choose **Roku TV → Set up / start TV** and follow the [guide](TV-GUIDE.md). Harbor prepares the browser and encoder automatically and searches your LAN for Roku devices. Select your Roku, confirm the developer install and leave automatic updates checked to receive newer bundled channels. No separate Cast download or manual Brave installation is required.

**On Roku** select one of 16 services. Arrows move the focus highlight. Replay toggles pointer mode. Rewind opens the on-screen keyboard or enlarges a sign-in QR code already displayed by the service. Star switches from silent preview to video with audio. Brave keeps the TV profile between visits. Services control account sessions and protected playback.

The TV feature is experimental. Tested with a local Brave page and simulated remote commands. Physical Roku installation and streaming accounts are unverified. This preview does not guarantee ad removal or playback. The [stable DNS-only Windows release](https://github.com/PlasticBuild/Harbor-DNS/releases/latest) remains separate from this preview.

[Developer notes](cast/README.md) · [Earlier standalone Roku reader](harbor-rsg/README.md) · [All releases](https://github.com/PlasticBuild/Harbor-DNS/releases)

## Windows DNS filter
Harbor is a desktop DNS filter for a home network, one Windows PC or a Windows hotspot. The unsigned executable runs without installing Rust. The UI, DNS relay and hotspot controls are Rust. The embedded Windows PowerShell helper handles adapter detection, IPv4 DNS settings and recovery.

## Tray and sign-in

Choose More > Start with Windows to start in the notification area when your account signs in. The same toggle is in the tray menu. Leave the executable in place. Basic startup opens the tray app with filtering off. To start filtering too, select More > Auto filter + hotspot at sign-in. This is separate from Existing LAN mode.

## Automatic filtering and Mobile hotspot

Choose a provider first. Confirm the Windows administrator prompt once to save the current internet adapter's IPv4 DNS with the loopback relay first and the selected provider's secondary address as fallback. This is an adapter-wide change and remains in effect between sessions. Before sign-in, or while the app is closed, lookups may use the fallback without local filtering. Do not enable on a network that needs custom or internal DNS.

Harbor starts at user sign-in, checks the saved adapter and DNS, then requests Windows Mobile hotspot with the current Windows name and password. Check those in Windows Settings before enabling. When no Wi-Fi adapter is present PC filtering continues. The app retries sharing every 45 seconds, including after an idle hotspot timeout. If the adapter or DNS changes, check Harbor's status. The hotspot needs compatible hardware and a working driver. A gateway warning means client filtering is unverified.

Stop filtering disables automatic mode and requests administrator approval to restore the original DNS. Basic tray startup stays on. Quit Harbor stops a hotspot started by this app, keeps the saved DNS configuration and leaves automatic startup enabled. Use Stop filtering before uninstalling or moving the EXE.

## Optional single-host test

More > Test block ads.hulu.com adds an exact DNS rule for this session. The switch is off by default. It only affects lookups sent to Harbor and does not alter playlists or video. Turn it off if playback breaks. This does not guarantee that ads disappear.

Click the tray icon to open Harbor. Closing or minimizing hides the window while active DNS service continues. Right-click the icon for filter status, manual refresh, sign-in startup and Quit Harbor. Quit stops the running session and exits the app. Windows may put the icon under the hidden icons arrow.

## AdGuard DNS filter

Harbor downloads the [official DNS filter](https://github.com/AdguardTeam/AdGuardSDNSFilter) separately from app releases. The original list and license notice stay in %LOCALAPPDATA%\Harbor-DNS\AdGuardDNS.txt. On startup and hourly it checks whether the cache is at least six hours old. A successful refresh takes effect without restarting. If validation or download fails, the last working rules remain available. Use Refresh AdGuard filter to check immediately.

Both AdGuard profiles apply the downloaded DNS suffix rules, supported exceptions and important rules. Complex expressions and unsupported modifiers are skipped. Other profiles keep their existing local rules. Choosing a profile does not disable independent filtering at the upstream provider.

## Automatic updates

Keep the portable EXE in a writable folder. Open Harbor normally. It checks the latest stable GitHub release at launch and every 12 hours. More > Check for updates triggers another check. Reopen More to see the result. The check contacts GitHub and does not send DNS activity or network settings.

Harbor verifies the RSA signature on the release version and SHA-256 digest against the embedded public key. Only newer verified builds install. The updater waits until exit to replace the file and leaves the previous version in a .bak file. Open Harbor again to use the new version. Elevated sessions check only. If needed, launch without administrator privileges, wait for the verified message and exit. An update signature is separate from Windows Authenticode. Windows may still show an unknown publisher warning.

Drag the top left of the window to move it. Use Quit Harbor for a full exit to apply an update. Restore router settings before stopping a LAN session that other devices depend on.

## Existing LAN • keep Roku on normal Wi-Fi

1. Connect the PC by Ethernet or Wi-Fi to the same router as your Roku. Use the main network, since guest or client isolation can prevent access. Harbor detects one active physical adapter with an IPv4 gateway and a private IPv4 subnet (/16 to /30). Use More > Refresh network if details change.
2. Reserve the PC's current IPv4 address in your router's DHCP reservations. Record the original DNS settings. Do not configure port forwarding.
3. Pick a profile and press Existing LAN. After Windows elevation, press Existing LAN again. Confirm only on a trusted home network. The app binds the displayed address and allows incoming TCP and UDP 53 only for Harbor, that adapter, address, Windows profile and subnet. It does not change the PC's DNS or router settings. The two Harbor LAN DNS rules are removed on normal stop. After an abrupt exit, restart and stop LAN mode to clear stale rules, or remove those two entries in Windows Defender Firewall with Advanced Security.
4. In the router's LAN / DHCP settings set DNS to the displayed PC address. Use a per-device DNS override for Roku if supported. A network-wide change affects other clients too. A DNS reservation for the PC alone does not set the Roku's resolver. Leave alternate DNS blank if possible because other resolvers can bypass filtering. If the router cannot specify custom DNS, this mode alone cannot redirect the Roku's traffic.
5. Restart the Roku to renew its lease. Stay on the same Wi-Fi. Look for its address under Settings > Network > About and compare with Last LAN client. A forwarding router can appear instead. Test DNS checks the listener from the PC. It cannot verify a remote client. In LAN mode the dashboard counts only other LAN clients. No device history is saved.
6. Keep this PC awake and Harbor open. Before stopping, restore the old DNS on the router and renew client leases. Otherwise devices may lose name resolution. Restart Harbor and check the router settings after a reboot or network change. LAN mode does not automatically start at login.

## PC only and mobile hotspot

1. Open Harbor.exe. Select a DNS preset and press Test DNS. This runs an isolated relay on a temporary port. It does not change Windows settings.
2. For Ethernet without Wi-Fi, choose PC only. For a separate hotspot, use a compatible Wi-Fi adapter and driver. Sharing a wireless connection over Wi-Fi depends on hardware and driver support. In More > Windows hotspot settings choose your internet connection, share over Wi-Fi, and edit the network name and password. Leave Mobile hotspot off, return to Harbor and press More > Refresh network, then More > Start Wi-Fi hotspot.
3. Windows may request administrator access. In the reopened window select the start action again and confirm. Starting affects this computer's internet adapter too. Avoid doing this on managed networks or while using a VPN that needs its own DNS.
4. Keep Harbor open. Join the Wi-Fi network from Roku under Settings > Network > Set up connection > Wireless. The password stays in Windows. Run Test gateway. If unverified, sharing may be active without filtering. Stop filtering if that is unacceptable.
5. Stop filtering before changing profiles, switching networks or shutting down. Closing the window normally also requests cleanup. Windows can turn off an idle hotspot. Dark mode is the default each launch.

## What gets counted

In PC-only and hotspot modes the app listens only on 127.0.0.1 port 53 over UDP and TCP. Windows Internet Connection Sharing handles hotspot clients. Harbor tests the gateway using a unique local DNS name, then separately tests a normal site and a blocked domain. A passing check does not guarantee a particular app uses this path. A conflicting DNS service may prevent startup.

Each session counts requests handled by the relay, including host traffic and repeat requests. Blocked counts local denials and upstream zero-address answers. NXDOMAIN replies are ambiguous and excluded from the blocked count. The app keeps no DNS history. It estimates savings as 50 decimal KB per block, a placeholder assumption. A blocked lookup may save zero bytes or much more. Counts reset on a new session.

Harbor includes 27 built-in domain rules and their subdomains. Choose AdGuard or Control D for broader ad lists. Family profiles may also restrict adult content. Security and standard DNS profiles rely on Harbor's small list for ads. Presets use one provider at a time. Unmatched lookups go to the selected public provider over standard unencrypted DNS. In PC-only and hotspot modes Windows also receives its secondary address as a fallback if the relay stops. Fallback, IPv6 DNS, browser secure DNS, caches, VPNs and devices with their own DNS can bypass local rules and counters. Some channels may stop working. Ads served with video content can still play.

## Recovery

If interrupted, reopen Harbor and choose Restore DNS with administrator access. Reconnect the original adapter first. Turn off Mobile hotspot in Windows settings if still on. The recovery record under HKLM\SOFTWARE\HarborHotspot, value Session, contains the adapter GUID, prior static IPv4 servers (empty means automatic), and fallback, separated by vertical bars. Automatic sessions include a fourth field, auto. Harbor preserves newer DNS changes if the current servers no longer match. For manual repair, use Windows Settings > Network & internet > the original adapter > DNS server assignment > Edit. Restore the previous addresses or Automatic (DHCP) as appropriate.

## Build and verification

Built with Rust 1.101.0 x86_64-pc-windows-gnu. Use cargo build --locked --release with a Windows Rust toolchain and a compatible C compiler for ring. Run cargo test --release for local checks. Run cargo test --release -- --include-ignored --test-threads=1 for public DNS checks and a temporary port 53 test, with Harbor stopped. Run powershell.exe -NoProfile -File tests\restore.ps1 for simulated settings tests. Dependency licenses are in licenses.

Run powershell.exe -NoProfile -File tests\lan.ps1 for the simulated firewall test. Run powershell.exe -NoProfile -File tests\updates.ps1 to test signature verification, modified downloads and replacement using an ephemeral key.

Earlier DNS checks on the build PC included LAN detection, subnet checks, simulated firewall scoping and cleanup, release launch, both themes, all nine DNS presets with a normal lookup and local rejection, UDP and TCP loopback, counters, missing-adapter state and simulated restoration. The automatic mode also passed a live adapter DNS and sign-in command restart test. No live firewall change, external LAN device, full Windows reboot, Wi-Fi broadcast, gateway or Roku playback was tested.

Provider references
- https://adguard-dns.io/en/public-dns.html
- https://docs.controld.com/docs/free-dns
- https://docs.quad9.net/services/
- https://developers.cloudflare.com/1.1.1.1/setup/
- https://developers.google.com/speed/public-dns/docs/using
- https://support.microsoft.com/en-us/windows/experience/connectivity-networking/use-your-windows-device-as-a-mobile-hotspot

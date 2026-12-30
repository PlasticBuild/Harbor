use crate::dns;
use std::{
    os::windows::process::CommandExt,
    process::Command,
    sync::mpsc::{Receiver, Sender},
    thread,
    time::Duration,
};
use windows::{
    Networking::{
        Connectivity::NetworkInformation,
        NetworkOperators::{
            NetworkOperatorTetheringManager as Manager, TetheringCapability,
            TetheringOperationStatus, TetheringOperationalState as State,
        },
    },
    Win32::System::WinRT::*,
};
type Result<T> = std::result::Result<T, String>;
pub enum Cmd {
    Refresh,
    Start,
    Pc,
    Serve,
    Stop,
    Test,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Missing,
    Ready,
    Live,
    Local,
    Lan,
    Recover,
    Busy,
}
use Mode::*;
#[derive(Clone)]
pub struct View {
    pub home: Option<Home>,
    pub mode: Mode,
    pub name: String,
    pub info: String,
    pub dns: String,
}
impl View {
    pub fn new() -> Self {
        Self {
            home: None,
            mode: Busy,
            name: "Checking network".into(),
            info: "Looking for a Wi-Fi adapter and internet connection...".into(),
            dns: "All profiles include Harbor’s local ad rules.".into(),
        }
    }
}
fn network(action: &str, id: &str) -> Result<String> {
    let ps =
        std::path::PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows path missing")?)
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let out = Command::new(ps)
        .env(
            "HARBOR_PROGRAM",
            std::env::current_exe().map_err(|e| e.to_string())?,
        )
        .creation_flags(0x08000000)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!(
                "$backup='{}';$action='{action}';$id='{id}';\n{}",
                dns::selected().2,
                include_str!("network.ps1")
            ),
        ])
        .output()
        .map_err(|e| e.to_string())?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if out.status.success() {
        Ok(s)
    } else if s.is_empty() {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    } else {
        Err(s)
    }
}
fn manager() -> Result<(Manager, String)> {
    let p = NetworkInformation::GetInternetConnectionProfile()
        .map_err(|_| "Connect this PC to the internet first.")?;
    let id = p
        .NetworkAdapter()
        .and_then(|a| a.NetworkAdapterId())
        .map_err(|e| e.to_string())?;
    let cap =
        Manager::GetTetheringCapabilityFromConnectionProfile(&p).map_err(|e| e.to_string())?;
    if cap != TetheringCapability::Enabled {
        return Err(format!("Windows hotspot unavailable (code {}). Check the Wi-Fi driver and Mobile hotspot settings.",cap.0));
    }
    let m = Manager::CreateFromConnectionProfile(&p).map_err(|e| e.to_string())?;
    Ok((m, format!("{id:?}")))
}
fn ssid(m: &Manager) -> String {
    m.GetCurrentAccessPointConfiguration()
        .and_then(|c| c.Ssid())
        .map(|s| s.to_string())
        .unwrap_or_else(|_| "Windows hotspot".into())
}
#[derive(Clone, Debug)]
pub struct Home {
    pub scope: dns::Scope,
    pub router: std::net::Ipv4Addr,
    pub profile: String,
    pub signature: String,
}
impl Home {
    fn read() -> Result<Self> {
        let signature = network("lan", "")?;
        let parts: Vec<_> = signature.split('|').collect();
        let bad = "Unsupported LAN configuration.";
        if parts.len() != 5
            || !matches!(parts[2], "Private" | "Public")
            || parts[4].parse::<u32>().is_err()
        {
            return Err(bad.into());
        }
        let scope = dns::Scope::new(
            parts[0].parse().map_err(|_| bad)?,
            parts[1].parse().map_err(|_| bad)?,
        )
        .ok_or("Use a private IPv4 home network with a /16 to /30 prefix.")?;
        let router = parts[3].parse().map_err(|_| bad)?;
        Ok(Self {
            scope,
            router,
            profile: parts[2].into(),
            signature,
        })
    }
}
fn serve(v: &mut View) -> Result<dns::Relay> {
    let home = v
        .home
        .as_ref()
        .ok_or("Refresh network information first.")?;
    let s = home.scope;
    dns::test()?;
    network(
        "openLan",
        &format!("{};{}/{}", home.signature, s.base(), s.prefix),
    )?;
    let result = dns::Relay::listen(53, Some(s))
        .map_err(|e| format!("DNS port 53 unavailable. {e}"))
        .and_then(|r| {
            dns::check(r.addr)?;
            Ok(r)
        });
    if result.is_err() {
        network("closeLan", "")?;
    }
    let relay = result?;
    for metric in [&dns::TOTAL, &dns::BLOCKED, &dns::LAST] {
        metric.store(0, std::sync::atomic::Ordering::Relaxed)
    }
    v.mode = Lan;
    v.name = format!("DNS server   {}", s.ip);
    v.info = format!(
        "Router {}   /   Keep Harbor open. Select Setup guide for Roku and router instructions.",
        home.router
    );
    v.dns = "Local test passed. See LAN client activity below.".into();
    Ok(relay)
}
fn end_lan(v: &mut View, relay: &mut Option<dns::Relay>) {
    *relay = None;
    let result = network("closeLan", "");
    inspect(v);
    v.dns = match result {
        Ok(_) => "LAN server stopped. Restore your router’s previous DNS.".into(),
        Err(e) => format!("Check Harbor LAN firewall rules. {e}"),
    };
}
fn inspect(v: &mut View) {
    let discovery = thread::spawn(Home::read);
    v.mode = Missing;
    v.name = "Hotspot unavailable".into();
    v.info = match network("probe", "") {
        Ok(s) if s == "recover" => {
            v.mode = Recover;
            v.name = "Restore DNS".into();
            "A previous session did not finish. Restore DNS and check Mobile hotspot in Settings."
                .into()
        }
        Ok(s) if s == "wifi" => match manager() {
            Ok((m, _)) => {
                v.name = ssid(&m);
                if m.TetheringOperationalState().ok() == Some(State::Off) {
                    v.mode = Ready;
                    "Ready to share. Change the network name and password in Windows settings."
                        .into()
                } else {
                    "Turn off the existing hotspot in Windows settings, then refresh.".into()
                }
            }
            Err(e) => e,
        },
        Ok(_) => {
            v.name = "Wi-Fi adapter needed".into();
            "Connect a Wi-Fi adapter that supports Windows Mobile Hotspot, then refresh.".into()
        }
        Err(e) => e,
    };
    let home = discovery
        .join()
        .unwrap_or(Err("Network discovery failed.".into()));
    if v.mode == Missing {
        match &home {
            Ok(net) => {
                v.name = "Use your existing network".into();
                v.info = format!(
                    "PC {}   /   Router {}\nYour Roku can stay on its usual Wi-Fi.",
                    net.scope.ip, net.router
                )
            }
            Err(e) => {
                v.name = "LAN unavailable".into();
                v.info = e.clone()
            }
        }
    }
    v.home = home.ok();
}
fn switch(m: &Manager, on: bool) -> Result<()> {
    let op = if on {
        m.StartTetheringAsync()
    } else {
        m.StopTetheringAsync()
    };
    let status = op
        .and_then(|o| o.join())
        .and_then(|r| r.Status())
        .map_err(|e| e.to_string())?;
    if status == TetheringOperationStatus::Success {
        Ok(())
    } else {
        Err(format!(
            "Windows hotspot operation failed (code {}).",
            status.0
        ))
    }
}
fn cleanup(v: &mut View, active: &mut Option<Manager>) {
    let mut warn = String::new();
    if let Some(m) = active.take() {
        if m.TetheringOperationalState().ok() != Some(State::Off) {
            if let Err(e) = switch(&m, false) {
                warn = format!("{e} Turn off Mobile hotspot in Settings. ");
            }
        }
    }
    match network("restore", "") {
        Ok(msg) => {
            inspect(v);
            if !warn.is_empty() || !msg.is_empty() {
                v.info = warn + &msg
            }
        }
        Err(e) => {
            v.mode = Recover;
            v.name = "Restore DNS".into();
            v.info = warn + &e
        }
    }
}
fn start(
    v: &mut View,
    active: &mut Option<Manager>,
    relay: &mut Option<dns::Relay>,
    pc: bool,
) -> Result<()> {
    let (m, id) = if pc {
        let id = NetworkInformation::GetInternetConnectionProfile()
            .and_then(|p| p.NetworkAdapter())
            .and_then(|a| a.NetworkAdapterId())
            .map_err(|e| e.to_string())?;
        (None, format!("{id:?}"))
    } else {
        let (m, id) = manager()?;
        if m.TetheringOperationalState().ok() != Some(State::Off) {
            return Err("Turn off your existing hotspot first.".into());
        }
        (Some(m), id)
    };
    if network("probe", "")? == "recover" {
        inspect(v);
        return Err("Restore the previous session first.".into());
    }
    let r = dns::Relay::bind(53).map_err(|e| format!("Cannot open local DNS port 53. {e}"))?;
    dns::check(r.addr)?;
    if let Err(e) = network("apply", &id) {
        cleanup(v, active);
        return Err(e);
    }
    if let Some(m) = m {
        if let Err(e) = switch(&m, true) {
            cleanup(v, active);
            return Err(e);
        }
        v.name = ssid(&m);
        *active = Some(m);
        v.mode = Live;
        thread::sleep(Duration::from_secs(2));
        verify(v);
    } else {
        v.mode = Local;
        v.name = "This PC only".into();
        v.info = "Filtering IPv4 DNS on the internet adapter. Wi-Fi sharing is off.".into();
        v.dns = "Local DNS relay is running on 127.0.0.1.".into()
    }
    dns::TOTAL.store(0, std::sync::atomic::Ordering::Relaxed);
    dns::BLOCKED.store(0, std::sync::atomic::Ordering::Relaxed);
    *relay = Some(r);
    Ok(())
}
fn verify(v: &mut View) {
    v.dns = match network("gateway", "").and_then(|ip| {
        dns::gateway(format!("{ip}:53").parse().map_err(|_| "Unknown gateway")?)?;
        Ok(ip)
    }) {
        Ok(ip) => format!("Gateway {ip} reached Harbor. DNS test passed."),
        Err(e) => format!("Gateway unverified. {e}"),
    };
}
pub fn worker(rx: Receiver<Cmd>, tx: Sender<View>) {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let mut v = View::new();
    let mut active = None;
    let mut relay: Option<dns::Relay> = None;
    inspect(&mut v);
    loop {
        if v.mode == Lan {
            if let Some(r) = &relay {
                if std::net::UdpSocket::bind((r.addr.ip(), 0)).is_err() {
                    end_lan(&mut v, &mut relay);
                    v.dns = "LAN address lost. Check router DNS and refresh.".into()
                }
            }
        }
        if let Some(ref m) = active {
            let m: &Manager = m;
            if m.TetheringOperationalState().ok() == Some(State::Off) {
                cleanup(&mut v, &mut active);
                relay = None;
                v.dns = "Windows stopped sharing. Check the adapter status above.".into()
            } else {
                v.info=format!("{} connected  /  Join this network on your Roku. Find the password in Windows settings.",m.ClientCount().unwrap_or(0));
            }
        }
        if tx.send(v.clone()).is_err() {
            break;
        }
        let cmd = match rx.recv_timeout(if active.is_some() || v.mode == Lan {
            Duration::from_secs(4)
        } else {
            Duration::from_secs(86400)
        }) {
            Ok(c) => c,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => break,
        };
        match cmd {
            Cmd::Serve if relay.is_none() && matches!(v.mode, Missing | Ready) => {
                match serve(&mut v) {
                    Ok(r) => relay = Some(r),
                    Err(e) => v.dns = format!("LAN start failed. {e}"),
                }
            }
            Cmd::Stop if v.mode == Lan => end_lan(&mut v, &mut relay),
            Cmd::Test if v.mode == Lan => {
                if let Some(r) = &relay {
                    v.dns = match dns::check(r.addr) {
                        Ok(_) => "Local DNS passed. Check for a LAN client below.".into(),
                        Err(e) => e,
                    }
                }
            }
            Cmd::Refresh if relay.is_none() => inspect(&mut v),
            Cmd::Test if active.is_some() => verify(&mut v),
            Cmd::Test => {
                v.dns = match dns::test() {
                    Ok(_) => "Test passed. Normal site resolved, ad domain blocked.".into(),
                    Err(e) => e,
                }
            }
            Cmd::Start | Cmd::Pc
                if relay.is_none() && (v.mode == Ready || matches!(cmd, Cmd::Pc)) =>
            {
                if let Err(e) = start(&mut v, &mut active, &mut relay, matches!(cmd, Cmd::Pc)) {
                    v.dns = format!("Start failed. {e}")
                }
            }
            Cmd::Stop => {
                cleanup(&mut v, &mut active);
                relay = None;
                v.dns = "Session ended. Counts stay visible until the next start.".into()
            }
            _ => {}
        }
    }
    if v.mode == Lan {
        drop(relay);
        let _ = network("closeLan", "");
    } else if relay.is_some() {
        cleanup(&mut v, &mut active)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inspect_hardware() {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        let mut v = View::new();
        inspect(&mut v);
        println!("{} / {}", v.name, v.info);
        assert!(v.mode != Busy);
        println!("API: {:?}", manager().map(|(_, id)| id));
    }
    #[test]
    #[ignore]
    fn public_dns() {
        dns::test().unwrap();
    }
}

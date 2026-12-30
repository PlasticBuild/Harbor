use dns_parser::{Builder, Packet, QueryClass, QueryType, RData};
use std::{
    io::{self, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream, UdpSocket},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
        Arc,
    },
    thread,
    time::Duration,
};
pub const PROVIDERS: [(&str, &str, &str); 9] = [
    ("AdGuard • Ads + trackers", "94.140.14.14", "94.140.15.15"),
    ("AdGuard • Family", "94.140.14.15", "94.140.15.16"),
    ("Control D • Ads + tracking", "76.76.2.2", "76.76.10.2"),
    ("Control D • HaGeZi Normal", "76.76.2.40", "76.76.10.40"),
    ("Quad9 • Security", "9.9.9.9", "149.112.112.112"),
    ("Cloudflare • Standard", "1.1.1.1", "1.0.0.1"),
    ("Cloudflare • Security", "1.1.1.2", "1.0.0.2"),
    ("Cloudflare • Family", "1.1.1.3", "1.0.0.3"),
    ("Google • Public DNS", "8.8.8.8", "8.8.4.4"),
];
pub static HULU_TEST: AtomicBool = AtomicBool::new(false);
fn hulu_match(name: &str, on: bool) -> bool {
    on && name == "ads.hulu.com"
}
pub static PROVIDER: AtomicUsize = AtomicUsize::new(0);
pub static TOTAL: AtomicUsize = AtomicUsize::new(0);
pub static BLOCKED: AtomicUsize = AtomicUsize::new(0);
pub fn selected() -> (&'static str, &'static str, &'static str) {
    PROVIDERS[PROVIDER.load(Relaxed)]
}
const RULES: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "adservice.google.com",
    "ads.yahoo.com",
    "ads.roku.com",
    "adsrvr.org",
    "adnxs.com",
    "amazon-adsystem.com",
    "pubmatic.com",
    "rubiconproject.com",
    "scorecardresearch.com",
    "criteo.com",
    "criteo.net",
    "taboola.com",
    "outbrain.com",
    "moatads.com",
    "smartadserver.com",
    "openx.net",
    "casalemedia.com",
    "adsafeprotected.com",
    "advertising.com",
    "adform.net",
    "quantserve.com",
    "unityads.unity3d.com",
    "applovin.com",
    "chartboost.com",
];
const TIME: Duration = Duration::from_secs(2);
fn question(q: &[u8]) -> Option<(String, usize)> {
    if q.len() < 17 || q[4..6] != [0, 1] {
        return None;
    }
    let mut i = 12;
    let mut labels = Vec::new();
    loop {
        let n = *q.get(i)? as usize;
        i += 1;
        if n == 0 {
            break;
        }
        if n > 63 || i + n > 267 {
            return None;
        }
        let s = std::str::from_utf8(q.get(i..i + n)?).ok()?;
        if s.contains('.') {
            return None;
        }
        labels.push(s);
        i += n;
    }
    q.get(i..i + 4)?;
    Some((labels.join(".").to_ascii_lowercase(), i + 4))
}
fn reply(q: &[u8], end: usize, error: u8) -> Vec<u8> {
    let mut r = q[..end].to_vec();
    r[2] = 0x80 | (q[2] & 1);
    r[3] = 0x80 | error;
    r[6..12].fill(0);
    let t = &q[end - 4..end - 2];
    if error == 0 && (t == [0, 1] || t == [0, 28]) {
        let n = if t[1] == 1 { 4 } else { 16 };
        r[7] = 1;
        r.extend([192, 12, 0, t[1], 0, 1, 0, 0, 0, 30, 0, n]);
        r.resize(r.len() + n as usize, 0)
    }
    r
}
fn tcp_read(s: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut n = [0; 2];
    s.read_exact(&mut n)?;
    let mut v = vec![0; u16::from_be_bytes(n) as usize];
    s.read_exact(&mut v)?;
    Ok(v)
}
fn tcp_write(s: &mut TcpStream, q: &[u8]) -> io::Result<()> {
    s.write_all(&(q.len() as u16).to_be_bytes())?;
    s.write_all(q)
}
fn ask(addr: SocketAddr, q: &[u8], tcp: bool) -> io::Result<Vec<u8>> {
    let a = if tcp {
        let mut s = TcpStream::connect_timeout(&addr, TIME)?;
        s.set_read_timeout(Some(TIME))?;
        s.set_write_timeout(Some(TIME))?;
        tcp_write(&mut s, q)?;
        tcp_read(&mut s)?
    } else {
        let u = UdpSocket::bind("0.0.0.0:0")?;
        u.connect(addr)?;
        u.set_read_timeout(Some(TIME))?;
        u.send(q)?;
        let mut a = vec![0; 65535];
        let n = u.recv(&mut a)?;
        a.truncate(n);
        a
    };
    let end = question(q).ok_or(io::ErrorKind::InvalidData)?.1;
    if a.len() < end
        || a[2] & 128 == 0
        || a[..2] != q[..2]
        || !a[12..end].eq_ignore_ascii_case(&q[12..end])
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(a)
}
fn sink(a: &[u8]) -> bool {
    Packet::parse(a).is_ok_and(|p| {
        p.answers.iter().any(|r| match &r.data {
            RData::A(x) => x.0.is_unspecified(),
            RData::AAAA(x) => x.0.is_unspecified(),
            _ => false,
        })
    })
}
fn resolve(q: &[u8], tcp: bool, count: bool) -> Option<Vec<u8>> {
    let (name, end) = question(q)?;
    if q[2] & 0xf8 != 0 {
        return None;
    }
    // A fresh name under .test confirms that ICS actually reached this relay.
    if name.ends_with(".harbor-check.test") {
        return Some(reply(q, end, 0));
    }
    let local = hulu_match(&name, HULU_TEST.load(Relaxed))
        || crate::filter::decision(&name).unwrap_or_else(|| {
            RULES
                .iter()
                .any(|r| name == *r || name.strip_suffix(r).is_some_and(|p| p.ends_with('.')))
        });
    let (_, first, next) = selected();
    let a = if local {
        reply(q, end, 0)
    } else {
        [first, next]
            .iter()
            .find_map(|ip| ask(format!("{ip}:53").parse().ok()?, q, tcp).ok())
            .unwrap_or_else(|| reply(q, end, 2))
    };
    if count {
        TOTAL.fetch_add(1, Relaxed);
        if local || sink(&a) {
            BLOCKED.fetch_add(1, Relaxed);
        }
    }
    Some(a)
}
use std::net::Ipv4Addr;
pub static LAST: AtomicUsize = AtomicUsize::new(0);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scope {
    pub ip: Ipv4Addr,
    pub prefix: u8,
}
impl Scope {
    pub fn new(ip: Ipv4Addr, prefix: u8) -> Option<Self> {
        if !ip.is_private() || !(16..=30).contains(&prefix) {
            return None;
        }
        let s = Self { ip, prefix };
        if !s.allows(ip.into()) {
            return None;
        }
        Some(s)
    }
    pub fn base(self) -> Ipv4Addr {
        (u32::from(self.ip) & (u32::MAX << (32 - self.prefix))).into()
    }
    fn allows(self, other: std::net::IpAddr) -> bool {
        let std::net::IpAddr::V4(ip) = other else {
            return false;
        };
        let first = u32::from(self.base());
        let n = u32::from(ip);
        ip.is_private() && n > first && n < first + ((1u32 << (32 - self.prefix)) - 1)
    }
}
fn accept(scope: Option<Scope>, from: SocketAddr) -> bool {
    scope.map_or_else(|| from.ip().is_loopback(), |s| s.allows(from.ip()))
}
fn record(scope: Option<Scope>, from: SocketAddr) {
    if let (Some(s), std::net::IpAddr::V4(ip)) = (scope, from.ip()) {
        if ip != s.ip {
            LAST.store(u32::from(ip) as usize, Relaxed);
        }
    }
}
pub struct Relay {
    stop: Arc<AtomicBool>,
    threads: Vec<thread::JoinHandle<()>>,
    pub addr: SocketAddr,
}
impl Drop for Relay {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}
impl Relay {
    pub fn bind(port: u16) -> io::Result<Self> {
        Self::listen(port, None)
    }
    pub fn listen(port: u16, scope: Option<Scope>) -> io::Result<Self> {
        let ip = scope.map(|s| s.ip).unwrap_or(Ipv4Addr::LOCALHOST);
        // A free ephemeral UDP port may already be occupied by a TCP socket.
        let mut retries = if port == 0 { 12 } else { 0 };
        let (u, t, addr) = loop {
            let udp = UdpSocket::bind((ip, port))?;
            let addr = udp.local_addr()?;
            match TcpListener::bind(addr) {
                Ok(t) => break (Arc::new(udp), t, addr),
                Err(e) if e.kind() == io::ErrorKind::AddrInUse && retries > 0 => retries -= 1,
                Err(e) => return Err(e),
            }
        };
        t.set_nonblocking(true)?;
        u.set_read_timeout(Some(Duration::from_millis(150)))?;
        let stop = Arc::new(AtomicBool::new(false));
        let mut threads = vec![];
        for _ in 0..8 {
            let u = u.clone();
            let stop = stop.clone();
            threads.push(thread::spawn(move || {
                let mut buf = [0; 8192];
                while !stop.load(Relaxed) {
                    if let Ok((n, from)) = u.recv_from(&mut buf) {
                        if !accept(scope, from) {
                            continue;
                        }
                        if let Some(a) = resolve(
                            &buf[..n],
                            false,
                            port != 0 && scope.is_none_or(|s| from.ip() != s.ip),
                        ) {
                            record(scope, from);
                            let _ = u.send_to(&a, from);
                        }
                    }
                }
            }))
        }
        let flag = stop.clone();
        threads.push(thread::spawn(move || {
            while !flag.load(Relaxed) {
                if let Ok((mut s, from)) = t.accept() {
                    if !accept(scope, from) {
                        continue;
                    }
                    let _ = s.set_read_timeout(Some(TIME));
                    let _ = s.set_write_timeout(Some(TIME));
                    if let Ok(q) = tcp_read(&mut s) {
                        if let Some(a) = resolve(
                            &q,
                            true,
                            port != 0 && scope.is_none_or(|s| from.ip() != s.ip),
                        ) {
                            record(scope, from);
                            let _ = tcp_write(&mut s, &a);
                        }
                    }
                } else {
                    thread::sleep(Duration::from_millis(30))
                }
            }
        }));
        Ok(Self {
            stop,
            threads,
            addr,
        })
    }
}
fn query(name: &str) -> Vec<u8> {
    let mut b = Builder::new_query(4512, true);
    b.add_question(name, false, QueryType::A, QueryClass::IN);
    b.build().unwrap()
}
pub fn check(addr: SocketAddr) -> Result<(), String> {
    let a = ask(addr, &query("example.com"), false).map_err(|e| format!("DNS unavailable: {e}"))?;
    if !Packet::parse(&a).is_ok_and(|p| {
        p.answers
            .iter()
            .any(|r| matches!(r.data,RData::A(x) if !x.0.is_unspecified()))
    }) {
        return Err("Normal lookup failed. Try a different provider.".into());
    }
    if !ask(addr, &query("doubleclick.net"), false).is_ok_and(|a| sink(&a)) {
        return Err("Ad domain was not blocked.".into());
    }
    Ok(())
}
pub fn gateway(addr: SocketAddr) -> Result<(), String> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let probe = query(&format!("p{nonce}.harbor-check.test"));
    if !ask(addr, &probe, false).is_ok_and(|a| sink(&a)) {
        return Err("No Harbor reply through Windows sharing. Retry or check DNS settings.".into());
    }
    test()
}
pub fn test() -> Result<(), String> {
    let r = Relay::bind(0).map_err(|e| e.to_string())?;
    check(r.addr)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lan_scope() {
        let s = Scope::new("192.168.70.14".parse().unwrap(), 24).unwrap();
        for host in ["192.168.70.1", "192.168.70.254"] {
            assert!(s.allows(host.parse().unwrap()))
        }
        for host in [
            "192.168.70.0",
            "192.168.70.255",
            "192.168.25.3",
            "10.0.0.1",
            "1.1.1.1",
            "::1",
        ] {
            assert!(!s.allows(host.parse().unwrap()))
        }
        assert!(Scope::new("1.1.1.1".parse().unwrap(), 24).is_none());
        assert!(Scope::new(s.ip, 0).is_none());
    }
    #[test]
    fn hulu_test_scope() {
        assert!(hulu_match("ads.hulu.com", true));
        for name in [
            "www.hulu.com",
            "hulu.com",
            "video.ads.hulu.com",
            "ads.hulu.com.test",
        ] {
            assert!(!hulu_match(name, true))
        }
        assert!(!hulu_match("ads.hulu.com", false));
    }
    #[test]
    fn local_rules() {
        for n in ["doubleclick.net", "A.DoubleClick.net"] {
            assert!(sink(&resolve(&query(n), false, false).unwrap()))
        }
        assert!(!"notdoubleclick.net"
            .strip_suffix("doubleclick.net")
            .unwrap()
            .ends_with('.'));
        for n in 0..query("example.com").len() {
            assert!(question(&query("example.com")[..n]).is_none())
        }
    }
    #[test]
    fn loopback() {
        let r = Relay::bind(0).unwrap();
        for tcp in [false, true] {
            assert!(sink(&ask(r.addr, &query("ads.roku.com"), tcp).unwrap()))
        }
    }
    #[test]
    #[ignore]
    fn counters() {
        let r = Relay::bind(53).unwrap();
        TOTAL.store(0, Relaxed);
        BLOCKED.store(0, Relaxed);
        for tcp in [true, false] {
            assert!(sink(&ask(r.addr, &query("ads.roku.com"), tcp).unwrap()));
        }
        assert!(sink(
            &ask(r.addr, &query("probe.harbor-check.test"), false).unwrap()
        ));
        assert_eq!(TOTAL.load(Relaxed), 2);
        assert_eq!(BLOCKED.load(Relaxed), 2);
    }
    #[test]
    #[ignore]
    fn providers() {
        for (i, p) in PROVIDERS.iter().enumerate() {
            PROVIDER.store(i, Relaxed);
            test().unwrap();
            println!("{} passed", p.0)
        }
        PROVIDER.store(0, Relaxed);
    }
}

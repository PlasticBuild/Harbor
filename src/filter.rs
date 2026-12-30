//! AdGuard DNS filter support for plain DNS suffixes and exact-host exceptions.
use std::{
    collections::HashSet,
    fs,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        Mutex, RwLock,
    },
    time::Duration,
};
static RULES: RwLock<Option<List>> = RwLock::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);
static INFO: Mutex<String> = Mutex::new(String::new());
const LIMIT: usize = 24 * 1024 * 1024;
const URL: &str = "https://adguardteam.github.io/AdGuardSDNSFilter/Filters/filter.txt";
#[derive(Default)]
struct List {
    block: HashSet<String>,
    allow: HashSet<String>,
    exact: HashSet<String>,
    important: HashSet<String>,
    stamp: String,
}
impl List {
    fn parse(text: &str) -> Option<Self> {
        let mut list = Self::default();
        for line in text.lines() {
            if let Some(s) = line.strip_prefix("! Last modified: ") {
                if list.stamp.is_empty() {
                    list.stamp = s.to_owned();
                }
                continue;
            }
            let (rule, allow) = if let Some(s) = line.strip_prefix("@@") {
                (s, true)
            } else {
                (line, false)
            };
            let Some(rule) = rule.strip_prefix("||") else {
                continue;
            };
            let Some((name, end)) = rule.split_once('^') else {
                continue;
            };
            if name.len() > 253
                || !name.contains('.')
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
            {
                continue;
            }
            let set = match (allow, end) {
                (true, "") => &mut list.allow,
                (true, "|") => &mut list.exact,
                (false, "") => &mut list.block,
                (false, "$important") => &mut list.important,
                _ => continue,
            };
            set.insert(name.to_ascii_lowercase());
        }
        if !text
            .lines()
            .take(5)
            .any(|l| l == "! Title: AdGuard DNS filter")
            || list.block.len() < 50000
            || list.stamp.len() < 19
            || list.stamp.as_bytes().get(10) != Some(&b'T')
            || !list.stamp.is_ascii()
            || list.stamp.len() > 40
            || list.block.contains("example.com")
        {
            return None;
        }
        Some(list)
    }
    fn matches(&self, name: &str) -> Option<bool> {
        let mut suffix = name;
        let mut hit = false;
        let mut allow = self.exact.contains(name);
        loop {
            if self.important.contains(suffix) {
                return Some(true);
            }
            allow |= self.allow.contains(suffix);
            hit |= self.block.contains(suffix);
            if let Some((_, rest)) = suffix.split_once('.') {
                suffix = rest
            } else {
                break;
            }
        }
        if allow {
            Some(false)
        } else if hit {
            Some(true)
        } else {
            None
        }
    }
}
pub fn decision(name: &str) -> Option<bool> {
    if crate::dns::PROVIDER.load(Relaxed) > 1 {
        return None;
    }
    RULES.read().ok()?.as_ref()?.matches(name)
}
pub fn status() -> String {
    if BUSY.load(Relaxed) {
        return "AdGuard DNS · Refreshing...".into();
    }
    let info = INFO.lock().unwrap();
    let list = RULES.read().unwrap();
    if let Some(l) = list.as_ref() {
        format!(
            "AdGuard · {} domains · {}{}",
            l.block.len() + l.important.len(),
            &l.stamp[..10],
            info
        )
    } else {
        format!("AdGuard · Built-in fallback{}", info)
    }
}
fn run(force: bool) -> Option<()> {
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Harbor-DNS");
    fs::create_dir_all(&dir).ok()?;
    let cache = dir.join("AdGuardDNS.txt");
    if let Ok(meta) = cache.metadata() {
        if meta.len() <= LIMIT as u64 && RULES.read().unwrap().is_none() {
            if let Ok(txt) = fs::read_to_string(&cache) {
                let parsed = List::parse(&txt);
                *RULES.write().unwrap() = parsed;
            }
        }
        if !force
            && RULES.read().unwrap().is_some()
            && meta
                .modified()
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age < Duration::from_secs(21600))
        {
            return Some(());
        }
    }
    let curl = PathBuf::from(std::env::var_os("SystemRoot")?).join("System32\\curl.exe");
    let out = Command::new(curl)
        .creation_flags(0x08000000)
        .args([
            "-q",
            "--fail",
            "--silent",
            "--proto",
            "=https",
            "--max-time",
            "60",
            "--max-filesize",
            "25165824",
            URL,
        ])
        .output()
        .ok()?;
    if !out.status.success() || out.stdout.len() > LIMIT {
        return None;
    }
    let list = List::parse(std::str::from_utf8(&out.stdout).ok()?)?;
    if RULES
        .read()
        .unwrap()
        .as_ref()
        .is_some_and(|l| l.stamp > list.stamp || list.block.len() * 4 < l.block.len() * 3)
    {
        return None;
    }
    let tmp = dir.join(format!("filter-{}.tmp", std::process::id()));
    use std::io::Write;
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)
        .ok()?;
    file.write_all(&out.stdout).ok()?;
    file.sync_all().ok()?;
    drop(file);
    fs::rename(tmp, cache).ok()?;
    *RULES.write().unwrap() = Some(list);
    Some(())
}
pub fn refresh(force: bool) {
    if BUSY.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        let result = run(force);
        *INFO.lock().unwrap() = if result.is_some() {
            String::new()
        } else {
            " · Refresh failed".into()
        };
        BUSY.store(false, Relaxed);
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exceptions() {
        let mut l = List::default();
        l.block.insert("ads.example".into());
        l.exact.insert("ok.ads.example".into());
        l.allow.insert("good.ads.example".into());
        assert_eq!(l.matches("ok.ads.example"), Some(false));
        assert_eq!(l.matches("m.ok.ads.example"), Some(true));
        assert_eq!(l.matches("m.good.ads.example"), Some(false));
        assert_eq!(l.matches("notads.example"), None);
        assert!(List::parse("bad").is_none())
    }
    #[test]
    #[ignore]
    fn official_feed() {
        run(true).unwrap();
        println!("{}", status());
        assert_eq!(
            RULES
                .read()
                .unwrap()
                .as_ref()
                .unwrap()
                .matches("doubleclick.net"),
            Some(true)
        );
    }
}

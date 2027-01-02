//! "There is a newer one": asked once a day while the app is open, kept in the app's folder, and said in its window. It installs nothing.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use fault_proxy::newer::{self, OURS, RELEASES};

/// Only for a Linux package. Source builds have no matching .deb to offer.
pub const HERE: bool = packaged_linux(cfg!(target_os = "linux"), cfg!(feature = "package-update-check"));
const fn packaged_linux(linux: bool, packaged: bool) -> bool { linux && packaged }
const DAY: u64 = 24 * 60 * 60 * 1000;

/// There while the person doesn't want to be told.
pub fn off(folder: &Path) -> PathBuf {
    folder.join("no-newer")
}

#[derive(serde::Serialize, serde::Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
struct Kept {
    asked_ms: u64,
    /// The newest there is, if it was newer than this app.
    there: Option<String>,
    /// The person pressed "Not now" for this one.
    not_now: Option<String>,
}

pub struct Newer {
    folder: PathBuf,
    releases: String,
    kept: Mutex<Kept>,
}

#[derive(serde::Serialize, Debug, PartialEq)]
pub struct News {
    version: String,
    ours: &'static str,
    /// Downloads it and asks apt to install it, in a terminal.
    command: String,
}

/// The package of a release for this kind of computer. `deb.sh` gives it this name.
fn package(version: &str) -> String {
    format!("zesty-studio_{version}_{}.deb", if cfg!(target_arch = "aarch64") { "arm64" } else { "amd64" })
}

impl Newer {
    pub fn open(folder: &Path) -> Self {
        let kept = std::fs::read(folder.join("newer.json")).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
        Self { folder: folder.to_path_buf(), releases: RELEASES.into(), kept: Mutex::new(kept) }
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// If it can't be written it is asked, or said, once more after the next start: no harm.
    fn keep(&self, change: impl FnOnce(&mut Kept)) {
        let mut kept = self.kept();
        change(&mut kept);
        let _ = std::fs::create_dir_all(&self.folder).and_then(|()| std::fs::write(self.folder.join("newer.json"), serde_json::to_vec(&*kept).unwrap_or_default()));
    }

    /// Claim today's check before yielding to the network, even if two window events arrive together.
    fn reserve(&self, now: u64) -> bool {
        let mut kept = self.kept();
        if (kept.asked_ms..kept.asked_ms.saturating_add(DAY)).contains(&now) { return false; }
        kept.asked_ms = now;
        let _ = std::fs::create_dir_all(&self.folder).and_then(|()| std::fs::write(self.folder.join("newer.json"), serde_json::to_vec(&*kept).unwrap_or_default()));
        true
    }

    /// What to say now. Asks if the last time was a day ago, also when nobody could tell then.
    async fn look(&self, now: u64) -> Option<News> {
        if off(&self.folder).exists() {
            self.keep(|k| k.asked_ms = 0); // switched on again, it asks at once
            return None;
        }
        if self.reserve(now) {
            // Without an answer, what was known stays.
            if let Ok(there) = newer::newer(&self.releases, OURS, package).await {
                self.keep(|k| k.there = there);
            }
        }
        let kept = self.kept().clone();
        // Since then this app may have become the newer one.
        let version = kept.there.filter(|v| kept.not_now.as_ref() != Some(v) && newer::higher(v, OURS))?;
        let file = package(&version);
        let command = format!("wget -O /tmp/{file} {RELEASES}/download/v{version}/{file} && sudo apt install /tmp/{file}");
        Some(News { version, ours: OURS, command })
    }
}

#[tauri::command]
pub async fn news(newer: tauri::State<'_, Newer>) -> Result<Option<News>, ()> {
    Ok(if HERE { newer.look(crate::icon::millis()).await } else { None })
}

#[tauri::command]
pub fn not_now(version: String, newer: tauri::State<'_, Newer>) {
    newer.keep(|k| k.not_now = Some(version));
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::io::{Read as _, Write as _};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn only_linux_packages_check_for_updates() {
        assert!(!packaged_linux(false, false));
        assert!(!packaged_linux(false, true));
        assert!(!packaged_linux(true, false));
        assert!(packaged_linux(true, true));
    }

    /// A made-up GitHub whose newest release is `tag`, with every file there. It counts how often it is asked for the newest.
    fn github(tag: &'static str) -> (String, Arc<AtomicUsize>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", listener.local_addr().unwrap());
        let (asked, count) = (Arc::new(AtomicUsize::new(0)), at.clone());
        let counted = asked.clone();
        std::thread::spawn(move || {
            for mut sock in listener.incoming().flatten() {
                let mut raw = [0; 2048];
                let n = sock.read(&mut raw).unwrap_or(0);
                if String::from_utf8_lossy(&raw[..n]).starts_with("HEAD /latest ") {
                    counted.fetch_add(1, Ordering::SeqCst);
                }
                let _ = sock.write_all(format!("HTTP/1.1 302 Found\r\nLocation: {count}/tag/{tag}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes());
            }
        });
        (at, asked)
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("studio-newer-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_daily_check_is_reserved_once_at_the_boundary() {
        let folder = scratch("reserve");
        let app = Newer::open(&folder);
        let start = 1_800_000_000_000;
        assert!(app.reserve(start));
        assert!(!app.reserve(start));
        assert!(!app.reserve(start + DAY - 1));
        assert!(app.reserve(start + DAY));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[tokio::test]
    async fn it_is_asked_once_a_day_and_said_until_not_now() {
        let (releases, asked) = github("v999.0.0");
        let folder = scratch("day");
        let open = || Newer { releases: releases.clone(), ..Newer::open(&folder) };
        let start = 1_800_000_000_000;
        let version = |news: Option<News>| news.map(|n| n.version);
        let first = open().look(start).await.unwrap();
        assert_eq!((first.version.as_str(), first.ours), ("999.0.0", OURS));
        let file = package("999.0.0");
        assert_eq!(first.command, format!("wget -O /tmp/{file} {RELEASES}/download/v999.0.0/{file} && sudo apt install /tmp/{file}"));
        assert_eq!(version(open().look(start + DAY - 1).await).as_deref(), Some("999.0.0"), "said again after a new start");
        assert_eq!(asked.load(Ordering::SeqCst), 1, "and not asked again");
        open().keep(|k| k.not_now = Some("999.0.0".into()));
        assert_eq!(open().look(start + DAY).await, None, "not now holds for this version, also a day later");
        assert_eq!(asked.load(Ordering::SeqCst), 2);
        open().keep(|k| k.not_now = Some("998.0.0".into()));
        assert_eq!(version(open().look(start + DAY).await).as_deref(), Some("999.0.0"), "for another it doesn't");
        open().look(start - 5 * DAY).await;
        assert_eq!(asked.load(Ordering::SeqCst), 3, "a clock put back doesn't silence it");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[tokio::test]
    async fn off_asks_nobody_and_on_again_asks_at_once() {
        let (releases, asked) = github("v999.0.0");
        let folder = scratch("off");
        let app = Newer { releases, ..Newer::open(&folder) };
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(off(&folder), "").unwrap();
        assert_eq!(app.look(5 * DAY).await, None);
        assert_eq!(asked.load(Ordering::SeqCst), 0);
        std::fs::remove_file(off(&folder)).unwrap();
        assert!(app.look(5 * DAY).await.is_some());
        std::fs::write(off(&folder), "").unwrap();
        assert_eq!(app.look(5 * DAY).await, None, "what is known already isn't said either");
        std::fs::remove_file(off(&folder)).unwrap();
        assert!(app.look(5 * DAY).await.is_some());
        assert_eq!(asked.load(Ordering::SeqCst), 2);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[tokio::test]
    async fn after_the_update_nothing_is_said_and_a_broken_file_is_no_harm() {
        let folder = scratch("after");
        let app = Newer { releases: "http://127.0.0.1:1".into(), ..Newer::open(&folder) };
        app.keep(|k| (k.asked_ms, k.there) = (DAY, Some(OURS.into())));
        assert_eq!(app.look(DAY + 1).await, None);
        app.keep(|k| (k.asked_ms, k.there) = (DAY, Some("999.0.0".into())));
        assert!(app.look(3 * DAY).await.is_some(), "nobody answered: what is known stays");
        std::fs::write(folder.join("newer.json"), "{").unwrap();
        assert_eq!(*Newer::open(&folder).kept(), Kept::default());
        std::fs::remove_dir_all(folder).unwrap();
    }
}

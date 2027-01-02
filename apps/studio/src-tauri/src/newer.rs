//! A release lookup happens only after someone presses the settings button. It reads the version number and nothing else.

use fault_proxy::newer::{self, LINUX_PACKAGE, OURS, RELEASES};

pub const ID: &str = "newer";

#[derive(serde::Serialize, Debug, PartialEq)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum News {
    Current {
        ours: &'static str,
    },
    Update {
        ours: &'static str,
        version: String,
        command: Option<String>,
    },
    Trial {
        ours: &'static str,
        latest: String,
    },
}

fn command(version: &str) -> Option<String> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    Some(format!(
        "wget -O ./{LINUX_PACKAGE} {RELEASES}/download/v{version}/{LINUX_PACKAGE} && sudo apt install ./{LINUX_PACKAGE}"
    ))
}

pub async fn check_at(releases: &str, ours: &'static str) -> Result<News, String> {
    let latest = newer::latest(releases)
        .await
        .map_err(|_| "GitHub couldn't be reached. Try again later.".to_string())?
        .ok_or_else(|| "GitHub couldn't be reached. Try again later.".to_string())?;
    Ok(if newer::higher(&latest, ours) {
        News::Update {
            ours,
            command: command(&latest),
            version: latest,
        }
    } else if newer::higher(ours, &latest) {
        News::Trial { ours, latest }
    } else {
        News::Current { ours }
    })
}

#[tauri::command]
pub async fn news() -> Result<News, String> {
    check_at(RELEASES, OURS).await
}

#[tauri::command]
pub fn open_release(version: String) -> Result<(), String> {
    if !newer::higher(&version, "0.0.0") {
        return Err("No release version to open.".into());
    }
    let url = format!("{RELEASES}/tag/v{version}");
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("open").arg(&url).spawn();
    #[cfg(target_os = "linux")]
    let result = std::process::Command::new("xdg-open").arg(&url).spawn();
    #[cfg(target_os = "windows")]
    let result = std::process::Command::new("cmd")
        .args(["/C", "start", "", &url])
        .spawn();
    result
        .map(|_| ())
        .map_err(|_| "Couldn't open the release page.".into())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::io::{Read as _, Write as _};
    use std::sync::{Arc, Mutex};

    fn github(tag: &'static str, fail: bool) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}/releases", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (log, base) = (asked.clone(), at.clone());
        std::thread::spawn(move || {
            for mut sock in listener.incoming().flatten() {
                let mut raw = [0; 2048];
                let n = sock.read(&mut raw).unwrap_or(0);
                let request = String::from_utf8_lossy(&raw[..n]).to_string();
                log.lock().unwrap().push(request);
                let response = if fail {
                    "503 Nope\r\n".to_string()
                } else {
                    format!("302 Found\r\nLocation: {base}/tag/v{tag}\r\n")
                };
                let _ = sock.write_all(
                    format!("HTTP/1.1 {response}Content-Length: 0\r\nConnection: close\r\n\r\n")
                        .as_bytes(),
                );
            }
        });
        (at, asked)
    }

    #[tokio::test]
    async fn manual_check_says_current_update_and_trial_and_sends_only_latest_request() {
        let (at, asked) = github("0.8.0", false);
        assert_eq!(
            check_at(&at, "0.8.0").await.unwrap(),
            News::Current { ours: "0.8.0" }
        );
        assert_eq!(
            check_at(&at, "0.7.2").await.unwrap(),
            News::Update {
                ours: "0.7.2",
                version: "0.8.0".into(),
                command: if cfg!(target_os = "linux") {
                    Some(format!("wget -O ./{LINUX_PACKAGE} {RELEASES}/download/v0.8.0/{LINUX_PACKAGE} && sudo apt install ./{LINUX_PACKAGE}"))
                } else {
                    None
                }
            }
        );
        assert_eq!(
            check_at(&at, "0.9.0").await.unwrap(),
            News::Trial {
                ours: "0.9.0",
                latest: "0.8.0".into()
            }
        );
        assert_eq!(asked.lock().unwrap().len(), 3);
        assert!(
            asked
                .lock()
                .unwrap()
                .iter()
                .all(|r| r.starts_with("HEAD /releases/latest "))
        );
    }

    #[tokio::test]
    async fn no_answer_or_nonsense_tag_is_an_error() {
        assert!(check_at(&github("v0.8", false).0, "0.8.0").await.is_err());
        assert!(check_at(&github("0.8.0", true).0, "0.8.0").await.is_err());
    }
}

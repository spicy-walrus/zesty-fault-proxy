//! Whether there is a newer release. Asked is only where the newest one is: GitHub answers with an address and no content. Nothing is sent about
//! anybody, and nothing is downloaded.

use std::time::Duration;

use rama::Service as _;
use rama::http::client::EasyHttpWebClient;
use rama::http::{Body, Request, Version, header};
use rama::tls::client::TlsClientConfig;

pub const RELEASES: &str = "https://github.com/spicy-walrus/zesty-fault-proxy/releases";
pub const LINUX_PACKAGE: &str = "Zesty-linux.deb";
/// The version of this program, and of the app that comes with it.
pub const OURS: &str = env!("CARGO_PKG_VERSION");

/// Whether `version` is newer than `than`. No, if one of them is no version.
pub fn higher(version: &str, than: &str) -> bool {
    matches!((semver::Version::parse(version), semver::Version::parse(than)), (Ok(a), Ok(b)) if a > b)
}

/// The newest release at `releases`, if it is newer than `ours` and really has the file that `file` names for it. An error: nobody answered.
pub async fn newer(releases: &str, ours: &str, file: impl Fn(&str) -> String) -> anyhow::Result<Option<String>> {
    let Some(version) = latest(releases).await? else { return Ok(None) };
    if !higher(&version, ours) { return Ok(None); }
    // GitHub sends whoever wants the file on to where it lies. Without the file it says 404.
    let (status, _) = head(&format!("{releases}/download/v{version}/{}", file(&version))).await?;
    Ok(matches!(status, 200 | 302).then_some(version))
}

/// The latest released version number, if GitHub answered with a version tag.
pub async fn latest(releases: &str) -> anyhow::Result<Option<String>> {
    let (_, at) = head(&format!("{releases}/latest")).await?;
    Ok(at.as_deref().and_then(|at| at.rsplit_once("/tag/v")).map(|(_, v)| v.to_string()).filter(|v| semver::Version::parse(v).is_ok()))
}

/// Status, and where it sends us. It isn't followed.
async fn head(url: &str) -> anyhow::Result<(u16, Option<String>)> {
    let scope = rama::graceful::Scope::new();
    let client = EasyHttpWebClient::connector_builder(scope.clone_weak())
        .with_default_tcp_connector()
        .with_default_dns_connector()
        .without_proxy_support()
        .with_tls_support_using_rustls_and_default_http_version(TlsClientConfig::default_http(), Version::HTTP_11)
        .with_default_http_connector::<Body>()
        .without_connection_pool()
        .build_client();
    let request = Request::builder().method("HEAD").uri(url).header(header::USER_AGENT, "zesty-fault-proxy").body(Body::empty())?;
    let answer = tokio::time::timeout(Duration::from_secs(10), client.serve(request)).await?.map_err(|e| anyhow::anyhow!("{e}"))?;
    let at = answer.headers().get(header::LOCATION).and_then(|v| std::str::from_utf8(v.as_bytes()).ok()).map(str::to_string);
    Ok((answer.status().as_u16(), at))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::io::{Read as _, Write as _};
    use std::sync::{Arc, Mutex};

    /// A made-up GitHub: `latest` leads to `tag`, and the release has these files. It writes down what it was asked.
    fn github(tag: &'static str, files: &'static [&'static str]) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}/releases", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (log, base) = (asked.clone(), at.clone());
        std::thread::spawn(move || {
            for mut sock in listener.incoming().flatten() {
                let mut raw = Vec::new();
                let mut some = [0; 1024];
                while !raw.ends_with(b"\r\n\r\n") {
                    match sock.read(&mut some) {
                        Ok(n @ 1..) => raw.extend(&some[..n]),
                        _ => break,
                    }
                }
                let request = String::from_utf8(raw).unwrap();
                let path = request.split(' ').nth(1).unwrap().to_string();
                let answer = match path.strip_prefix("/releases/") {
                    Some("latest") if tag.is_empty() => "404 Not Found\r\n".into(),
                    Some("latest") => format!("302 Found\r\nLocation: {base}/tag/{tag}\r\n"),
                    Some(file) if files.iter().any(|f| file == format!("download/{tag}/{f}")) => "302 Found\r\nLocation: https://elsewhere.example/x\r\n".into(),
                    _ => "404 Not Found\r\n".into(),
                };
                log.lock().unwrap().push(request);
                let _ = sock.write_all(format!("HTTP/1.1 {answer}Content-Length: 0\r\nConnection: close\r\n\r\n").as_bytes());
            }
        });
        (at, asked)
    }

    fn deb(_: &str) -> String {
        LINUX_PACKAGE.into()
    }

    #[test]
    fn beta_order_and_linux_download_name_match_the_build() {
        assert!(higher("0.8.0", "0.8.0-beta.1"));
        assert!(!higher("0.8.0-beta.1", "0.8.0"));
        assert!(include_str!("../.github/workflows/app.yml").contains(LINUX_PACKAGE));
    }

    #[tokio::test]
    async fn a_newer_release_is_named_only_if_its_package_is_there() {
        let (at, asked) = github("v0.10.0", &[LINUX_PACKAGE]);
        assert_eq!(newer(&at, "0.9.2", deb).await.unwrap().as_deref(), Some("0.10.0"), "by number, not by letter");
        let all = asked.lock().unwrap().join("");
        assert_eq!(all.lines().filter_map(|l| l.strip_suffix(" HTTP/1.1")).collect::<Vec<_>>(), ["HEAD /releases/latest", "HEAD /releases/download/v0.10.0/Zesty-linux.deb"], "two questions, and nothing is followed");
        assert!(!all.contains("0.9.2"), "which one asks isn't said: {all}");
        assert_eq!(newer(&at, "0.10.0", deb).await.unwrap(), None, "the same");
        assert_eq!(newer(&at, "0.11.0", deb).await.unwrap(), None, "an older one");
        assert_eq!(newer(&github("v0.10.0", &["zesty_0.10.0.dmg"]).0, "0.9.2", deb).await.unwrap(), None, "its package failed");
    }

    #[tokio::test]
    async fn what_is_no_version_or_no_answer_is_no_news() {
        for tag in ["", "v1.0", "v1.0.0$(id)", "v1.0.0;id", "v01.0.0", "v+1.0.0", "v1.0.0.0", "1.0.0"] {
            assert_eq!(newer(&github(tag, &["zesty_1.0.0.deb"]).0, "0.9.2", |_| "zesty_1.0.0.deb".into()).await.unwrap(), None, "{tag:?}");
        }
        assert!(newer("http://127.0.0.1:1/releases", "0.9.2", deb).await.is_err(), "nobody there: that is no answer, not a no");
    }

    #[tokio::test]
    async fn a_beta_tag_is_a_version_and_a_stable_release_is_newer() {
        assert_eq!(latest(&github("v0.8.0-beta.1", &[]).0).await.unwrap().as_deref(), Some("0.8.0-beta.1"));
        assert!(higher("0.8.0", "0.8.0-beta.1"));
    }

    /// `cargo test -- --ignored the_real_github`: needs a network, so by hand.
    #[tokio::test]
    #[ignore = "asks github.com"]
    async fn the_real_github_answers_as_the_made_up_one() {
        let archive = |v: &str| format!("zesty-fault-proxy-v{v}-x86_64-unknown-linux-gnu.tar.gz");
        assert!(newer(RELEASES, "0.0.1", archive).await.unwrap().is_some());
        assert_eq!(newer(RELEASES, "0.0.1", |_| "no-such-file.deb".into()).await.unwrap(), None);
        assert_eq!(newer(RELEASES, "999.0.0", archive).await.unwrap(), None);
    }
}

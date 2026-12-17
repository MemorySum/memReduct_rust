//! Update check against the GitHub releases of this repository.
//!
//! The channel decides which releases count as updates, the route decides
//! how the request reaches GitHub: directly, through an acceleration proxy,
//! or automatically, which tries GitHub first and then the proxies.

use std::time::Duration;

use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

/// The repository releases are read from.
pub const REPOSITORY: &str = "MemorySum/memReduct_rust";

/// Acceleration proxies that can stand in for GitHub, in the order they are
/// tried once the chosen one fails.
pub const PROXY_PRESETS: [&str; 3] = [
    "https://gh-proxy.com/",
    "https://gh-proxy.org/",
    "https://ghfast.top/",
];

const API: &str = "https://api.github.com";
const WEB: &str = "https://github.com";

/// Which releases count as updates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdateChannel {
    #[default]
    Stable,
    /// Prereleases as well as stable releases.
    Beta,
}

impl UpdateChannel {
    pub fn from_u8(value: u8) -> Self {
        if value == 1 { Self::Beta } else { Self::Stable }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::Stable => 0,
            Self::Beta => 1,
        }
    }
}

/// How update requests reach GitHub.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdateRoute {
    /// GitHub first, then the chosen proxy and the other built-in ones.
    #[default]
    Auto,
    Direct,
    /// Only the chosen proxy.
    Proxy,
}

impl UpdateRoute {
    pub fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::Direct,
            2 => Self::Proxy,
            _ => Self::Auto,
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::Auto => 0,
            Self::Direct => 1,
            Self::Proxy => 2,
        }
    }
}

/// A release that can be offered as an update.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// The tag as GitHub stores it, for the download page.
    pub tag: String,
    /// The tag without its `v` prefix, for comparing and for showing.
    pub version: String,
    /// The installer of the release, when it ships one.
    pub asset: Option<String>,
    /// The acceleration proxy that answered, when the request did not reach
    /// GitHub directly.
    pub via: Option<String>,
}

/// The version of a tag, without a `v` prefix or a stray leading dot.
pub fn normalize_version(tag: &str) -> String {
    tag.trim()
        .trim_start_matches(['v', 'V'])
        .trim_start_matches('.')
        .to_string()
}

/// Compare dotted numeric versions; non-numeric parts count as zero.
pub fn is_newer(latest: &str, current: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.split(['.', '-'])
            .map(|p| p.parse::<u64>().unwrap_or(0))
            .collect()
    };
    let (a, b) = (parse(latest), parse(current));
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

/// Where the update is downloaded from.
///
/// The proxies serve files, not pages, so a request that went through a
/// proxy hands out the installer itself; a request that reached GitHub
/// directly opens the release page.
pub fn download_url(release: &Release, route: UpdateRoute, proxy: &str) -> String {
    let page = format!("{WEB}/{REPOSITORY}/releases/tag/{}", release.tag);
    let via = match route {
        UpdateRoute::Direct => None,
        UpdateRoute::Proxy => Some(proxy),
        UpdateRoute::Auto => release.via.as_deref(),
    };
    match (via, &release.asset) {
        (Some(proxy), Some(asset)) => proxied(proxy, asset),
        _ => page,
    }
}

/// The newest release of the channel, or the error of the last route tried.
pub fn check(channel: UpdateChannel, route: UpdateRoute, proxy: &str) -> Result<Release, String> {
    let mut last = String::from("no route was tried");
    for base in bases(route, proxy) {
        match fetch(&base, channel) {
            Ok(mut release) => {
                release.via = base
                    .strip_suffix(API)
                    .filter(|prefix| !prefix.is_empty())
                    .map(str::to_string);
                return Ok(release);
            }
            Err(error) => last = error,
        }
    }
    Err(last)
}

/// The API roots a route tries, in order.
fn bases(route: UpdateRoute, proxy: &str) -> Vec<String> {
    match route {
        UpdateRoute::Direct => vec![API.to_string()],
        UpdateRoute::Proxy => vec![proxied(proxy, API)],
        UpdateRoute::Auto => {
            let mut bases = vec![API.to_string()];
            let chosen = proxy.trim();
            if !chosen.is_empty() {
                bases.push(proxied(chosen, API));
            }
            for preset in PROXY_PRESETS {
                if preset != chosen {
                    bases.push(proxied(preset, API));
                }
            }
            bases
        }
    }
}

fn proxied(proxy: &str, url: &str) -> String {
    let proxy = proxy.trim();
    if proxy.is_empty() {
        return url.to_string();
    }
    if proxy.ends_with('/') {
        format!("{proxy}{url}")
    } else {
        format!("{proxy}/{url}")
    }
}

fn fetch(base: &str, channel: UpdateChannel) -> Result<Release, String> {
    let url = match channel {
        UpdateChannel::Stable => format!("{base}/repos/{REPOSITORY}/releases/latest"),
        UpdateChannel::Beta => format!("{base}/repos/{REPOSITORY}/releases?per_page=30"),
    };

    let body = get(&url)?;
    let json: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    pick(&json, channel)
}

/// The release a response offers for the channel.
fn pick(json: &serde_json::Value, channel: UpdateChannel) -> Result<Release, String> {
    match channel {
        UpdateChannel::Stable => {
            let tag = json
                .get("tag_name")
                .and_then(|v| v.as_str())
                .ok_or_else(|| "response has no tag_name".to_string())?;
            Ok(release(tag, json.get("assets")))
        }
        UpdateChannel::Beta => {
            let list = json
                .as_array()
                .ok_or_else(|| "response is not a release list".to_string())?;
            let mut best: Option<&serde_json::Value> = None;
            for entry in list {
                if entry.get("draft").and_then(|v| v.as_bool()).unwrap_or(false) {
                    continue;
                }
                let Some(tag) = entry.get("tag_name").and_then(|v| v.as_str()) else {
                    continue;
                };
                let better = match best {
                    Some(current) => {
                        let current_tag = current
                            .get("tag_name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        is_newer(&normalize_version(tag), &normalize_version(current_tag))
                    }
                    None => true,
                };
                if better {
                    best = Some(entry);
                }
            }
            let entry = best.ok_or_else(|| "the repository has no releases".to_string())?;
            let tag = entry
                .get("tag_name")
                .and_then(|v| v.as_str())
                .ok_or_else(|| "response has no tag_name".to_string())?;
            Ok(release(tag, entry.get("assets")))
        }
    }
}

fn release(tag: &str, assets: Option<&serde_json::Value>) -> Release {
    Release {
        tag: tag.to_string(),
        version: normalize_version(tag),
        asset: asset_url(assets),
        via: None,
    }
}

/// The installer of a release, when it ships one.
fn asset_url(assets: Option<&serde_json::Value>) -> Option<String> {
    let list = assets?.as_array()?;
    let url = |entry: &serde_json::Value| {
        entry
            .get("browser_download_url")
            .and_then(|v| v.as_str())
            .map(str::to_string)
    };
    let name = |entry: &serde_json::Value| {
        entry
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase()
    };

    list.iter()
        .find(|entry| name(entry).ends_with("-win64-setup.exe"))
        .and_then(url)
        .or_else(|| {
            list.iter()
                .find(|entry| name(entry).ends_with(".exe"))
                .and_then(url)
        })
}

fn get(url: &str) -> Result<String, String> {
    // ureq defaults to the rustls provider, which this build does not enable;
    // without an explicit provider an https request panics before connecting.
    // The roots have to be the platform's too: ureq otherwise trusts only
    // Mozilla's list, which does not cover the acceleration proxies.
    let agent = ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .new_agent();

    let mut response = agent
        .get(url)
        .header("User-Agent", concat!("memreduct-rs/", env!("CARGO_PKG_VERSION")))
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())?;

    response
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_lose_their_prefix() {
        assert_eq!(normalize_version("v0.1.2"), "0.1.2");
        assert_eq!(normalize_version("v.3.5.2"), "3.5.2");
        assert_eq!(normalize_version("0.1.2"), "0.1.2");
        assert_eq!(normalize_version("  v1.0.0  "), "1.0.0");
    }

    #[test]
    fn newer_versions_compare_higher() {
        assert!(is_newer("0.1.3", "0.1.2"));
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(!is_newer("0.1.2", "0.1.2"));
        assert!(!is_newer("0.1.1", "0.1.2"));
        assert!(is_newer("0.2.0-beta.1", "0.1.2"));
    }

    #[test]
    fn auto_tries_github_then_the_proxies() {
        let auto = bases(UpdateRoute::Auto, "https://gh-proxy.org/");
        assert_eq!(auto[0], API);
        assert_eq!(auto[1], "https://gh-proxy.org/https://api.github.com");
        assert_eq!(auto.len(), 1 + PROXY_PRESETS.len());
        assert!(auto[2..].iter().all(|base| base != &auto[1]));

        assert_eq!(bases(UpdateRoute::Direct, "https://gh-proxy.org/"), [API]);
        assert_eq!(
            bases(UpdateRoute::Proxy, "https://gh-proxy.org/"),
            ["https://gh-proxy.org/https://api.github.com"]
        );
    }

    #[test]
    fn a_proxy_without_a_slash_still_joins() {
        assert_eq!(proxied("https://example.com", API), "https://example.com/https://api.github.com");
        assert_eq!(proxied("", API), API);
    }

    #[test]
    fn the_download_url_follows_the_route() {
        let page = "https://github.com/MemorySum/memReduct_rust/releases/tag/v0.1.2";
        let asset = "https://github.com/MemorySum/memReduct_rust/releases/download/v0.1.2/memreduct-0.1.2-win64-setup.exe";
        let release = Release {
            tag: "v0.1.2".to_string(),
            version: "0.1.2".to_string(),
            asset: Some(asset.to_string()),
            via: None,
        };

        assert_eq!(download_url(&release, UpdateRoute::Direct, PROXY_PRESETS[0]), page);
        // The automatic route reached GitHub itself, so the page is fine.
        assert_eq!(download_url(&release, UpdateRoute::Auto, PROXY_PRESETS[0]), page);
        assert_eq!(
            download_url(&release, UpdateRoute::Proxy, PROXY_PRESETS[0]),
            format!("https://gh-proxy.com/{asset}")
        );

        // The automatic route fell back to a proxy, so the page would not
        // open on that network and the installer is handed out instead.
        let proxied_release = Release {
            via: Some(PROXY_PRESETS[1].to_string()),
            ..release.clone()
        };
        assert_eq!(
            download_url(&proxied_release, UpdateRoute::Auto, PROXY_PRESETS[0]),
            format!("https://gh-proxy.org/{asset}")
        );

        // Without an installer the proxy routes fall back to the page.
        let bare = Release {
            asset: None,
            ..release.clone()
        };
        assert_eq!(download_url(&bare, UpdateRoute::Proxy, PROXY_PRESETS[0]), page);
        assert_eq!(
            download_url(
                &Release { via: Some(PROXY_PRESETS[1].to_string()), ..bare.clone() },
                UpdateRoute::Auto,
                PROXY_PRESETS[0]
            ),
            page
        );
    }

    #[test]
    fn the_installer_is_picked_from_the_assets() {
        let json = serde_json::json!({
            "tag_name": "v0.1.2",
            "assets": [
                { "name": "memreduct-0.1.2-win64.zip", "browser_download_url": "https://example.com/zip" },
                { "name": "memreduct-0.1.2-win64-setup.exe", "browser_download_url": "https://example.com/setup" }
            ]
        });
        let release = pick(&json, UpdateChannel::Stable).expect("a release");
        assert_eq!(release.asset.as_deref(), Some("https://example.com/setup"));

        let none = serde_json::json!({ "tag_name": "v0.1.2" });
        assert_eq!(pick(&none, UpdateChannel::Stable).expect("a release").asset, None);
    }

    #[test]
    fn the_stable_channel_reads_the_latest_release() {
        let json = serde_json::json!({ "tag_name": "v0.1.2" });
        let release = pick(&json, UpdateChannel::Stable).expect("a release");
        assert_eq!(release.tag, "v0.1.2");
        assert_eq!(release.version, "0.1.2");
    }

    #[test]
    fn the_beta_channel_takes_the_newest_release_without_drafts() {
        let json = serde_json::json!([
            { "tag_name": "v0.1.2" },
            { "tag_name": "v0.2.0-beta.1" },
            { "tag_name": "v9.9.9", "draft": true },
            { "tag_name": "v0.1.0" }
        ]);
        let release = pick(&json, UpdateChannel::Beta).expect("a release");
        assert_eq!(release.tag, "v0.2.0-beta.1");
        assert_eq!(release.version, "0.2.0-beta.1");

        let empty = serde_json::json!([]);
        assert!(pick(&empty, UpdateChannel::Beta).is_err());
    }

    /// Reaches the real repository; run it by hand with
    /// `cargo test -p memreduct-core -- --ignored --nocapture`.
    ///
    /// A machine that cannot reach GitHub directly is expected: the
    /// automatic route has to get through on its own.
    #[test]
    #[ignore = "needs network access"]
    fn the_automatic_route_reaches_the_repository() {
        for channel in [UpdateChannel::Stable, UpdateChannel::Beta] {
            for route in [UpdateRoute::Direct, UpdateRoute::Proxy, UpdateRoute::Auto] {
                match check(channel, route, PROXY_PRESETS[0]) {
                    Ok(release) => {
                        println!(
                            "{channel:?}/{route:?}: {} ({}) via {:?}",
                            release.version, release.tag, release.via
                        );
                        if route == UpdateRoute::Auto {
                            assert!(!release.version.is_empty());
                        }
                    }
                    Err(error) => {
                        println!("{channel:?}/{route:?}: {error}");
                        assert_ne!(route, UpdateRoute::Auto, "the automatic route failed");
                    }
                }
            }
        }
    }
}
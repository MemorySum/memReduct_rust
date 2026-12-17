//! Optional update check against a GitHub "latest release" endpoint.

use std::time::Duration;

use ureq::tls::{TlsConfig, TlsProvider};

/// Fetch the latest release tag, without a leading `v`.
pub fn latest_version(url: &str) -> Result<String, String> {
    // ureq defaults to the rustls provider, which this build does not enable;
    // without an explicit provider an https request panics before connecting.
    let agent = ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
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

    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;

    let json: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    json.get("tag_name")
        .and_then(|v| v.as_str())
        .map(|s| s.trim_start_matches('v').to_string())
        .ok_or_else(|| "response has no tag_name".to_string())
}

/// Compare dotted numeric versions; non-numeric parts compare as text.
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

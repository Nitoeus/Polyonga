//! Finds releases on GitHub, downloads the installer and checks its SHA-256 hash.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MAX_DOWNLOAD: u64 = 300 * 1024 * 1024;
const HASHES: &str = "SHA256SUMS.txt";

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    url: String,
    sha256: String,
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
    /// `sha256:...`, computed by GitHub.
    digest: Option<String>,
}

fn version_number(text: &str) -> Option<[u64; 3]> {
    let core = text.trim_start_matches('v').split(['-', '+']).next()?;
    let mut parts = core.split('.').map(str::parse);
    let mut next = || parts.next().unwrap_or(Ok(0)).ok();
    Some([next()?, next()?, next()?])
}

/// Name of the installer inside a release.
pub fn setup_name(version: &str) -> String {
    format!("Polyonga-{version}-Setup.exe")
}

fn get(url: &str) -> Result<ureq::Body, ureq::Error> {
    let config = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(Duration::from_secs(20)))
        .user_agent("polyonga");
    let agent: ureq::Agent = config.build().into();
    Ok(agent.get(url).call()?.into_body())
}

fn offline(e: impl std::fmt::Display) -> String {
    format!("could not reach GitHub: {e}")
}

/// Finds a release that is newer than `current`.
pub fn find_release(api: &str, repo: &str, current: &str) -> Result<Option<Release>, String> {
    let mut body = match get(&format!("{api}/repos/{repo}/releases/latest")) {
        Ok(body) => body,
        // Nothing was released yet.
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        Err(e) => return Err(offline(e)),
    };
    let release: ApiRelease = body.read_json().map_err(|e| format!("GitHub sent an unexpected answer: {e}"))?;
    let number = version_number(&release.tag_name);
    let Some([major, minor, patch]) = number.filter(|n| Some(*n) > version_number(current)) else { return Ok(None) };
    // Built from the numbers, because the name also becomes a file name.
    let version = format!("{major}.{minor}.{patch}");
    let name = setup_name(&version);
    let asset = |name: &str| release.assets.iter().find(|a| a.name == name);
    let setup = asset(&name).ok_or_else(|| format!("release {version} has no {name}"))?;
    let sha256 = match setup.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")) {
        Some(digest) => digest.to_owned(),
        None => {
            let missing = "the release has no SHA-256 hash, so it cannot be checked";
            let list = asset(HASHES).ok_or(missing)?;
            let text = get(&list.browser_download_url).and_then(|mut b| b.read_to_string()).map_err(offline)?;
            hash_of(&text, &name).ok_or(missing)?
        }
    };
    Ok(Some(Release {
        version,
        notes: release.body.unwrap_or_default(),
        url: setup.browser_download_url.clone(),
        sha256: sha256.to_lowercase(),
    }))
}

/// Reads lines such as `<hash> *<file>`.
fn hash_of(list: &str, file: &str) -> Option<String> {
    let mut lines = list.lines().filter_map(|l| l.trim().split_once(char::is_whitespace));
    lines.find(|(_, name)| name.trim().trim_start_matches('*') == file).map(|(hash, _)| hash.to_owned())
}

/// Downloads the installer into `folder`. Nothing is written when the hash is wrong.
pub fn download(release: &Release, folder: &Path, mut progress: impl FnMut(f32)) -> Result<PathBuf, String> {
    let body = get(&release.url).map_err(offline)?;
    let total = body.content_length().unwrap_or(0);
    let mut reader = body.into_with_config().limit(MAX_DOWNLOAD).reader();
    let mut bytes = Vec::with_capacity(total.min(MAX_DOWNLOAD) as usize);
    let mut chunk = vec![0; 128 * 1024];
    loop {
        let count = reader.read(&mut chunk).map_err(|e| format!("the download stopped: {e}"))?;
        if count == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..count]);
        if total > 0 {
            progress(bytes.len() as f32 / total as f32);
        }
    }
    let hash: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if hash != release.sha256 {
        return Err("the downloaded file is damaged or was changed; nothing was installed".into());
    }
    let path = folder.join(setup_name(&release.version));
    let write = || {
        std::fs::create_dir_all(folder)?;
        std::fs::write(&path, &bytes)
    };
    write().map_err(|e| format!("could not save the update: {e}"))?;
    Ok(path)
}

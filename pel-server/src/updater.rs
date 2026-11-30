//! Self-update from GitHub Releases. The release carries one executable per
//! platform plus a `checksums.txt` file with SHA-256 sums.

use anyhow::{anyhow, Context, Result};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const REPO: &str = "mrsdigi/PEL";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub version: String,
    pub asset_name: String,
    pub url: String,
    pub notes: String,
}

#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    body: Option<String>,
    assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
}

fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(concat!("pel-updater/", env!("CARGO_PKG_VERSION")))
        .build()?)
}

/// Platform-specific release asset name, matching the GitHub Actions workflow.
pub fn asset_name() -> String {
    let os = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };
    let arch = if cfg!(target_arch = "x86_64") {
        "x86_64"
    } else if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        std::env::consts::ARCH
    };
    let ext = if cfg!(target_os = "windows") { ".exe" } else { "" };
    format!("pel-{}-{}{}", os, arch, ext)
}

/// Check GitHub for a newer release. Returns `None` when already up to date.
pub async fn check() -> Result<Option<UpdateInfo>> {
    let response = client()?
        .get(format!("https://api.github.com/repos/{}/releases/latest", REPO))
        .send()
        .await?;
    // A private/new repository or one without releases returns 404.
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let release: Release = response
        .error_for_status()
        .context("GitHub release check failed")?
        .json()
        .await?;

    let latest = release.tag_name.trim_start_matches('v').to_string();
    let current = env!("CARGO_PKG_VERSION");
    let newer = match (Version::parse(&latest), Version::parse(current)) {
        (Ok(a), Ok(b)) => a > b,
        _ => latest != current,
    };
    if !newer {
        return Ok(None);
    }

    let name = asset_name();
    let asset = release
        .assets
        .iter()
        .find(|a| a.name == name)
        .ok_or_else(|| anyhow!("release {} has no asset {}", release.tag_name, name))?;

    Ok(Some(UpdateInfo {
        version: latest,
        asset_name: name,
        url: asset.browser_download_url.clone(),
        notes: release.body.unwrap_or_default(),
    }))
}

/// Download the release, verify its checksum, replace the running executable
/// and restart. The caller should exit the process after this returns.
pub async fn download_and_install(info: &UpdateInfo) -> Result<()> {
    let http = client()?;
    let bytes = http
        .get(&info.url)
        .send()
        .await?
        .error_for_status()
        .context("download failed")?
        .bytes()
        .await?;

    // Verify SHA-256 when the release publishes checksums.txt.
    if let Some((prefix, _)) = info.url.rsplit_once('/') {
        let checksum_url = format!("{}/checksums.txt", prefix);
        if let Ok(response) = http.get(checksum_url).send().await {
            if let Ok(text) = response.error_for_status() {
                if let Ok(text) = text.text().await {
                    let expected = text
                        .lines()
                        .find_map(|line| {
                            let (hash, name) = line.split_once(' ')?;
                            (name.trim() == info.asset_name).then_some(hash.trim())
                        })
                        .ok_or_else(|| anyhow!("checksum not found for {}", info.asset_name))?;
                    let actual = hex::encode(Sha256::digest(&bytes));
                    if !actual.eq_ignore_ascii_case(expected) {
                        return Err(anyhow!("checksum mismatch: expected {}, got {}", expected, actual));
                    }
                }
            }
        }
    }

    let current = std::env::current_exe().context("cannot locate current executable")?;
    let new_path = if cfg!(target_os = "windows") {
        current.with_file_name(format!("{}.new", current.file_name().unwrap_or_default().to_string_lossy()))
    } else {
        current.with_file_name(format!("{}.new", current.file_name().unwrap_or_default().to_string_lossy()))
    };
    tokio::fs::write(&new_path, &bytes).await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&new_path, std::fs::Permissions::from_mode(0o755))?;
    }

    let current_s = current.to_string_lossy().to_string();
    let new_s = new_path.to_string_lossy().to_string();
    #[cfg(target_os = "windows")]
    {
        // Wait for this process to exit before replacing the running exe.
        let script = format!(
            "ping -n 2 127.0.0.1 >nul & move /Y \"{}\" \"{}.old\" & move /Y \"{}\" \"{}\" & start \"\" \"{}\"",
            current_s, current_s, new_s, current_s, current_s
        );
        use std::os::windows::process::CommandExt;
        let mut cmd = std::process::Command::new("cmd");
        cmd.arg("/C");
        // raw_arg keeps the inner quotes intact for cmd.exe; normal arg
        // escaping would turn them into literal \" and break the paths.
        cmd.raw_arg(&script);
        cmd.spawn()?;
    }
    #[cfg(not(target_os = "windows"))]
    {
        let script = format!(
            "sleep 1; mv -f \"{}\" \"{}.old\"; mv -f \"{}\" \"{}\"; chmod +x \"{}\"; exec \"{}\"",
            current_s, current_s, new_s, current_s, current_s, current_s
        );
        std::process::Command::new("sh").args(["-c", &script]).spawn()?;
    }

    Ok(())
}

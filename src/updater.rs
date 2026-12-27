//! Lightweight GitHub release checker and updater (zero extra crate dependencies).
//!
//! Uses the OS `curl` binary (pre-installed on Linux, macOS, and Windows 10/11)
//! on a background thread so startup is never blocked and offline environments
//! degrade quietly. Downloaded packages are verified against `SHA256SUMS.txt`
//! using a small pure-Rust SHA-256 implementation before launching an installer
//! or replacing an AppImage.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPO: &str = "franticnick/loomtrak";
/// Static CDN-backed manifest uploaded with each GitHub release (no REST API quota).
pub const LATEST_MANIFEST_URL: &str =
    "https://github.com/franticnick/loomtrak/releases/latest/download/latest.json";
/// Fallback for releases published before `latest.json` existed.
pub const LATEST_API_URL: &str =
    "https://api.github.com/repos/franticnick/loomtrak/releases/latest";
pub const RELEASES_PAGE_URL: &str = "https://github.com/franticnick/loomtrak/releases/latest";
/// Minimum interval between automatic startup update checks (24 hours).
pub const AUTO_CHECK_INTERVAL_SECS: u64 = 24 * 60 * 60;

/// True when an automatic startup check is due based on the last check time.
pub fn should_auto_check(last_check_secs: Option<u64>, now_secs: u64) -> bool {
    match last_check_secs {
        None => true,
        Some(prev) => now_secs.saturating_sub(prev) >= AUTO_CHECK_INTERVAL_SECS,
    }
}

pub fn now_unix_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateAsset {
    pub name: String,
    pub download_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag: String,
    pub html_url: String,
    pub asset: Option<UpdateAsset>,
    pub sha256_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadedUpdate {
    pub tag: String,
    pub path: PathBuf,
    pub sha256_verified: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallOutcome {
    ReplacedRestartNeeded { path: PathBuf },
    InstallerLaunched { path: PathBuf },
    OpenedPackage { path: PathBuf },
    ReadyManual { path: PathBuf, hint: String },
}

/// Parse a semver-ish string like `"v1.0.4"` or `"1.0.4"` into `(major, minor, patch)`.
pub fn parse_version(s: &str) -> Option<(u32, u32, u32)> {
    let trimmed = s.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    Some((major, minor, patch))
}

/// True when `latest` is strictly newer than `current`.
pub fn is_newer_version(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

/// Pick the best GitHub release asset for the current OS, architecture, and install type.
pub fn select_asset_for(
    assets: &[UpdateAsset],
    os: &str,
    arch: &str,
    is_appimage: bool,
) -> Option<UpdateAsset> {
    let lower = |a: &UpdateAsset| a.name.to_ascii_lowercase();
    let is_arm64 = matches!(arch, "aarch64" | "arm64");
    match os {
        "windows" => assets
            .iter()
            .find(|a| {
                let n = lower(a);
                n.contains("windows") && n.ends_with(".exe")
            })
            .or_else(|| {
                assets.iter().find(|a| {
                    let n = lower(a);
                    n.contains("windows") && n.ends_with(".zip")
                })
            })
            .cloned(),
        "macos" => assets
            .iter()
            .find(|a| {
                let n = lower(a);
                n.contains("macos") && n.ends_with(".dmg")
            })
            .or_else(|| {
                assets.iter().find(|a| {
                    let n = lower(a);
                    n.contains("macos") && n.ends_with(".zip")
                })
            })
            .cloned(),
        "linux" => {
            if is_appimage {
                if let Some(a) = assets.iter().find(|a| {
                    let n = lower(a);
                    n.ends_with(".appimage")
                        && if is_arm64 {
                            n.contains("arm64") || n.contains("aarch64")
                        } else {
                            !n.contains("arm64") && !n.contains("aarch64")
                        }
                }) {
                    return Some(a.clone());
                }
            }
            let arch_match = |n: &str| {
                if is_arm64 {
                    n.contains("arm64") || n.contains("aarch64")
                } else {
                    n.contains("amd64") || n.contains("x86_64")
                }
            };
            assets
                .iter()
                .find(|a| {
                    let n = lower(a);
                    n.ends_with(".deb") && arch_match(&n)
                })
                .or_else(|| {
                    assets.iter().find(|a| {
                        let n = lower(a);
                        n.ends_with(".pkg.tar.zst") && arch_match(&n)
                    })
                })
                .or_else(|| {
                    assets.iter().find(|a| {
                        let n = lower(a);
                        n.ends_with(".tar.gz") && n.contains("linux") && arch_match(&n)
                    })
                })
                .cloned()
        }
        _ => None,
    }
}

/// Extract the fields LoomTrak needs from GitHub's `/releases/latest` JSON payload.
pub fn parse_release_json(json: &str) -> Option<ReleaseInfo> {
    parse_release_json_for(
        json,
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::env::var_os("APPIMAGE").is_some(),
    )
}

pub fn parse_release_json_for(
    json: &str,
    os: &str,
    arch: &str,
    is_appimage: bool,
) -> Option<ReleaseInfo> {
    let tag = extract_top_level_string(json, "tag_name")?;
    let html_url =
        extract_top_level_string(json, "html_url").unwrap_or_else(|| RELEASES_PAGE_URL.to_string());
    let assets = extract_assets(json);
    let sha256_url = assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
        .map(|a| a.download_url.clone());
    let asset = select_asset_for(&assets, os, arch, is_appimage);
    Some(ReleaseInfo {
        tag,
        html_url,
        asset,
        sha256_url,
    })
}

fn curl_cmd() -> &'static str {
    #[cfg(windows)]
    {
        "curl.exe"
    }
    #[cfg(not(windows))]
    {
        "curl"
    }
}

/// Check GitHub for the latest LoomTrak release (blocking; call on a worker thread).
/// Prefers the CDN-cached static `latest.json` release asset (no REST API quota)
/// and falls back to GitHub's `/releases/latest` API for older releases.
pub fn check_latest_release() -> Result<ReleaseInfo, String> {
    if let Ok(info) = fetch_release_json(LATEST_MANIFEST_URL, false) {
        return Ok(info);
    }
    fetch_release_json(LATEST_API_URL, true)
}

fn fetch_release_json(url: &str, github_api: bool) -> Result<ReleaseInfo, String> {
    let ua = format!("LoomTrak/{CURRENT_VERSION}");
    let mut cmd = Command::new(curl_cmd());
    cmd.args([
        "--silent",
        "--show-error",
        "--fail",
        "--location",
        "--max-time",
        "8",
    ]);
    if github_api {
        cmd.args(["-H", "Accept: application/vnd.github+json"]);
    }
    cmd.args(["-H", &format!("User-Agent: {ua}"), url]);
    let output = cmd
        .output()
        .map_err(|e| format!("could not run curl to check updates: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if err.is_empty() {
            format!("update check failed ({})", output.status)
        } else {
            err
        });
    }
    let body = String::from_utf8_lossy(&output.stdout);
    parse_release_json(&body).ok_or_else(|| "could not parse GitHub release metadata".to_string())
}

/// Directory where downloaded update installers/packages are saved.
pub fn update_download_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let dl = PathBuf::from(profile).join("Downloads");
        if dl.is_dir() {
            return dl;
        }
    }
    #[cfg(not(target_os = "windows"))]
    if let Some(home) = std::env::var_os("HOME") {
        let dl = PathBuf::from(home).join("Downloads");
        if dl.is_dir() {
            return dl;
        }
    }
    std::env::temp_dir().join("loomtrak-update")
}

/// Download the selected release asset and verify its SHA-256 against
/// `SHA256SUMS.txt` when available.
pub fn download_and_verify(
    info: &ReleaseInfo,
    dest_dir: &Path,
) -> Result<DownloadedUpdate, String> {
    let Some(asset) = info.asset.as_ref() else {
        return Err("no matching installer found for this platform".to_string());
    };
    if !asset.download_url.starts_with("https://") {
        return Err("refusing to download an update over a non-HTTPS URL".to_string());
    }
    let Some(sums_url) = info.sha256_url.as_deref() else {
        return Err(
            "release has no SHA256SUMS.txt; refusing to install an unverified update".to_string(),
        );
    };
    if !sums_url.starts_with("https://") {
        return Err("refusing to fetch checksums over a non-HTTPS URL".to_string());
    }
    fs::create_dir_all(dest_dir).map_err(|e| format!("cannot create download folder: {e}"))?;
    let safe_name = Path::new(&asset.name)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "invalid release asset filename".to_string())?;
    let dest = dest_dir.join(safe_name);
    let tmp = dest_dir.join(format!(".{safe_name}.part"));
    let ua = format!("LoomTrak/{CURRENT_VERSION}");
    let out = Command::new(curl_cmd())
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--max-time",
            "180",
            "-H",
            &format!("User-Agent: {ua}"),
            "-o",
        ])
        .arg(&tmp)
        .arg(&asset.download_url)
        .output()
        .map_err(|e| format!("could not run curl to download update: {e}"))?;
    if !out.status.success() {
        let _ = fs::remove_file(&tmp);
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "download failed".to_string()
        } else {
            err
        });
    }
    let bytes = fs::read(&tmp).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("cannot read downloaded update: {e}")
    })?;
    if bytes.is_empty() {
        let _ = fs::remove_file(&tmp);
        return Err("downloaded update file was empty".to_string());
    }
    let sums_out = match Command::new(curl_cmd())
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--max-time",
            "15",
            "-H",
            &format!("User-Agent: {ua}"),
            sums_url,
        ])
        .output()
    {
        Ok(out) => out,
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            return Err(format!("could not fetch update checksums: {e}"));
        }
    };
    if !sums_out.status.success() {
        let _ = fs::remove_file(&tmp);
        let err = String::from_utf8_lossy(&sums_out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "could not fetch update checksums".to_string()
        } else {
            err
        });
    }
    let sums_txt = String::from_utf8_lossy(&sums_out.stdout);
    let Some(expected) = find_sha256_entry(&sums_txt, safe_name) else {
        let _ = fs::remove_file(&tmp);
        return Err(format!(
            "SHA256SUMS.txt has no checksum for {safe_name}; refusing unverified update"
        ));
    };
    let actual = sha256_hex(&bytes);
    if !actual.eq_ignore_ascii_case(&expected) {
        let _ = fs::remove_file(&tmp);
        return Err(format!(
            "SHA-256 mismatch for {safe_name} (expected {expected}, got {actual})"
        ));
    }
    fs::rename(&tmp, &dest).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("cannot save downloaded update: {e}")
    })?;
    Ok(DownloadedUpdate {
        tag: info.tag.clone(),
        path: dest,
        sha256_verified: true,
    })
}

/// Apply or launch the downloaded update according to platform conventions.
pub fn install_or_open(update: &DownloadedUpdate) -> Result<InstallOutcome, String> {
    let path = update.path.clone();
    let lower = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    #[cfg(target_os = "linux")]
    if lower.ends_with(".appimage") {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&path)
            .map_err(|e| format!("cannot stat AppImage: {e}"))?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&path, perms).map_err(|e| format!("chmod AppImage failed: {e}"))?;
        if let Some(cur) = std::env::var_os("APPIMAGE").map(PathBuf::from) {
            let staged = cur.with_extension("AppImage.new");
            fs::copy(&path, &staged).map_err(|e| format!("cannot stage AppImage update: {e}"))?;
            let mut sp = fs::metadata(&staged)
                .map_err(|e| format!("cannot stat staged AppImage: {e}"))?
                .permissions();
            sp.set_mode(0o755);
            let _ = fs::set_permissions(&staged, sp);
            fs::rename(&staged, &cur).map_err(|e| {
                let _ = fs::remove_file(&staged);
                format!("cannot replace AppImage: {e}")
            })?;
            return Ok(InstallOutcome::ReplacedRestartNeeded { path: cur });
        }
    }

    #[cfg(target_os = "linux")]
    if lower.ends_with(".deb") {
        // Prefer GDebi GUI on Linux Mint/Debian/Ubuntu (so a `.deb` opens the
        // graphical package installer directly instead of an archive manager),
        // then fall back to the desktop MIME handler via `xdg-open`.
        if Command::new("gdebi-gtk").arg(&path).spawn().is_ok()
            || Command::new("xdg-open").arg(&path).spawn().is_ok()
        {
            return Ok(InstallOutcome::OpenedPackage { path });
        }
    }

    #[cfg(target_os = "windows")]
    if lower.ends_with(".exe") {
        Command::new(&path)
            .spawn()
            .map_err(|e| format!("could not launch installer: {e}"))?;
        return Ok(InstallOutcome::InstallerLaunched { path });
    }

    #[cfg(target_os = "macos")]
    if lower.ends_with(".dmg") {
        Command::new("open")
            .arg(&path)
            .spawn()
            .map_err(|e| format!("could not open disk image: {e}"))?;
        return Ok(InstallOutcome::OpenedPackage { path });
    }

    let hint = if lower.ends_with(".deb") {
        format!("sudo dpkg -i \"{}\"", path.display())
    } else if lower.ends_with(".pkg.tar.zst") {
        format!("sudo pacman -U \"{}\"", path.display())
    } else {
        format!("Extract/open \"{}\"", path.display())
    };
    if let Some(parent) = path.parent() {
        open_path(parent);
    }
    Ok(InstallOutcome::ReadyManual { path, hint })
}

/// Open an HTTPS URL in the user's default browser (no shell expansion).
pub fn open_url(url: &str) {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("cmd").args(["/C", "start", "", url]).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}

fn open_path(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("explorer").arg(path).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(path).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(path).spawn();
    }
}

fn find_sha256_entry(sums: &str, filename: &str) -> Option<String> {
    for line in sums.lines() {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        if name == filename && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

// ---- Minimal string-aware JSON field scanner -------------------------------

fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\r' | b'\n') {
        i += 1;
    }
    i
}

fn parse_json_string(b: &[u8], start: usize) -> Option<(String, usize)> {
    if b.get(start) != Some(&b'"') {
        return None;
    }
    let mut i = start + 1;
    let mut out = String::new();
    while i < b.len() {
        match b[i] {
            b'"' => return Some((out, i + 1)),
            b'\\' => {
                i += 1;
                if i >= b.len() {
                    return None;
                }
                match b[i] {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' if i + 4 < b.len() => {
                        let hex = std::str::from_utf8(&b[i + 1..i + 5]).ok()?;
                        if let Ok(cp) = u32::from_str_radix(hex, 16) {
                            if let Some(ch) = char::from_u32(cp) {
                                out.push(ch);
                            }
                        }
                        i += 4;
                    }
                    other => out.push(other as char),
                }
                i += 1;
            }
            c => {
                let s = std::str::from_utf8(&b[i..]).ok()?;
                let ch = s.chars().next()?;
                out.push(ch);
                i += if c < 0x80 { 1 } else { ch.len_utf8() };
            }
        }
    }
    None
}

fn extract_top_level_string(json: &str, key: &str) -> Option<String> {
    let b = json.as_bytes();
    let mut i = 0;
    let mut depth = 0i32;
    while i < b.len() {
        match b[i] {
            b'{' | b'[' => {
                depth += 1;
                i += 1;
            }
            b'}' | b']' => {
                depth -= 1;
                i += 1;
            }
            b'"' => {
                let (s, next) = parse_json_string(b, i)?;
                i = skip_ws(b, next);
                if depth == 1 && s == key && b.get(i) == Some(&b':') {
                    let val_start = skip_ws(b, i + 1);
                    if let Some((val, _)) = parse_json_string(b, val_start) {
                        return Some(val);
                    }
                }
            }
            _ => i += 1,
        }
    }
    None
}

fn extract_assets(json: &str) -> Vec<UpdateAsset> {
    let b = json.as_bytes();
    let mut i = 0;
    let mut depth = 0i32;
    let mut assets_start = None;
    while i < b.len() {
        match b[i] {
            b'{' | b'[' => {
                depth += 1;
                i += 1;
            }
            b'}' | b']' => {
                depth -= 1;
                i += 1;
            }
            b'"' => {
                let Some((s, next)) = parse_json_string(b, i) else {
                    break;
                };
                i = skip_ws(b, next);
                if depth == 1 && s == "assets" && b.get(i) == Some(&b':') {
                    let arr = skip_ws(b, i + 1);
                    if b.get(arr) == Some(&b'[') {
                        assets_start = Some(arr);
                        break;
                    }
                }
            }
            _ => i += 1,
        }
    }
    let Some(mut i) = assets_start else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut cur_name: Option<String> = None;
    let mut cur_url: Option<String> = None;
    let mut obj_depth = 0i32;
    i += 1; // past '['
    while i < b.len() {
        match b[i] {
            b']' if obj_depth == 0 => break,
            b'{' => {
                obj_depth += 1;
                if obj_depth == 1 {
                    cur_name = None;
                    cur_url = None;
                }
                i += 1;
            }
            b'}' => {
                if obj_depth == 1 {
                    if let (Some(name), Some(download_url)) = (cur_name.take(), cur_url.take()) {
                        out.push(UpdateAsset { name, download_url });
                    }
                }
                obj_depth = (obj_depth - 1).max(0);
                i += 1;
            }
            b'"' => {
                let Some((s, next)) = parse_json_string(b, i) else {
                    break;
                };
                i = skip_ws(b, next);
                if obj_depth == 1 && b.get(i) == Some(&b':') {
                    let vs = skip_ws(b, i + 1);
                    if let Some((val, after)) = parse_json_string(b, vs) {
                        if s == "name" {
                            cur_name = Some(val);
                        } else if s == "browser_download_url" {
                            cur_url = Some(val);
                        }
                        i = after;
                        continue;
                    }
                }
            }
            _ => i += 1,
        }
    }
    out
}

// ---- Minimal FIPS 180-4 SHA-256 (for download checksum verification) -------

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut padded = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, val) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(val);
        }
    }
    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut out, "{word:08x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_check_respects_24h_cooldown() {
        assert!(should_auto_check(None, 1_000));
        assert!(!should_auto_check(Some(1_000), 1_000 + 3600));
        assert!(!should_auto_check(
            Some(1_000),
            1_000 + AUTO_CHECK_INTERVAL_SECS - 1
        ));
        assert!(should_auto_check(
            Some(1_000),
            1_000 + AUTO_CHECK_INTERVAL_SECS
        ));
    }

    #[test]
    fn version_comparison_handles_v_prefix_and_prerelease() {
        assert!(is_newer_version("v1.0.4", "1.0.3"));
        assert!(is_newer_version("1.1.0", "1.0.9"));
        assert!(is_newer_version("v2.0.0", "1.9.9"));
        assert!(!is_newer_version("v1.0.3", "1.0.3"));
        assert!(!is_newer_version("1.0.2", "1.0.3"));
        assert!(!is_newer_version("bad", "1.0.3"));
    }

    #[test]
    fn parses_github_release_json_and_picks_platform_asset() {
        let json = r#"{
            "tag_name": "v1.1.0",
            "html_url": "https://github.com/franticnick/loomtrak/releases/tag/v1.1.0",
            "assets": [
                {"name": "loomtrak-1.1.0-linux-amd64.deb", "browser_download_url": "https://example/l.deb"},
                {"name": "loomtrak-1.1.0-x86_64.AppImage", "browser_download_url": "https://example/l.AppImage"},
                {"name": "loomtrak-1.1.0-windows-x86_64-setup.exe", "browser_download_url": "https://example/l.exe"},
                {"name": "loomtrak-1.1.0-macos-universal.dmg", "browser_download_url": "https://example/l.dmg"},
                {"name": "SHA256SUMS.txt", "browser_download_url": "https://example/SHA256SUMS.txt"}
            ]
        }"#;
        let lin_deb = parse_release_json_for(json, "linux", "x86_64", false).unwrap();
        assert_eq!(lin_deb.tag, "v1.1.0");
        assert_eq!(
            lin_deb.asset.unwrap().name,
            "loomtrak-1.1.0-linux-amd64.deb"
        );
        assert_eq!(
            lin_deb.sha256_url.as_deref(),
            Some("https://example/SHA256SUMS.txt")
        );

        let lin_app = parse_release_json_for(json, "linux", "x86_64", true).unwrap();
        assert_eq!(
            lin_app.asset.unwrap().name,
            "loomtrak-1.1.0-x86_64.AppImage"
        );

        let win = parse_release_json_for(json, "windows", "x86_64", false).unwrap();
        assert_eq!(
            win.asset.unwrap().name,
            "loomtrak-1.1.0-windows-x86_64-setup.exe"
        );

        let mac = parse_release_json_for(json, "macos", "aarch64", false).unwrap();
        assert_eq!(
            mac.asset.unwrap().name,
            "loomtrak-1.1.0-macos-universal.dmg"
        );
    }

    #[test]
    fn sha256_matches_standard_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn sha256sums_lookup_ignores_binary_marker() {
        let txt =
            "deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef  *loomtrak.exe\n";
        assert_eq!(
            find_sha256_entry(txt, "loomtrak.exe").as_deref(),
            Some("deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef")
        );
    }
}

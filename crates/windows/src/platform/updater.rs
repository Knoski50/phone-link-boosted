use mobsync::update::{self, Manifest};
use semver::Version;
use serde::Deserialize;
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Threading::{OpenProcess, WaitForSingleObject},
};

use std::sync::atomic::{AtomicU64, Ordering};

static RATE_LIMIT_UNTIL: AtomicU64 = AtomicU64::new(0);

fn epoch() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const TARGET: &str = "windows-x64";
const INSTALLER: &str = "MobSync-windows-x64-setup.exe";
const MANIFEST: &str = "MobSync-windows-x64-manifest.json";
const SIGNATURE: &str = "MobSync-windows-x64-manifest.sig";

#[derive(Clone)]
pub struct Offer {
    pub version: String,
    pub notes: String,
    manifest: Vec<u8>,
    signature: Vec<u8>,
    base: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

fn repository() -> Result<String, String> {
    let value = std::env::var("MOBSYNC_RELEASE_REPO")
        .ok()
        .or_else(|| {
            option_env!("MOBSYNC_RELEASE_REPO")
                .filter(|repo| !repo.is_empty())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "Knoski50/phone-link-boosted".into());
    if !update::valid_repository(&value) {
        return Err("GitHub Releases is not configured.".into());
    }
    Ok(value)
}

fn key() -> Result<[u8; 32], String> {
    Some(
        option_env!("MOBSYNC_UPDATE_PUBLIC_KEY")
            .filter(|key| !key.is_empty())
            .unwrap_or_else(|| include_str!("../../../../packaging/update-public-key.hex").trim()),
    )
    .and_then(|key| hex::decode(key).ok())
    .and_then(|bytes| bytes.try_into().ok())
    .ok_or_else(|| "This build has no trusted release signing key.".into())
}

fn verify(bytes: &[u8], sig: &[u8]) -> Result<Manifest, String> {
    update::verify_manifest(
        bytes,
        sig,
        &key()?,
        &Version::parse(CURRENT).unwrap(),
        TARGET,
    )
    .map_err(str::to_owned)
}

fn agent(limit: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .http_status_as_error(false)
        .max_redirects(4)
        .timeout_global(Some(Duration::from_secs(limit)))
        .timeout_connect(Some(Duration::from_secs(12)))
        .build()
        .into()
}

fn request(agent: &ureq::Agent, url: &str) -> Result<ureq::Body, String> {
    const RATE_LIMITED: &str = "GitHub has limited update requests. Try again later.";
    if epoch() < RATE_LIMIT_UNTIL.load(Ordering::Relaxed) {
        return Err(RATE_LIMITED.into());
    }
    let response = agent
        .get(url)
        .header("User-Agent", concat!("MobSync/", env!("CARGO_PKG_VERSION")))
        .call()
        .map_err(|_| "The update server could not be reached.")?;
    let header = |name| {
        response
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
    };
    let code = response.status().as_u16();
    if code == 429
        || (code == 403
            && (header("x-ratelimit-remaining") == Some("0") || header("retry-after").is_some()))
    {
        let now = epoch();
        let wait = header("retry-after")
            .and_then(|value| value.parse::<u64>().ok())
            .or_else(|| {
                header("x-ratelimit-reset")
                    .and_then(|value| value.parse::<u64>().ok())
                    .map(|reset| reset.saturating_sub(now))
            })
            .unwrap_or(900)
            .clamp(60, 86_400);
        RATE_LIMIT_UNTIL.store(now.saturating_add(wait), Ordering::Relaxed);
        return Err(RATE_LIMITED.into());
    }
    if code == 404 {
        return Err("No release or release asset is available.".into());
    }
    if !response.status().is_success() {
        return Err("Unexpected release server response.".into());
    }
    Ok(response.into_body())
}

fn small(agent: &ureq::Agent, url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    request(agent, url)?
        .into_reader()
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Could not read release metadata.")?;
    if bytes.len() as u64 > limit {
        return Err("Release metadata is too large.".into());
    }
    Ok(bytes)
}

pub fn check() -> Result<Option<Offer>, String> {
    let repo = repository()?;
    key()?;
    let agent = agent(25);
    let raw = small(
        &agent,
        &format!("https://api.github.com/repos/{repo}/releases/latest"),
        512 * 1024,
    )?;
    let release: Release =
        serde_json::from_slice(&raw).map_err(|_| "Invalid GitHub release response.")?;
    let version = release
        .tag_name
        .strip_prefix('v')
        .and_then(|tag| Version::parse(tag).ok())
        .ok_or("Unexpected GitHub release tag.")?;
    if release.draft
        || release.prerelease
        || !version.pre.is_empty()
        || !version.build.is_empty()
        || version <= Version::parse(CURRENT).unwrap()
    {
        return Ok(None);
    }
    let base = format!("https://github.com/{repo}/releases/download/v{version}");
    let manifest = small(&agent, &format!("{base}/{MANIFEST}"), update::MAX_MANIFEST)?;
    let signature = small(&agent, &format!("{base}/{SIGNATURE}"), 64)?;
    let parsed = verify(&manifest, &signature)?;
    if parsed.version != version {
        return Err("Release version does not match the signed manifest.".into());
    }
    Ok(Some(Offer {
        version: version.to_string(),
        notes: parsed.notes,
        manifest,
        signature,
        base,
    }))
}

pub fn download(
    root: &Path,
    offer: Offer,
    mut progress: impl FnMut(u32),
) -> Result<PathBuf, String> {
    let parsed = verify(&offer.manifest, &offer.signature)?;
    let mut random = [0; 16];
    getrandom::getrandom(&mut random).map_err(|_| "Cannot create a secure update directory.")?;
    let directory = root.join(format!("update-{}", hex::encode(random)));
    fs::create_dir(&directory).map_err(|_| "Cannot create the update directory.")?;
    let result = (|| -> Result<(), String> {
        let body = request(&agent(300), &format!("{}/{INSTALLER}", offer.base))?;
        let file = fs::File::create(directory.join(INSTALLER))
            .map_err(|_| "Cannot create the installer file.")?;
        let mut last = 0;
        update::stream_verified(body.into_reader(), &file, &parsed, |received| {
            let percent = (received * 100 / parsed.size) as u32;
            if percent != last {
                last = percent;
                progress(percent);
            }
        })
        .map_err(|_| "Installer download or integrity verification failed.")?;
        file.sync_all()
            .map_err(|_| "Could not save the verified installer.")?;
        fs::write(directory.join(MANIFEST), offer.manifest)
            .map_err(|_| "Could not save the manifest.")?;
        fs::write(directory.join(SIGNATURE), offer.signature)
            .map_err(|_| "Could not save the signature.")?;
        fs::copy(
            std::env::current_exe().map_err(|_| "Could not locate MobSync.")?,
            directory.join("apply.exe"),
        )
        .map_err(|_| "Could not stage the update process.")?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&directory);
        return Err(error);
    }
    Ok(directory)
}

pub fn installed_exe(root: &Path) -> PathBuf {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let mut path = [0_u16; 1024];
    let mut size = std::mem::size_of_val(&path) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            super::wide("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\MobSync")
                .as_ptr(),
            super::wide("InstallLocation").as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            path.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if result == 0 {
        let len = path
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(path.len());
        let directory = PathBuf::from(std::ffi::OsString::from_wide(&path[..len]));
        if directory.is_absolute() {
            return directory.join("MobSync.exe");
        }
    }
    root.join("Programs").join("MobSync.exe")
}

pub fn launch(root: &Path, directory: &Path) -> io::Result<()> {
    if std::env::current_exe()? != installed_exe(root) {
        return Err(io::Error::other(
            "Install MobSync using the setup package to enable in-app installation.",
        ));
    }
    Command::new(directory.join("apply.exe"))
        .arg("--apply-update")
        .arg(std::process::id().to_string())
        .spawn()?;
    Ok(())
}

pub fn apply(root: &Path, parent: u32) -> Result<(), String> {
    let helper = std::env::current_exe().map_err(|_| "Could not locate the update process.")?;
    let directory = helper
        .parent()
        .ok_or("Could not locate the update directory.")?;
    if directory.parent() != Some(root)
        || !directory
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(stage_name)
    {
        return Err("Invalid update directory.".into());
    }
    let parent = unsafe { OpenProcess(0x00100000, 0, parent) }; // SYNCHRONIZE
    if !parent.is_null() {
        let status = unsafe {
            let status = WaitForSingleObject(parent, 20_000);
            CloseHandle(parent);
            status
        };
        if status != 0 {
            return Err("MobSync did not close in time.".into());
        }
    }
    let installer = directory.join(INSTALLER);
    let result = (|| -> Result<(), String> {
        let read = |name, max| -> Result<Vec<u8>, String> {
            let mut bytes = Vec::new();
            fs::File::open(directory.join(name))
                .map_err(|_| "Could not open update metadata.")?
                .take(max + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| "Could not read update metadata.")?;
            Ok(bytes)
        };
        let parsed = verify(
            &read(MANIFEST, update::MAX_MANIFEST)?,
            &read(SIGNATURE, 64)?,
        )?;
        // Deny writes and deletion until the verified image has finished executing.
        use std::os::windows::fs::OpenOptionsExt;
        let handle = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&installer)
            .map_err(|_| "Could not lock the verified installer.")?;
        update::stream_verified(&handle, io::sink(), &parsed, |_| {})
            .map_err(|_| "The staged installer failed verification.")?;
        let success = Command::new(&installer)
            .arg("/S")
            .arg("/UPDATE")
            .status()
            .map_err(|_| "Could not start the verified installer.")?
            .success();
        drop(handle);
        if !success {
            return Err(
                "Installation failed. MobSync will reopen with the existing installation.".into(),
            );
        }
        Ok(())
    })();
    let _ = fs::remove_file(installer);
    let _ = fs::remove_file(directory.join(MANIFEST));
    let _ = fs::remove_file(directory.join(SIGNATURE));
    if let Err(ref error) = result {
        super::alert(error);
    }
    Command::new(installed_exe(root))
        .arg("--updated-by")
        .arg(std::process::id().to_string())
        .spawn()
        .map_err(|_| "Could not reopen MobSync.")?;
    Ok(())
}

fn stage_name(name: &str) -> bool {
    name.strip_prefix("update-")
        .is_some_and(|id| id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

pub fn cleanup(root: &Path) {
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            if entry.file_name().to_str().is_some_and(stage_name)
                && entry
                    .file_type()
                    .is_ok_and(|kind| kind.is_dir() && !kind.is_symlink())
            {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
}

pub fn cleanup_after_helper(root: PathBuf, pid: u32) {
    let handle = unsafe { OpenProcess(0x00100000, 0, pid) } as usize;
    std::thread::spawn(move || {
        if handle != 0 {
            unsafe {
                WaitForSingleObject(handle as _, 20_000);
                CloseHandle(handle as _);
            }
        }
        cleanup(&root);
    });
}

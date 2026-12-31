use std::{
    env, fs,
    fs::OpenOptions,
    io::{self, Cursor, Read},
    path::{Component, Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use app_launcher::{App, Catalog, verify_catalog, verify_package};
use reqwest::blocking::{Client, Response};
use serde::Deserialize;
use zip::ZipArchive;

const CATALOG_URL: &str =
    "https://github.com/zanadu777/app-catalog/releases/download/catalog-latest/catalog.json";
const CATALOG_SIGNATURE_URL: &str = "https://github.com/zanadu777/app-catalog/releases/download/catalog-latest/catalog.json.minisig";
const APP_ID: &str = "er-diagrams";
const APP_EXECUTABLE: &str = "er-diagrams.exe";
const MAX_DOWNLOAD_SIZE: u64 = 1024 * 1024 * 1024;
const MAX_EXTRACTED_SIZE: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug)]
pub struct AppStatus {
    pub latest_version: Option<String>,
    pub installed_version: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<ReleaseAsset>,
}

#[derive(Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
}

pub fn inspect() -> Result<AppStatus, String> {
    let client = client()?;
    let catalog = load_catalog(&client)?;
    let app = app_from(&catalog)?;
    let release = latest_release(&client, app)?;
    Ok(AppStatus {
        latest_version: Some(release.tag_name),
        installed_version: installed_version(app),
    })
}

pub fn local_status() -> AppStatus {
    AppStatus {
        latest_version: None,
        installed_version: local_root().and_then(|root| installed_version_at(&root)),
    }
}

pub fn install_latest() -> Result<AppStatus, String> {
    let client = client()?;
    let catalog = load_catalog(&client)?;
    let app = app_from(&catalog)?;
    let release = latest_release(&client, app)?;
    let asset_name = app.windows_x64.asset_name(&release.tag_name)?;
    let signature_name = format!("{asset_name}.minisig");
    let package_url = release_asset_url(&release, &asset_name)?;
    let signature_url = release_asset_url(&release, &signature_name)?;

    let package = download(&client, &package_url)?;
    let signature = String::from_utf8(download(&client, &signature_url)?)
        .map_err(|error| format!("Release signature is not UTF-8: {error}"))?;
    verify_package(Cursor::new(&package), &signature, app)?;

    install_package(app, &release.tag_name, &package)?;
    write_installed_version(app, &release.tag_name)?;

    Ok(AppStatus {
        latest_version: Some(release.tag_name.clone()),
        installed_version: Some(release.tag_name),
    })
}

pub fn launch_installed() -> Result<(), String> {
    let root = local_root().ok_or_else(|| "LOCALAPPDATA is not available.".to_owned())?;
    let version = installed_version_at(&root)
        .ok_or_else(|| "ER Diagrams is not installed yet.".to_owned())?;
    let executable = root.join(version).join(APP_EXECUTABLE);
    launch(&executable)
}

fn launch(executable: &Path) -> Result<(), String> {
    let working_directory = executable
        .parent()
        .ok_or_else(|| "Could not determine the ER Diagrams install directory.".to_owned())?;
    Command::new(executable)
        .current_dir(working_directory)
        .spawn()
        .map_err(|error| format!("Could not launch ER Diagrams: {error}"))?;
    Ok(())
}

fn client() -> Result<Client, String> {
    Client::builder()
        .user_agent("app-launcher/0.1")
        .timeout(Duration::from_secs(90))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            match attempt.url().host_str() {
                Some(
                    "github.com"
                    | "api.github.com"
                    | "release-assets.githubusercontent.com"
                    | "objects.githubusercontent.com",
                ) => attempt.follow(),
                _ => attempt.stop(),
            }
        }))
        .build()
        .map_err(|error| format!("Could not initialize network client: {error}"))
}

fn load_catalog(client: &Client) -> Result<Catalog, String> {
    let bytes = download(client, CATALOG_URL)?;
    let signature = String::from_utf8(download(client, CATALOG_SIGNATURE_URL)?)
        .map_err(|error| format!("Catalog signature is not UTF-8: {error}"))?;
    verify_catalog(
        &bytes,
        &signature,
        include_str!("../assets/catalog-root.pub"),
    )
}

fn app_from(catalog: &Catalog) -> Result<&App, String> {
    catalog
        .apps
        .iter()
        .find(|app| app.id == APP_ID)
        .ok_or_else(|| format!("{APP_ID} is not present in the signed catalog."))
}

fn latest_release(client: &Client, app: &App) -> Result<Release, String> {
    let url = format!(
        "https://api.github.com/repos/{}/releases/latest",
        app.repository
    );
    client
        .get(url)
        .send()
        .and_then(Response::error_for_status)
        .map_err(|error| format!("Could not check the latest ER Diagrams release: {error}"))?
        .json()
        .map_err(|error| format!("Could not read the latest ER Diagrams release: {error}"))
}

fn release_asset_url(release: &Release, asset_name: &str) -> Result<String, String> {
    let url = release
        .assets
        .iter()
        .find(|asset| asset.name == asset_name)
        .map(|asset| asset.browser_download_url.as_str())
        .ok_or_else(|| format!("Release {} is missing {asset_name}.", release.tag_name))?;
    let parsed =
        reqwest::Url::parse(url).map_err(|error| format!("Invalid release asset URL: {error}"))?;
    if parsed.scheme() != "https" || parsed.host_str() != Some("github.com") {
        return Err("Release assets must be served from github.com over HTTPS.".into());
    }
    Ok(url.to_owned())
}

fn download(client: &Client, url: &str) -> Result<Vec<u8>, String> {
    let response = client
        .get(url)
        .send()
        .and_then(Response::error_for_status)
        .map_err(|error| format!("Download failed: {error}"))?;
    if response
        .content_length()
        .is_some_and(|size| size > MAX_DOWNLOAD_SIZE)
    {
        return Err("Download exceeds the 1 GiB size limit.".into());
    }
    let mut bytes = Vec::new();
    response
        .take(MAX_DOWNLOAD_SIZE + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Could not read download: {error}"))?;
    if bytes.len() as u64 > MAX_DOWNLOAD_SIZE {
        return Err("Download exceeds the 1 GiB size limit.".into());
    }
    Ok(bytes)
}

fn install_package(app: &App, version: &str, package: &[u8]) -> Result<PathBuf, String> {
    let root = install_root(app)?;
    fs::create_dir_all(&root)
        .map_err(|error| format!("Could not create install directory: {error}"))?;
    let destination = root.join(version);
    if destination.exists() {
        return Err(format!("Version {version} is already installed."));
    }
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("System clock error: {error}"))?
        .as_nanos();
    let staging = root.join(format!(".stage-{version}-{}-{nonce}", std::process::id()));
    fs::create_dir(&staging)
        .map_err(|error| format!("Could not create staging directory: {error}"))?;

    let result = extract_archive(package, &staging).and_then(|()| {
        let executable = staging.join(&app.windows_x64.executable);
        if !executable.is_file() {
            return Err("Package does not contain the configured executable.".into());
        }
        fs::rename(&staging, &destination)
            .map_err(|error| format!("Could not finalize installation: {error}"))?;
        Ok(destination.join(&app.windows_x64.executable))
    });
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

fn extract_archive(package: &[u8], destination: &Path) -> Result<(), String> {
    let mut archive = ZipArchive::new(Cursor::new(package))
        .map_err(|error| format!("Package is not a valid ZIP archive: {error}"))?;
    let mut extracted_size = 0u64;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("Could not read package entry: {error}"))?;
        extracted_size = extracted_size
            .checked_add(entry.size())
            .filter(|size| *size <= MAX_EXTRACTED_SIZE)
            .ok_or_else(|| "Package exceeds the 2 GiB extracted size limit.".to_owned())?;
        let relative = safe_archive_path(entry.name())?;
        let output = destination.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&output)
                .map_err(|error| format!("Could not create package directory: {error}"))?;
            continue;
        }
        if entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170000 == 0o120000)
        {
            return Err("Package contains a symbolic link.".into());
        }
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Could not create package directory: {error}"))?;
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&output)
            .map_err(|error| format!("Could not create package file: {error}"))?;
        io::copy(&mut entry, &mut file)
            .map_err(|error| format!("Could not extract package file: {error}"))?;
    }
    Ok(())
}

fn safe_archive_path(name: &str) -> Result<PathBuf, String> {
    let path = Path::new(name);
    if path.as_os_str().is_empty()
        || path.components().any(|component| {
            let Component::Normal(part) = component else {
                return true;
            };
            let part = part.to_string_lossy();
            part.is_empty()
                || part.ends_with(['.', ' '])
                || part
                    .chars()
                    .any(|character| character.is_control() || r#":<>\"|?*"#.contains(character))
                || windows_reserved_name(&part)
        })
    {
        return Err(format!("Package contains an unsafe path: {name}"));
    }
    Ok(path.to_path_buf())
}

fn windows_reserved_name(value: &str) -> bool {
    let stem = value
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && matches!(stem.as_bytes()[3], b'1'..=b'9'))
}

fn install_root(app: &App) -> Result<PathBuf, String> {
    let local_app_data =
        env::var_os("LOCALAPPDATA").ok_or_else(|| "LOCALAPPDATA is not available.".to_owned())?;
    Ok(PathBuf::from(local_app_data)
        .join("App Launcher")
        .join("apps")
        .join(&app.id))
}

fn installed_version(app: &App) -> Option<String> {
    let root = install_root(app).ok()?;
    installed_version_at(&root)
}

fn local_root() -> Option<PathBuf> {
    let local_app_data = env::var_os("LOCALAPPDATA").map(PathBuf::from)?;
    Some(
        local_app_data
            .join("App Launcher")
            .join("apps")
            .join(APP_ID),
    )
}

fn installed_version_at(root: &Path) -> Option<String> {
    let version = fs::read_to_string(root.join("installed-version.txt"))
        .ok()?
        .trim()
        .to_owned();
    if safe_archive_path(&version).is_err() {
        return None;
    }
    root.join(&version)
        .join(APP_EXECUTABLE)
        .is_file()
        .then_some(version)
}

fn write_installed_version(app: &App, version: &str) -> Result<(), String> {
    let root = install_root(app)?;
    fs::write(root.join("installed-version.txt"), version)
        .map_err(|error| format!("Could not save installed version: {error}"))
}

#[cfg(test)]
mod tests {
    use super::safe_archive_path;

    #[test]
    fn archive_paths_reject_parent_and_root_components() {
        assert!(safe_archive_path("../outside.exe").is_err());
        assert!(safe_archive_path("C:\\outside.exe").is_err());
        assert!(safe_archive_path("/outside.exe").is_err());
        assert!(safe_archive_path("bin/../outside.exe").is_err());
        assert!(safe_archive_path("bin/file.txt:stream").is_err());
        assert!(safe_archive_path("bin/CON.txt").is_err());
    }

    #[test]
    fn archive_paths_allow_normal_package_paths() {
        assert_eq!(
            safe_archive_path("firebird/5/fbclient.dll").unwrap(),
            std::path::PathBuf::from("firebird/5/fbclient.dll")
        );
    }
}

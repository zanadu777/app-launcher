use std::{collections::HashSet, io::Read};

use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub schema_version: u32,
    pub apps: Vec<App>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct App {
    pub id: String,
    pub name: String,
    pub repository: String,
    pub windows_x64: WindowsPackage,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowsPackage {
    pub asset_pattern: String,
    pub executable: String,
    pub public_key: String,
}

/// Verify the exact catalog bytes before interpreting any of its settings.
pub fn verify_catalog(bytes: &[u8], signature: &str, trusted_key: &str) -> Result<Catalog, String> {
    let key = PublicKey::decode(trusted_key).map_err(|e| format!("Invalid catalog key: {e}"))?;
    let signature =
        Signature::decode(signature).map_err(|e| format!("Invalid catalog signature: {e}"))?;
    key.verify(bytes, &signature, false)
        .map_err(|e| format!("Catalog signature verification failed: {e}"))?;
    let catalog: Catalog =
        serde_json::from_slice(bytes).map_err(|e| format!("Invalid catalog JSON: {e}"))?;
    catalog.validate()?;
    Ok(catalog)
}

/// Verify a package with the signing key from an already verified catalog.
pub fn verify_package(mut package: impl Read, signature: &str, app: &App) -> Result<(), String> {
    let key = PublicKey::decode(&app.windows_x64.public_key)
        .map_err(|e| format!("Invalid package signing key: {e}"))?;
    let signature =
        Signature::decode(signature).map_err(|e| format!("Invalid package signature: {e}"))?;
    let mut verifier = key
        .verify_stream(&signature)
        .map_err(|e| format!("Cannot verify package: {e}"))?;
    let mut buffer = [0; 64 * 1024];
    loop {
        let count = package
            .read(&mut buffer)
            .map_err(|e| format!("Cannot read package: {e}"))?;
        if count == 0 {
            break;
        }
        verifier.update(&buffer[..count]);
    }
    verifier
        .finalize()
        .map_err(|e| format!("Package signature verification failed: {e}"))
}

impl Catalog {
    fn validate(&self) -> Result<(), String> {
        if self.schema_version != 1 {
            return Err(format!(
                "Unsupported catalog schema: {}",
                self.schema_version
            ));
        }
        let mut ids = HashSet::new();
        for app in &self.apps {
            if !safe_id(&app.id) || !ids.insert(&app.id) {
                return Err(format!("Invalid or duplicate app ID: {}", app.id));
            }
            if app.name.is_empty() || app.name.len() > 100 || app.name.chars().any(char::is_control)
            {
                return Err(format!("Invalid display name for {}", app.id));
            }
            let parts: Vec<_> = app.repository.split('/').collect();
            if parts.len() != 2 || parts.iter().any(|part| !safe_repository_part(part)) {
                return Err(format!("Invalid repository for {}", app.id));
            }
            if app.windows_x64.asset_pattern.matches("{version}").count() != 1
                || !safe_filename(&app.windows_x64.asset_pattern.replace("{version}", "v1.0.0"))
                || !app.windows_x64.asset_pattern.ends_with(".zip")
            {
                return Err(format!("Invalid package pattern for {}", app.id));
            }
            if !safe_filename(&app.windows_x64.executable)
                || !app
                    .windows_x64
                    .executable
                    .to_ascii_lowercase()
                    .ends_with(".exe")
            {
                return Err(format!("Invalid executable for {}", app.id));
            }
            PublicKey::decode(&app.windows_x64.public_key)
                .map_err(|e| format!("Invalid package signing key for {}: {e}", app.id))?;
        }
        Ok(())
    }
}

impl WindowsPackage {
    pub fn asset_name(&self, version: &str) -> Result<String, String> {
        if !safe_filename(version) {
            return Err("Invalid release version".into());
        }
        let asset = self.asset_pattern.replace("{version}", version);
        if !safe_filename(&asset) {
            return Err("Invalid package filename".into());
        }
        Ok(asset)
    }
}

fn safe_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && !reserved_windows_name(value)
}

fn safe_repository_part(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 100
        && value != "."
        && value != ".."
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
}

fn safe_filename(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 180
        && value != "."
        && value != ".."
        && !value.ends_with('.')
        && !reserved_windows_name(value)
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
}

fn reserved_windows_name(value: &str) -> bool {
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

use std::io::Cursor;

use app_launcher::{verify_catalog, verify_package};
use minisign::{KeyAlgorithm, KeyPair};
use serde_json::json;

fn keys() -> KeyPair {
    KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap()
}

fn signed(data: &[u8], key: &KeyPair) -> String {
    minisign::sign(None, &key.sk, Cursor::new(data), None, None)
        .unwrap()
        .into_string()
}

fn catalog(app_key: &KeyPair) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "schema_version": 1,
        "apps": [{
            "id": "er-diagrams",
            "name": "ER Diagrams",
            "repository": "zanadu777/er-diagrams",
            "windows_x64": {
                "asset_pattern": "er-diagrams-{version}-windows-x64.zip",
                "executable": "er-diagrams.exe",
                "public_key": app_key.pk.to_box().unwrap().to_string()
            }
        }]
    }))
    .unwrap()
}

#[test]
fn accepts_a_signed_catalog_and_builds_the_asset_name() {
    let catalog_key = keys();
    let app_key = keys();
    let bytes = catalog(&app_key);
    let result = verify_catalog(
        &bytes,
        &signed(&bytes, &catalog_key),
        &catalog_key.pk.to_box().unwrap().to_string(),
    )
    .unwrap();
    assert_eq!(
        result.apps[0].windows_x64.asset_name("v0.1.0").unwrap(),
        "er-diagrams-v0.1.0-windows-x64.zip"
    );
    assert!(result.apps[0].windows_x64.asset_name("../bad").is_err());
}

#[test]
fn rejects_tampering_and_untrusted_signers() {
    let catalog_key = keys();
    let wrong_key = keys();
    let bytes = catalog(&keys());
    let sig = signed(&bytes, &catalog_key);
    let trusted = catalog_key.pk.to_box().unwrap().to_string();
    let mut tampered = bytes.clone();
    tampered.push(b' ');
    assert!(verify_catalog(&tampered, &sig, &trusted).is_err());
    assert!(verify_catalog(&bytes, &sig, &wrong_key.pk.to_box().unwrap().to_string()).is_err());
}

#[test]
fn rejects_invalid_catalog_even_when_signed() {
    let catalog_key = keys();
    let mut value: serde_json::Value = serde_json::from_slice(&catalog(&keys())).unwrap();
    value["apps"][0]["repository"] = json!("somewhere/../../escape");
    let bytes = serde_json::to_vec(&value).unwrap();
    assert!(
        verify_catalog(
            &bytes,
            &signed(&bytes, &catalog_key),
            &catalog_key.pk.to_box().unwrap().to_string()
        )
        .is_err()
    );
}

#[test]
fn verifies_package_with_the_catalog_app_key() {
    let catalog_key = keys();
    let app_key = keys();
    let bytes = catalog(&app_key);
    let catalog = verify_catalog(
        &bytes,
        &signed(&bytes, &catalog_key),
        &catalog_key.pk.to_box().unwrap().to_string(),
    )
    .unwrap();
    let package = b"example package";
    let signature = signed(package, &app_key);
    assert!(verify_package(Cursor::new(package), &signature, &catalog.apps[0]).is_ok());
    assert!(
        verify_package(
            Cursor::new(b"changed package"),
            &signature,
            &catalog.apps[0]
        )
        .is_err()
    );
    assert!(
        verify_package(
            Cursor::new(package),
            &signed(package, &keys()),
            &catalog.apps[0]
        )
        .is_err()
    );
}

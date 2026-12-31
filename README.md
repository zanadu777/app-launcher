# App Launcher

Work in progress. This repository currently contains the signed catalog and
package verification library only; it does not yet provide a launcher GUI,
release discovery, downloading, installation, or update management.

The catalog is verified using a locally trusted Minisign public key before its
contents are parsed. Each app entry specifies a separate Minisign public key
for verifying that app's package. Private keys must stay outside the
repositories and must not be sent to the launcher.

Run the verification tests with `cargo test --locked`.

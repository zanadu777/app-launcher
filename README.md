# App Launcher

Native Windows launcher for ER Diagrams. It checks the signed app catalog,
finds the latest GitHub release, verifies the downloaded ZIP using the app key
from the catalog, installs it under `%LOCALAPPDATA%`, and launches it. The
launcher uses a light native egui interface and the Windows icon in
`assets/launcher.ico`; font management and driver installation are out of
scope.

The launcher source is available under the MIT License. This license applies
to this repository; ER Diagrams and other downloaded applications retain
their own licenses.

Download the Windows installer from the [latest GitHub release](https://github.com/zanadu777/app-launcher/releases/latest).
It installs per-user and does not require administrator access.

The catalog is verified using a locally trusted Minisign public key before its
contents are parsed. Each app entry specifies a separate Minisign public key
for verifying that app's package. Private keys must stay outside the
repositories and must not be sent to the launcher.

To publish a new Windows installer, push a `v*` tag. The release workflow
builds the x64 launcher and publishes an Inno Setup installer to GitHub
Releases.

## Trust and release setup

The catalog root public key is pinned in `assets/catalog-root.pub` and compiled
into the launcher. Do not trust a key downloaded alongside the catalog.

The app catalog repository must contain a production `catalog.json`; its
**Sign and publish catalog** workflow publishes that file and its signature as
the `catalog-latest` release. The ER Diagrams repository's **Build, sign, and
publish Windows release** workflow creates a signed release once its
`ER_DIAGRAMS_MINISIGN_SECRET_KEY` Actions secret is configured. The app
public key from that keypair must be included in the signed catalog. The
launcher cannot install until a valid signed catalog and signed GitHub release
are available.

Run the verification and installer tests with `cargo test --locked`.

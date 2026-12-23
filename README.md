# Tomate

Run the GPUI desktop app with `cargo run`.

## Hot reload

Install the Dioxus CLI version that matches GPUI's Subsecond dependency and the nightly toolchain used by the patcher.

```sh
rustup toolchain install nightly --profile minimal
cargo install dioxus-cli --version 0.7.10 --locked
```

Start Tomate from the project root with the development server.

```sh
dx serve --desktop --hot-patch --features hot-reload
```

Save changes to the body of `Tomate::render` to update the running window. Press `r` in the server terminal for a full rebuild after structural changes, or Ctrl+C to stop.

## Linux system tray

Use **Preferences → Behavior → Keep running in background** to keep the timer alive when you close the main window. This is off by default. Choose **Show Timer** to reopen it or **Quit** to stop Tomate. The tray menu also controls the current session and opens Preferences.

Run `cargo run -- --background` to launch directly in the tray. This launch option does not change the saved close behavior. If no StatusNotifier host is running, Tomate opens a window instead and adds the tray icon when a host appears later, such as a panel that starts after login or restarts. Panel countdown text requires Ayatana label support. The tooltip also includes the remaining time.

## Developer mode

Choose **Dev Mode** from the application menu or launch with `cargo run -- --dev`. Click the speed button to cycle through 1×, 2×, 4×, 8×, and 16×. Ctrl-click resets the speed to 1×. The **−1 min** button subtracts one timer minute while running or paused and can trigger completion.

Speed applies to the current and following sessions, including in the background. Turning Dev Mode off restores 1× without resetting the countdown. Developer settings are not saved across launches.

## Packaging (.deb, .rpm, .snap, .flatpak & Arch AUR)

### Debian / Ubuntu (`.deb`)

Install `cargo-deb` and build the package:

```sh
cargo install cargo-deb
cargo deb
```

The generated package will be placed in `target/debian/`. Install it with:

```sh
sudo apt install ./target/debian/tomate_*.deb
```

### Fedora / RHEL (`.rpm`)

Install `cargo-generate-rpm`, build the release binary, and generate the package:

```sh
cargo install cargo-generate-rpm
cargo build --release
cargo generate-rpm
```

The generated package will be placed in `target/generate-rpm/`. Install it with:

```sh
sudo dnf install ./target/generate-rpm/tomate-*.rpm
```

### Snap (`.snap`)

Install `snapcraft` and build the package:

```sh
sudo snap install snapcraft --classic
snapcraft
```

Install the generated `.snap` locally with:

```sh
sudo snap install --dangerous ./tomate_*.snap
```

### Flatpak (`.flatpak`)

Install the Freedesktop 24.08 runtime, SDK, and Rust extension, generate offline Cargo sources, and build the bundle:

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user -y flathub \
  org.freedesktop.Platform//24.08 \
  org.freedesktop.Sdk//24.08 \
  org.freedesktop.Sdk.Extension.rust-stable//24.08

curl -fsSL https://raw.githubusercontent.com/flatpak/flatpak-builder-tools/master/cargo/flatpak-cargo-generator.py \
  -o /tmp/flatpak-cargo-generator.py
python3 /tmp/flatpak-cargo-generator.py Cargo.lock -o flatpak/cargo-sources.json

flatpak-builder --user --install --force-clean flatpak-build flatpak/io.github.WillianDamasceno.Tomate.yml
```

### Arch Linux (AUR)

An AUR `PKGBUILD` is provided in `aur/PKGBUILD` (supports `x86_64` and `aarch64`).

To build and install locally on Arch:

```sh
cd aur
makepkg -si
```

Before publishing to the AUR, update `pkgver` and replace `sha256sums=('SKIP')` with the release tarball checksum (`updpkgsums`), then generate `.SRCINFO`:

```sh
updpkgsums
makepkg --printsrcinfo > .SRCINFO
```

### Publishing a release

GitHub Actions automatically builds `.deb`, `.rpm`, `.snap`, and `.flatpak` packages for both `amd64` and `arm64` and attaches them to a GitHub Release when a `v*` tag is pushed.

1. Update `version` in `Cargo.toml`, `snap/snapcraft.yaml`, and `aur/PKGBUILD` (`pkgver`), then commit the change.
2. Create and push the matching tag:

```sh
git tag v0.1.0
git push origin v0.1.0
```

You can also trigger a test build without creating a release from **Actions → Release (.deb, .rpm, .snap & .flatpak) → Run workflow** on GitHub.

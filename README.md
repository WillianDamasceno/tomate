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

Run `cargo run -- --background` to launch directly in the tray. This launch option does not change the saved close behavior. If the desktop has no StatusNotifier support, Tomate opens a window instead. Panel countdown text requires Ayatana label support. The tooltip also includes the remaining time.

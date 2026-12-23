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

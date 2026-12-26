# Android Studio RPC

A small Rust service that shows Android Studio in Discord Rich Presence on Fedora. It detects the Android Studio Flatpak, starts an elapsed timer, and clears the activity when the IDE closes.

> **Android Studio**  
> Developing for Android  
> Android Studio on Fedora

The service checks running Flatpak IDs and talks to Discord over local IPC. It never opens projects or shares filenames, branches or code. No third-party Rust dependencies.

## Requirements

- Fedora with a systemd user session, Flatpak, Git, GCC and the latest stable Rust and Cargo via [rustup](https://rustup.rs)
- Android Studio installed as `com.google.AndroidStudio`
- Discord desktop signed in with activity sharing enabled

Developed on Fedora 45 with Discord Flatpak. The client also checks the standard Linux and Vesktop Flatpak socket locations. Vesktop support is unverified. This standalone tool runs independently of Vencord.

## Discord setup

1. Create an application named **Android Studio** in the [Discord Developer Portal](https://discord.com/developers/applications).
2. Upload a square PNG you have permission to use under Rich Presence assets. Name the asset `android_studio`. The application icon is a separate setting.
3. Copy the numeric **Application ID** from General Information. No bot, token or client secret is needed.

## Build and run

Run as your desktop user without sudo.

```bash
git clone https://github.com/raindotdev/android-studio-rpc.git
cd android-studio-rpc
rustup update stable
cargo test --locked
cargo build --release --locked
install -Dm755 target/release/studio-rpc "$HOME/.local/bin/studio-rpc"
"$HOME/.local/bin/studio-rpc" --check
```

Open Discord and Android Studio. Try it in the foreground and press Ctrl+C to stop.

```bash
read -r -p 'Application ID > ' APP_ID
"$HOME/.local/bin/studio-rpc" "$APP_ID"
```

## Start at sign-in

Run `./setup.sh "$APP_ID"` in the same terminal. This writes or replaces `~/.config/systemd/user/studio-rpc.service`, enables it and starts the client. Running `./setup.sh` without an ID opens a graphical prompt using Zenity and xdg-open.

## Troubleshooting

- **Missing activity** — Check `journalctl --user -u studio-rpc -n 20` for the activity acknowledgement. The connectivity check only tests the socket.
- **Missing image** — Verify the asset name and application ID. After Discord processes the image, run `systemctl --user restart studio-rpc`.
- **IDE undetected** — Check `flatpak ps --columns=application`. Native and Toolbox installs are currently unsupported.

To stop the service and turn off automatic startup, run `systemctl --user disable --now studio-rpc.service`.

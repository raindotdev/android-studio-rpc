#!/bin/bash
set -eu
id=${1:-}
if [[ -z $id ]]; then
  xdg-open https://discord.com/developers/applications &
  id=$(zenity --entry --title="Android Studio RPC" --text="Create a Discord application named Android Studio.\nPaste the numeric Application ID from General Information.\nNever enter a token or client secret.")
fi
if ! [[ $id =~ ^[1-9][0-9]{16,18}$ ]]; then
  echo "Expected a numeric Application ID." >&2
  exit 1
fi
mkdir -p "$HOME/.config/systemd/user"
cat > "$HOME/.config/systemd/user/studio-rpc.service" <<UNIT
[Unit]
Description=Android Studio Discord Rich Presence
[Service]
ExecStart=%h/.local/bin/studio-rpc $id
Restart=on-failure
RestartSec=15
[Install]
WantedBy=default.target
UNIT
systemctl --user daemon-reload
systemctl --user enable studio-rpc.service
systemctl --user restart studio-rpc.service
systemctl --user is-active studio-rpc.service
echo "Service started. Open Android Studio and Discord to check your activity."

#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
executable=${1:-"$root/target/release/engi-airplane"}
data_dir=${XDG_DATA_HOME:-"$HOME/.local/share"}
bin_dir="$HOME/.local/bin"
install -Dm755 "$executable" "$bin_dir/engi-airplane"
install -Dm644 "$root/assets/EngiRobot.png" "$data_dir/icons/hicolor/256x256/apps/engi-airplane.png"
install -Dm644 "$root/assets/linux/engi-airplane.desktop" "$data_dir/applications/engi-airplane.desktop"
# Desktop launchers may not inherit ~/.local/bin from the graphical shell.
escaped=${bin_dir//\\/\\\\}
escaped=${escaped//\"/\\\"}
escaped=${escaped//%/%%}
printf '[Desktop Entry]\nType=Application\nName=Engi AIR plane\nComment=Monitor coding agent sessions and answer requests\nExec="%s/engi-airplane" sessions\nIcon=engi-airplane\nTerminal=false\nCategories=Development;Utility;\nStartupNotify=false\n' "$escaped" > "$data_dir/applications/engi-airplane.desktop"
"$root/scripts/install-gnome-panel.sh"
printf '%s\n' "Installed $bin_dir/engi-airplane"

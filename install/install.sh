#!/bin/sh
# Installs (or updates) Label Station for the current user on Linux:
#   curl -fsSL https://raw.githubusercontent.com/Valuya/label-station/main/install/install.sh | sh
# From a checkout, `install/install.sh --local` builds and installs that code.
set -eu

repo="Valuya/label-station"
asset="label-station-linux-x86_64"
bin="$HOME/.local/bin"
apps="$HOME/.local/share/applications"
mkdir -p "$bin" "$apps"

if [ "${1:-}" = "--local" ]; then
    cargo build --release --locked
    install -m 755 target/release/label-station "$bin/label-station"
elif curl -fsSL "https://github.com/$repo/releases/latest/download/$asset" -o "$bin/label-station.new" 2>/dev/null; then
    chmod 755 "$bin/label-station.new"
    mv "$bin/label-station.new" "$bin/label-station"
else
    # A private repository: the download needs GitHub's CLI, signed in.
    rm -f "$bin/label-station.new"
    gh release download --repo "$repo" --pattern "$asset" --output "$bin/label-station" --clobber
    chmod 755 "$bin/label-station"
fi

cat > "$apps/label-station.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Product labels
Name[fr]=Étiquettes produits
Comment=Scan a product, print its label
Comment[fr]=Scanner un produit, imprimer son étiquette
Exec=$bin/label-station
Icon=printer
Terminal=false
Categories=Office;
StartupWMClass=label-station
DESKTOP

echo "Installed: $("$bin/label-station" --version) in $bin"
echo "Start it from the applications menu (\"Product labels\") or run: label-station"

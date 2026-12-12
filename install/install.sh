#!/bin/sh
# Installs (or updates) Krakiteque for the current user on Linux:
#   curl -fsSL https://raw.githubusercontent.com/Valuya/krakiteque/main/install/install.sh | sh
# From a checkout, `install/install.sh --local` builds and installs that code.
set -eu

repo="Valuya/krakiteque"
asset="krakiteque-linux-x86_64"
bin="$HOME/.local/bin"
apps="$HOME/.local/share/applications"
icons="$HOME/.local/share/icons/hicolor/256x256/apps"
mkdir -p "$bin" "$apps" "$icons"

if [ "${1:-}" = "--local" ]; then
    cargo build --release --locked
    install -m 755 target/release/krakiteque "$bin/krakiteque"
elif curl -fsSL "https://github.com/$repo/releases/latest/download/$asset" -o "$bin/krakiteque.new" 2>/dev/null; then
    chmod 755 "$bin/krakiteque.new"
    mv "$bin/krakiteque.new" "$bin/krakiteque"
else
    # A private repository: the download needs GitHub's CLI, signed in.
    rm -f "$bin/krakiteque.new"
    gh release download --repo "$repo" --pattern "$asset" --output "$bin/krakiteque" --clobber
    chmod 755 "$bin/krakiteque"
fi

# Versions before 0.7.1 have no icon to give: the menu then shows none.
"$bin/krakiteque" --icon "$icons/krakiteque.png" 2>/dev/null || true
gtk-update-icon-cache -q "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

cat > "$apps/krakiteque.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Krakiteque
GenericName=Product labels
GenericName[fr]=Étiquettes produits
Comment=Scan a product, print its label
Comment[fr]=Scanner un produit, imprimer son étiquette
Exec=$bin/krakiteque
Icon=krakiteque
Terminal=false
Categories=Office;
StartupWMClass=krakiteque
DESKTOP

echo "Installed: $("$bin/krakiteque" --version) in $bin"
echo "Start it from the applications menu (\"Krakiteque\") or run: krakiteque"

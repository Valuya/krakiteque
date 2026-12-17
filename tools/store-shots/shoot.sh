#!/bin/bash
# Store screenshots of Krakiteque, one set per language, against fake_odoo.py.
set -e
here=$(cd "$(dirname "$0")" && pwd); bin=$here/../../target/release/krakiteque; out=$here/../../target/store-shots
mkdir -p "$out"
Xvfb :77 -screen 0 1600x1200x24 >/dev/null 2>&1 & xvfb=$!; sleep 1
for lang in en fr nl; do
  python3 -I "$here/fake_odoo.py" 8077 $lang & srv=$!; sleep 0.5
  cfg=$(mktemp -d); cat > "$cfg/config.toml" <<C
printer = "DYMO LabelWriter 550"
copies = 2
[odoo]
url = "http://127.0.0.1:8077"
api_key = "fake"
lang = "$lang"
[label]
width_mm = 57.0
height_mm = 32.0
logo = false
C
  run() { env -u WAYLAND_DISPLAY KRAKITEQUE_DRY_RUN=1 DISPLAY=:77 KRAKITEQUE_CONFIG=$cfg/config.toml KRAKITEQUE_LANG=$lang "$@" timeout 40 "$bin" >/dev/null 2>&1 || true; }
  for code in 5410000000028 5410000000011 5410000000028 5410000000042; do run KRAKITEQUE_ADD_STOCK=1 KRAKITEQUE_SCAN=$code KRAKITEQUE_SNAPSHOT=$cfg/x.png; done
  run KRAKITEQUE_ADD_STOCK=1 KRAKITEQUE_SCAN=5410000000035 KRAKITEQUE_SNAPSHOT=$out/$lang-1-scan.png
  run KRAKITEQUE_JOURNAL=1 KRAKITEQUE_SNAPSHOT=$out/$lang-2-journal.png
  run KRAKITEQUE_SEARCH=mug KRAKITEQUE_SNAPSHOT=$out/$lang-3-search.png
  run KRAKITEQUE_SCAN=5410000000059 KRAKITEQUE_SNAPSHOT=$out/$lang-4-label.png
  kill $srv; rm -rf "$cfg"
done
kill $xvfb

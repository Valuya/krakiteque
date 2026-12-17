# Microsoft Store pictures

`shoot.sh` takes the Store screenshots in English, French and Dutch: it runs
the release build in a virtual screen (Xvfb) against `fake_odoo.py`, a made-up
shop, with a pretend printer (`KRAKITEQUE_DRY_RUN`), so nothing is printed and
no real catalogue shows. The window pictures land in `target/store-shots/`.

For the Store (1920 × 1080), as in `docs/store/<lang>/`:

    for f in target/store-shots/*.png; do
      convert "$f" -resize x1000 -background '#eef3f6' -gravity center -extent 1920x1080 "docs/store/${f##*/}"
    done

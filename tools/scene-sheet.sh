#!/bin/sh
# Turn the scenario frames written by
#   SCENES_OUT=dir cargo test --release scene_sheet -- --ignored
# into PNGs, plus one contact sheet per group: dir/sheet-{moods,views,data,shapes}.png.
# Needs ImageMagick 7 (`magick`, `montage`).
set -eu
dir=${1:-target/scenes}
for f in "$dir"/*.mvg; do
  p="${f%.mvg}.png"
  if [ ! -f "$p" ] || [ "$f" -nt "$p" ]; then
    magick "mvg:$f" -resize 50% "$p"
  fi
done
group() { # name pattern
  files=$(ls "$dir"/$2.png 2>/dev/null | grep -v '/sheet-' || true)
  [ -n "$files" ] || return 0
  # shellcheck disable=SC2086
  montage $files -font "${ROOTOP_FONT:-/System/Library/Fonts/Menlo.ttc}" -tile 4x -geometry +6+6 -background '#202020' -fill '#dddddd' -pointsize 14 \
    -title "$1" -label '%t' "$dir/sheet-$1.png"
  echo "$dir/sheet-$1.png"
}
group moods 'v3_120x40_*_demo_t30'
group views 'v?_120x40_*_h13_busy_demo_t30'
group data 'v?_120x40_*_busy_[dmnt]*'
group shapes 'v?_[0-9]*x[0-9]*_*_h13_busy_demo_t30'

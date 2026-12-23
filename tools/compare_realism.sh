#!/usr/bin/env bash
# Take the fixed pictures that show whether the faces get closer to a photo.
#
#     tools/compare_realism.sh <face-app program> <output folder> [previous folder]
#
# Draws the faces of reference/realism-codes.txt up close, as portraits and
# small, in each place, and head to toe. With a previous folder it also puts both sets side by
# side. Prints how long every set takes. Needs ImageMagick.
set -euo pipefail
program=$1 output=$2 previous=${3:-}
codes=$(dirname "$0")/../reference/realism-codes.txt
mkdir -p "$output"

take() { # name, pictures per row, options of the program
  local name=$1 columns=$2 folder
  shift 2
  folder=$output/$name
  rm -rf "${folder:?}"
  echo "$name: $("$program" batch --codes "$codes" --output "$folder" "$@" | tail -1)"
  local files=()
  while read -r code; do
    files+=("$folder/$(tr -c 'a-zA-Z0-9\n' '-' <<<"$code").png")
  done <"$folder/codes.txt"
  magick montage "${files[@]}" -tile "${columns}x" -geometry +0+0 "$output/$name.png"
}

take close 4 --size 640 --zoom 1.4 --turn 12 --lens 1.5
take portrait 6 --size 400
take small 12 --size 128
for place in passport stadium daylight overcast sunset; do
  take "$place" 6 --size 330 --lighting "$place" --turn 10
done
take bodies 6 --size 400 --body yes
take street 6 --size 400 --body yes --clothes street
if [[ -n $previous ]]; then
  for name in close portrait small; do
    magick "$previous/$name.png" "$output/$name.png" -append "$output/$name-both.png"
  done
fi

#!/usr/bin/env bash
# Encodes the owner's Parallax marketing video as a social app's CDN serves it, into ../assets/video/: an AV1, HEVC
# and H.264 ladder of fragmented MP4s (AAC, 2 s GOPs, moov first), each one file that is both the progressive MP4
# (Android's MediaPlayer, the web's <video>) and the byte-ranged fMP4 segments of its HLS media playlist; an HLS master
# with CODECS / RESOLUTION / BANDWIDTH / FRAME-RATE per variant (AVPlayer on iOS and macOS picks one); a poster frame
# as AVIF and its BlurHash (video-playlist.py). Dev-only, rerunnable; the outputs are committed.
#   examples/demo/tools/encode-video.sh [source.mp4]
# Needs ffmpeg (libsvtav1, libaom-av1, an HEVC and an H.264 encoder from the tables below) and python3 with Pillow.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source="${1:-$HOME/Downloads/parallax.mp4}"
dest="$here/../assets/video"
work="$(mktemp -d)"
# Built aside and moved in at the end, so the app (which includes the master and poster) builds during a run.
out="$work/video"
trap 'rm -rf "$work"' EXIT

# Every rung: name, codec, width x height. 4:5 like the source (2160 x 2700), 30 fps, one keyframe every 2 s (the
# HLS segment). The total stays under ~12 MB: drop a rung here before lowering a codec's quality below (all seven
# rungs came to 14.2 MB, so av1-480, 1.2 MB, and hevc-720, 1.9 MB, are out; H.264 keeps 480 as the data saver's
# floor). To add a rung: a row here; its variant joins the master and the app's ladder (src/video/mod.rs) by itself.
LADDER=(
  "av1-1080  av1  1080x1350"
  "av1-720   av1  720x900"
  "hevc-1080 hevc 1080x1350"
  "h264-720  h264 720x900"
  "h264-480  h264 480x600"
)
FPS=30
GOP=$((FPS * 2))

# Per codec, the encoders to try in order (the first this ffmpeg has wins) and their quality settings: constant
# quality as CDNs encode VOD, GOP fixed so every segment starts on a keyframe. To add an encoder: a row.
ENCODERS=(
  "av1  libsvtav1  -preset 5 -crf 38 -g $GOP -svtav1-params tune=0:scd=0"
  "hevc hevc_nvenc -preset p7 -tune hq -rc vbr -cq 30 -b:v 0 -g $GOP -forced-idr 1 -no-scenecut 1 -tag:v hvc1"
  "hevc libx265    -preset slow -crf 28 -g $GOP -x265-params scenecut=0 -tag:v hvc1"
  "h264 h264_nvenc -preset p7 -tune hq -profile:v high -rc vbr -cq 29 -b:v 0 -g $GOP -forced-idr 1 -no-scenecut 1"
  "h264 libx264    -preset slow -profile:v high -crf 25 -g $GOP -sc_threshold 0"
)
AUDIO=(-c:a aac -b:a 64k -ac 2 -ar 48000)
# The poster: the "ONE APP. EVERY SCREEN." card, 10 s in.
POSTER_AT=10

encoders="$(ffmpeg -hide_banner -encoders 2>/dev/null)"
encoder_for() {
  local row
  for row in "${ENCODERS[@]}"; do
    read -r codec name args <<<"$row"
    if [[ $codec == "$1" ]] && grep -q " $name " <<<"$encoders"; then
      echo "$name $args"
      return
    fi
  done
  echo "error: no $1 encoder in this ffmpeg" >&2
  exit 1
}

mkdir -p "$out"
ffmpeg -hide_banner -loglevel error -y -i "$source" -vn "${AUDIO[@]}" "$work/audio.m4a"

for row in "${LADDER[@]}"; do
  read -r name codec size <<<"$row"
  read -r -a encoder <<<"$(encoder_for "$codec")"
  echo "encode: $name (${encoder[0]}, $size)"
  ffmpeg -hide_banner -loglevel error -y -i "$source" -an \
    -vf "scale=${size/x/:}:flags=lanczos,fps=$FPS,format=yuv420p" -c:v "${encoder[@]}" "$work/$name.mp4"
  # One fMP4 file per variant, its 2 s fragments byte ranges of the media playlist.
  ffmpeg -hide_banner -loglevel error -y -i "$work/$name.mp4" -i "$work/audio.m4a" -map 0:v -map 1:a -c copy \
    $([[ $codec == hevc ]] && echo -tag:v hvc1) \
    -f hls -hls_segment_type fmp4 -hls_flags single_file+independent_segments -hls_time 2 \
    -hls_playlist_type vod -hls_segment_filename "$out/$name.mp4" "$out/$name.m3u8"
done

ffmpeg -hide_banner -loglevel error -y -ss "$POSTER_AT" -i "$source" -frames:v 1 \
  -vf "scale=1080:1350:flags=lanczos" "$work/poster.png"
ffmpeg -hide_banner -loglevel error -y -i "$work/poster.png" -c:v libaom-av1 -still-picture 1 -crf 32 \
  -cpu-used 4 -pix_fmt yuv420p "$out/poster.avif"

python3 -I "$here/video-playlist.py" "$out" "$work/poster.png" $FPS "${LADDER[@]%% *}"
rm -rf "$dest"
mv "$out" "$dest"
du -b "$dest"/* | sort -k2
echo "total: $(du -cb "$dest"/* | tail -1 | cut -f1) bytes"

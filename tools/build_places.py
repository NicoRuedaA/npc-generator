"""Prepare the 360 degree photographs that light the portraits.

    uv run --with numpy --with pillow python tools/build_places.py [folder]

Downloads each photograph from Poly Haven (CC0, https://polyhaven.com/license)
to the folder, or uses the copy that is already there. Writes one PNG per
place: linear color with a shared exponent in the alpha channel
(color = rgb * 2^(alpha - 136)). The middle of each picture is behind the
player and its left and right ends are behind the camera.

The sun and the lamps are capped: the key light of each place stands for them.
"""

import sys
import urllib.request
from pathlib import Path

import numpy as np
from PIL import Image

OUTPUT = Path(__file__).resolve().parents[1] / "crates/face-render/data/places"
SOURCE = "https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/1k/{0}_1k.hdr"
# Place: photograph, key light (x, z) relative to the camera as in lighting.rs, width.
PLACES = {
    "studio": ("studio_small_03", (-0.45, 0.64), 256),
    "passport": ("studio_small_09", (-0.3, 0.86), 256),
    "stadium": ("preller_drive", (-0.62, 0.5), 256),
    "daylight": ("orlando_stadium", (-0.52, 0.46), 1024),
    "overcast": ("suburban_football_field", (-0.32, 0.5), 1024),
    "sunset": ("belfast_sunset", (-0.8, 0.55), 1024),
}


def read_hdr(data):
    """Radiance picture with run-length encoded rows."""
    head, _, rest = data.partition(b"\n\n")
    assert head.startswith(b"#?")
    size, _, body = rest.partition(b"\n")
    _, height, _, width = size.split()
    height, width, at = int(height), int(width), 0
    pixels = np.zeros((height, 4, width), np.uint8)
    for row in range(height):
        assert body[at : at + 2] == b"\x02\x02"
        at += 4
        for channel in range(4):
            x = 0
            while x < width:
                count = body[at]
                if count > 128:
                    pixels[row, channel, x : x + count - 128] = body[at + 1]
                    x, at = x + count - 128, at + 2
                else:
                    pixels[row, channel, x : x + count] = np.frombuffer(body, np.uint8, count, at + 1)
                    x, at = x + count, at + 1 + count
    exponent = np.ldexp(1.0, pixels[:, 3].astype(int) - 136)
    return pixels[:, :3].transpose(0, 2, 1) * exponent[..., None] * (pixels[:, 3] > 0)[..., None]


def encode(color):
    peak = np.maximum(color.max(-1), 1e-9)
    exponent = np.ceil(np.log2(peak * 256 / 255)).astype(int)
    rgb = np.clip(np.round(color * np.ldexp(1.0, 8 - exponent)[..., None]), 0, 255)
    return np.concatenate([rgb, np.clip(exponent + 128, 0, 255)[..., None]], -1).astype(np.uint8)


def main(folder):
    folder.mkdir(parents=True, exist_ok=True)
    OUTPUT.mkdir(parents=True, exist_ok=True)
    for place, (name, key, width) in PLACES.items():
        path = folder / f"{name}_1k.hdr"
        if not path.exists():
            request = urllib.request.Request(SOURCE.format(name), headers={"User-Agent": "asset-build-script"})
            path.write_bytes(urllib.request.urlopen(request, timeout=60).read())
        picture = read_hdr(path.read_bytes())
        height, full = picture.shape[:2]
        light = picture @ [0.2126, 0.7152, 0.0722]
        solid = np.sin((np.arange(height) + 0.5) / height * np.pi)[:, None]
        # Turn the brightest side towards the key light.
        bright = np.where(light > np.quantile(light, 0.995), light, 0) * solid
        angles = (np.arange(full) + 0.5) / full * 2 * np.pi
        sun = np.angle((bright.sum(0) * np.exp(1j * angles)).sum()) % (2 * np.pi)
        wanted = np.arctan2(key[0], -key[1]) + np.pi
        picture = np.roll(picture, round((wanted - sun) / (2 * np.pi) * full), axis=1)
        mean = (light * solid).sum() / (solid.sum() * full)
        peak = picture.max(-1, keepdims=True)
        picture *= np.minimum(1, 14 * mean / np.maximum(peak, 1e-9)) / mean
        step = full // width
        picture = picture.reshape(height // step, step, width, step, 3).mean((1, 3))
        Image.fromarray(encode(picture)).save(OUTPUT / f"{place}.png", optimize=True)
        print(place, name, (OUTPUT / f"{place}.png").stat().st_size // 1024, "KiB")


if __name__ == "__main__":
    main(Path(sys.argv[1] if len(sys.argv) > 1 else "target/places"))

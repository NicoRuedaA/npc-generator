"""Turn close pictures of skin into relief that repeats over the face.

    python tools/build_skin_micro.py <folder with the pictures>

The pictures were made with an image generator, see
crates/face-render/data/LICENSE-MICRO.txt: the relief is an estimate from
brightness (pores and creases are darker), not a measurement. Needs numpy,
scipy and Pillow.

Writes skin-micro.png, 128 is the mean height:
- red, green, blue: forehead, cheek and nose, 4 cm wide, repeating
- alpha: lips, LIPS_WIDTH by LIPS_HEIGHT mm around the middle of the mouth
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, zoom

OUTPUT = Path(__file__).resolve().parents[1] / "crates/face-render/data/skin-micro.png"
SIZE = 512
WIDTH = 40.0  # mm
# Must match `lipPlace` in mesh.frag.
LIPS_WIDTH, LIPS_HEIGHT = 56.0, 28.0
RANGE = 3.0  # standard deviations


def load(folder, part):
    (path,) = folder.glob(f"*_{part}.png")
    # The pictures are enlarged from 1024 pixels; there is no more in them.
    image = Image.open(path).convert("RGB").resize((1024, 1024), Image.LANCZOS)
    linear = (np.asarray(image, float) / 255.0) ** 2.2
    return np.log(np.maximum(linear @ [0.2126, 0.7152, 0.0722], 1e-3))


def relief(brightness, pixel, broadest):
    """Height without shades broader than `broadest` mm; `pixel` in mm."""
    height = brightness - gaussian_filter(brightness, broadest / pixel)
    # Fair hairs and glints are bright but not high.
    height = np.minimum(height, 1.2 * height.std())
    height = gaussian_filter(height, 0.04 / pixel)
    # As deep everywhere, so that repeating it does not show.
    deviation = np.sqrt(gaussian_filter(height**2, 2.5 * broadest / pixel))
    height /= deviation + 0.35 * deviation.mean()
    return (height - height.mean()) / height.std()


def repeat(height, size):
    """Cut a square that repeats without a seam: the margins are blended."""
    margin = height.shape[0] - size
    for _ in range(2):
        weight = np.clip(np.arange(size) / margin, 0.0, 1.0)[:, None]
        tail = np.zeros((size, height.shape[1]))
        tail[:margin] = height[size:]
        # Keeps the depth where two patterns are mixed.
        height = (height[:size] * weight + tail * (1.0 - weight)) / np.hypot(weight, 1.0 - weight)
        height = height.T
    return height


def patch(folder, part, corner, side, copies=1):
    brightness = load(folder, part)
    pixels = brightness.shape[0]
    x, y = (int(value * pixels) for value in corner)
    length = int(side * pixels)
    height = relief(brightness[y : y + length, x : x + length], WIDTH / pixels, 0.9)
    size = SIZE // copies
    height = zoom(height, size * 1.15 / length, order=1)
    return np.tile(repeat(height, size), (copies, copies))


def lips(folder):
    brightness = load(folder, "lips")
    # The mouth is from corner to corner 51 mm wide, 0.79 of the picture.
    scale = 0.79 * brightness.shape[0] / 51.0
    height = relief(brightness, 1.0 / scale, 1.1)
    center = (0.497 * brightness.shape[0], 0.498 * brightness.shape[0])
    across = (np.arange(SIZE) + 0.5) / SIZE - 0.5
    x = center[0] + across * LIPS_WIDTH * scale
    y = center[1] + across * LIPS_HEIGHT * scale
    from scipy.ndimage import map_coordinates

    height = map_coordinates(height, np.meshgrid(y, x, indexing="ij"), order=1, mode="nearest")
    # The line between the lips is drawn by the shader.
    seam = np.abs(across * LIPS_HEIGHT)
    return height * np.clip((seam - 0.8) / 1.2, 0.0, 1.0)[:, None]


def main():
    folder = Path(sys.argv[1])
    channels = [
        patch(folder, "forehead", (0.0, 0.0), 1.0),
        patch(folder, "cheek", (0.0, 0.0), 1.0),
        patch(folder, "nose", (0.03, 0.02), 0.47, copies=2),
        lips(folder),
    ]
    image = np.stack([np.clip(np.round(128.0 + height / RANGE * 127.0), 0, 255) for height in channels], -1)
    Image.fromarray(image.astype(np.uint8)).save(OUTPUT, optimize=True)


main()

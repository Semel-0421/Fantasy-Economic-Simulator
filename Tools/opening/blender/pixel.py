"""Pixel and sprite-sheet helpers. Imports nothing from Blender, so it is testable with plain Python."""
import math
from typing import NamedTuple


class Placement(NamedTuple):
    """How a layer shows on one frame."""
    x: float  # top-left corner in pixels, y down; whole at the layer's own size, unless the layer drifts or is scaled
    y: float
    scale: float = 1.0
    frame: int = 0  # sheet frame shown
    alpha: float = 1.0
    reveal: float = 1.0  # share of the width shown, from the left


def snap(v):
    """Nearest whole pixel; halves go up (Python's round() sends them to the even number)."""
    return math.floor(v + 0.5)


def sprite_frame(frame, frames, every, loop):
    """Index of the sheet frame shown at a video frame; each sheet frame stays for `every` video frames."""
    step = frame // every
    return step % frames if loop else max(0, min(step, frames - 1))

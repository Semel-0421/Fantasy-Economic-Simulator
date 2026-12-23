"""Port of src/pixel.ts. Imports nothing from Blender, so it is testable with plain Python."""
import math


def snap(v):
    """Nearest whole pixel; halves go up, as JavaScript's Math.round does (Python's round() does not)."""
    return math.floor(v + 0.5)


def sprite_frame(frame, frames, every, loop):
    """Index of the sheet frame shown at a video frame; each sheet frame stays for `every` video frames."""
    step = frame // every
    return step % frames if loop else min(step, frames - 1)

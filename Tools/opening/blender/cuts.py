"""The film's timeline. Imports nothing from Blender."""
from typing import NamedTuple

FPS = 60
WIDTH = 1600
HEIGHT = 900
TOTAL = 2700
MASTER_TOTAL = 2880  # the master holds the last picture 3 s longer, for the title


class Cut(NamedTuple):
    id: int
    start: int
    frames: int


CUTS = (
    Cut(1, 0, 240),
    Cut(2, 240, 300),
    Cut(3, 540, 300),
    Cut(4, 840, 360),
    Cut(5, 1200, 420),
    Cut(6, 1620, 240),
    Cut(7, 1860, 420),
    Cut(8, 2280, 420),
)


def cut_at(frame):
    """The cut a film frame belongs to."""
    for cut in CUTS:
        if cut.start <= frame < cut.start + cut.frames:
            return cut
    raise ValueError(f'frame {frame} is outside the film')

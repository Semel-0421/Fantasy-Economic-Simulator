"""The film's timeline. Imports nothing from Blender."""
from typing import NamedTuple

FPS = 30
WIDTH = 1600
HEIGHT = 900
TOTAL = 1350


class Cut(NamedTuple):
    id: int
    start: int
    frames: int


CUTS = (
    Cut(1, 0, 120),
    Cut(2, 120, 150),
    Cut(3, 270, 150),
    Cut(4, 420, 180),
    Cut(5, 600, 210),
    Cut(6, 810, 120),
    Cut(7, 930, 210),
    Cut(8, 1140, 210),
)


def cut_at(frame):
    """The cut a film frame belongs to."""
    for cut in CUTS:
        if cut.start <= frame < cut.start + cut.frames:
            return cut
    raise ValueError(f'frame {frame} is outside the film')

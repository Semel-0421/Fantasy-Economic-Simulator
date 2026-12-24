"""Where every layer is on every frame. Imports nothing from Blender. Frames count from the start of the cut."""
import math

from pixel import Placement, snap, sprite_frame

# Each cut's layers from back to front; a cut without art in is not here.
DEPTH = {
    1: ['c1/sky', 'c1/sun_glow', 'c1/sun', 'c1/clouds_far', 'c1/clouds_near', 'c1/hills', 'c1/smoke', 'c1/houses',
        'c1/ground', 'c1/window_glow', 'c1/fog_b', 'c1/handcart_empty', 'c1/fog_a', 'fill/black'],
}
SCALED = {1: set(DEPTH[1]) - {'fill/black'}}  # sampled smoothly, because their scale changes in the cut


def camera(cut, f):
    """The placement of each layer that shows on frame `f` of the cut."""
    return {1: _cut1}.get(cut, lambda f: {})(f)


def _cut1(f):
    last = 119
    cart = 1060, 700  # the push-in closes in on this point
    push = min(1, .5 - .5 * math.cos(math.pi * min(f / 111, 1)))
    far, village, near = ((1 - (1 - start) * (1 - push)) for start in (.990, .952, .909))
    middle = 1 - (1 - .980) * (1 - push)

    def at(x, y, scale, **kw):
        """x and y are the layer's corner once the push-in is over."""
        return Placement(cart[0] + (x - cart[0]) * scale, cart[1] + (y - cart[1]) * scale, scale, **kw)

    def moved(p, dx, dy=0):
        return p._replace(x=p.x + dx, y=p.y + dy)

    def hour(lag):
        return sum(f >= start + lag for start in (18, 44, 70))

    def fade(start, end):
        return start + (end - start) * f / last
    t = f / last
    rise = snap(12 * t) - 12, 60 - snap(60 * t)
    slow, fast = f // 4, f // 2  # 7.5 and 15 pixels a second, in whole pixels
    flicker = (0, .06, -.1, .04, -.05, .1, -.07, .02, -.04, .08, -.1, .03)[f // 10]
    layers = {
        'c1/sky': at(-16, -45, far, frame=sum(hour(lag) for lag in (0, 8, 16))),  # horizon, middle, top
        'c1/sun_glow': moved(at(1025, 174, far, frame=sum(f >= n for n in (24, 50, 76))), *rise),
        'c1/sun': moved(at(1225, 374, far), *rise),
        # The wind blows to the left, as the smoke leans; the near mist goes the other way.
        'c1/clouds_far': moved(at(-400, -45, far, frame=hour(6)), -slow),
        'c1/clouds_near': moved(at(-400, -45, far, frame=hour(6)), -fast),
        'c1/hills': at(-80, -45, middle, frame=hour(12)),
        'c1/smoke': at(291, -30, village, frame=10 * hour(12) + sprite_frame(f, 10, 3, True)),
        'c1/houses': at(-80, -45, village, frame=hour(18)),
        'c1/ground': at(-80, -45, village, frame=hour(24)),
        'c1/window_glow': at(367, 395, village, frame=(f >= 44) + (f >= 80), alpha=min(1, fade(1, .4) * (1 + flicker))),
        'c1/fog_b': moved(at(-400, -45, village, alpha=fade(.35, .15)), -slow),
        'c1/handcart_empty': at(-80, -45, village, frame=hour(30)),
        'c1/fog_a': moved(at(-400, -45, near, alpha=fade(.20, .10)), fast),
    }
    if f > 111:
        layers['fill/black'] = Placement(0, 0, alpha=(f - 111) / 8)
    return layers

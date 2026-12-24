"""Where every layer is on every frame. Imports nothing from Blender. Frames count from the start of the cut."""
import math

from pixel import Placement, sprite_frame

# Each cut's layers from back to front; a cut without art in is not here. `#next` is a second instance of the same art:
# the picture a layer is changing to, over the one it still shows.
DEPTH = {
    1: ['c1/sky', 'c1/sky#next', 'c1/sun_glow', 'c1/sun_glow#next', 'c1/sun', 'c1/clouds_far', 'c1/clouds_far#next',
        'c1/clouds_near', 'c1/clouds_near#next', 'c1/hills', 'c1/hills#next', 'c1/smoke_0', 'c1/smoke_1', 'c1/smoke_2',
        'c1/smoke_3', 'c1/houses', 'c1/houses#next', 'c1/ground', 'c1/ground#next', 'c1/window_glow',
        'c1/window_glow#next', 'c1/fog_b', 'c1/handcart_empty', 'c1/handcart_empty#next', 'c1/fog_a', 'fill/black'],
}
SCALED = {1: set(DEPTH[1]) - {'fill/black'}}  # sampled smoothly, because their scale changes in the cut
SEE_THROUGH = {'c1/sun_glow', 'c1/window_glow', 'c1/handcart_empty'}  # the handcart for its shadow


def camera(cut, f):
    """The placement of each layer that shows on frame `f` of the cut."""
    return {1: _cut1}.get(cut, lambda f: {})(f)


def ramp(f, start, frames=20):
    """0 until `start`, 1 from `frames` later, eased at both ends."""
    t = min(1, max(0, (f - start) / frames))
    return t * t * (3 - 2 * t)


def _cut1(f):
    t = f / 239
    cart = 1060, 700  # the push-in closes in on this point
    push = .5 - .5 * math.cos(math.pi * min(f / 222, 1))
    far, middle, village, near = (1 - (1 - start) * (1 - push) for start in (.990, .980, .952, .909))
    layers = {}

    def at(x, y, scale, **kw):
        """x and y are the layer's corner once the push-in is over."""
        return Placement(cart[0] + (x - cart[0]) * scale, cart[1] + (y - cart[1]) * scale, scale, **kw)

    def moved(p, dx, dy=0):
        return p._replace(x=p.x + dx, y=p.y + dy)

    def hour(lag):
        return sum(ramp(f, start + lag) for start in (32, 82, 132))

    def lit(key, light, p):
        """Shows the picture for `light` and, over it, the next one as far as the light is on its way to it."""
        picture, share = int(light), light % 1
        # Two see-through pictures add up, so there the lower one must be gone when the next takes its place.
        layers[key] = p._replace(frame=picture, alpha=p.alpha * (1 - share ** 2 if key in SEE_THROUGH else 1))
        if share:
            layers[f'{key}#next'] = p._replace(frame=picture + 1, alpha=p.alpha * share)

    def fade(start, end):
        return start + (end - start) * t
    rise = 12 * t - 12, 60 - 60 * t
    slow, fast = f / 8, f / 4  # 7.5 and 15 pixels a second
    flicker = 0, .06, -.1, .04, -.05, .1, -.07, .02, -.04, .08, -.1, .03, 0  # one value every 20 frames
    a, b = flicker[f // 20:][:2]
    glow = 1 + a + (b - a) * (.5 - .5 * math.cos(math.pi * (f % 20) / 20))

    lit('c1/sky', hour(0) + hour(16) + hour(32), at(-16, -45, far))  # horizon, middle, top
    lit('c1/sun_glow', hour(10), moved(at(1025, 174, far), *rise))
    layers['c1/sun'] = moved(at(1225, 374, far), *rise)
    # The wind blows to the left, as the smoke leans; the near mist goes the other way.
    lit('c1/clouds_far', hour(10), moved(at(-400, -45, far), -slow))
    lit('c1/clouds_near', hour(10), moved(at(-400, -45, far), -fast))
    lit('c1/hills', hour(20), at(-80, -45, middle))
    plume = at(291, -30, village, frame=sprite_frame(f, 60, 2, True))
    layers[f'c1/smoke_{int(hour(20))}'] = plume
    if share := hour(20) % 1:
        layers[f'c1/smoke_{int(hour(20)) + 1}'] = plume._replace(alpha=share)
    lit('c1/houses', hour(30), at(-80, -45, village))
    lit('c1/ground', hour(40), at(-80, -45, village))
    lit('c1/window_glow', ramp(f, 88) + ramp(f, 160), at(367, 395, village, alpha=min(1, fade(1, .4) * glow)))
    layers['c1/fog_b'] = moved(at(-400, -45, village, alpha=fade(.35, .15)), -slow)
    lit('c1/handcart_empty', hour(50), at(-80, -45, village))
    layers['c1/fog_a'] = moved(at(-400, -45, near, alpha=fade(.20, .10)), fast)
    if f > 223:
        layers['fill/black'] = Placement(0, 0, alpha=ramp(f, 223, 16))
    return layers

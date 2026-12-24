"""Where every layer is on every frame. Imports nothing from Blender. Frames count from the start of the cut."""
import math
from bisect import bisect_right

from pixel import Placement, snap, sprite_frame

SEASONS = 'spring', 'summer', 'autumn', 'winter'  # of cut 5
AIR = {'spring': ['c5/petals_spring'], 'summer': ['c5/leaves_summer'], 'autumn': ['c5/leaves_autumn'],  # what drifts by in each
       'winter': ['c5/snow', 'c5/snow_near']}

# Each cut's layers from back to front; a cut without art in is not here. `#next` is a second instance of the same art:
# the picture a layer is changing to, over the one it still shows.
DEPTH = {
    1: ['c1/sky', 'c1/sky#next', 'c1/sun_glow', 'c1/sun_glow#next', 'c1/sun', 'c1/clouds_far', 'c1/clouds_far#next',
        'c1/clouds_near', 'c1/clouds_near#next', 'c1/hills', 'c1/hills#next', 'c1/smoke_0', 'c1/smoke_1', 'c1/smoke_2',
        'c1/smoke_3', 'c1/houses', 'c1/houses#next', 'c1/ground', 'c1/ground#next', 'c1/window_glow',
        'c1/window_glow#next', 'c1/fog_b', 'c1/handcart_empty', 'c1/handcart_empty#next', 'c1/fog_a', 'fill/black',
        'c1/window_pane', 'c1/window_halo'],  # over the dark: the light that stays
    2: ['c2/desk', 'c2/signature_0', 'c2/signature_1', 'c2/coin_shadows', 'c2/coin#left', 'c2/coin#right', 'c2/coin#middle',
        'c2/sparkle#left', 'c2/sparkle#middle', 'c2/sparkle#right', 'c2/hand_push_0', 'c2/hand_push_1', 'c2/hand_push_2',
        'c2/hand_quill_0', 'c2/hand_quill_1', 'c2/hand_quill_2', 'c2/hand_quill_3', 'c2/glow', 'c2/candle',
        'c2/dark#0', 'c2/dark#1', 'c2/dark#2', 'c2/dark#3', 'c2/dark_1', 'c2/dark_2', 'c1/window_halo',
        'fill/amber', 'fill/white'],
    # The shots of cut 3: the exchange from above, the market, and its layers again (`#close`) at twice their size, without
    # those that are never in that view.
    3: ['c3/counter_top', 'c2/coin_shadows', 'c2/coin#left', 'c2/coin#right', 'c2/coin#middle', 'c3/crate_top', 'c2/hand_push_0',
        'c2/hand_push_1', 'c3/hand_trade',
        'c3/sky', 'c3/buildings', 'c3/ground', 'c3/merchant', 'c3/pennant#0', 'c3/pennant#1', 'c3/pennant#2', 'c3/pennant#3',
        'c3/stalls', 'c3/valance_red#0', 'c3/valance_red#1', 'c3/valance_red#2', 'c3/valance_teal#0', 'c3/valance_teal#1',
        'c3/valance_teal#2', 'c3/crate#3', 'c3/crate#2', 'c3/crate#1', 'c3/crate#0', 'c3/cart', 'c3/hero_load_0', 'c3/hero_load_1',
        'c3/sky#close', 'c3/buildings#close', 'c3/ground#close', 'c3/merchant#close', 'c3/stalls#close', 'c3/valance_red#close0',
        'c3/valance_red#close1', 'c3/valance_red#close2', 'c3/crate#close3', 'c3/crate#close2', 'c3/crate#close1',
        'c3/cart#close', 'c3/cart_wobble#close', 'c3/hero_load_2#close', 'c3/hero_load_3#close', 'c3/hero_load_4#close',
        'c3/hero_load_5#close', 'fill/white'],
    4: ['c4/sky', 'c4/field', 'c4/portcullis', 'c4/ground', 'c3/pennant#0', 'c3/pennant#1', 'c4/wall', 'c4/hero_pull_0',
        'c4/hero_pull_1', 'c4/hero_pull_2', 'c4/hero_pull_3', 'c4/hero_pull_4',
        'c4/wheel_back#0', 'c4/wheel_back#1', 'c4/cart_back', 'c4/luna_0', 'c4/luna_1', 'c4/luna_2', 'c4/luna_3', 'c4/luna_4',
        'c4/sparkle', 'fill/white'],
    # Of cut 5 each season is a whole picture of its own. It lies over the next season, and ends at the middle of the tree
    # trunk that passes. These are all the 50 layers that the camera has room for.
    5: [key for s in reversed(SEASONS) for key in (
        f'c5/sky_{s}', f'c5/far_{s}', f'c5/trees_{s}', *(['c5/eyes#0', 'c5/eyes#1'] if s == 'autumn' else []), f'c5/ground_{s}',
        f'c5/shade#{s}', f'c5/handcart_{s}', f'c5/wheel_{s}', f'c5/hero_walk_{s}_0', f'c5/hero_walk_{s}_1', f'c5/near_{s}', *AIR[s])]
       + ['c5/wipe_trunk', 'fill/white', 'c5/snow_close'],  # the closest snow goes on falling over the white
}
# The first frame of each shot of a cut, counted from the cut's start, from 0 on; the cut's drawers extend their own entry.
SHOTS = {1: (0,), 2: (0,), 3: (0, 60, 120), 4: (0,), 5: (0,), 6: (0,), 7: (0,), 8: (0,)}
SCALED = {  # sampled smoothly, because they move or their scale changes in the cut
    1: set(DEPTH[1]) - {'fill/black'},
    2: set(DEPTH[2]) - {'c2/desk', 'c2/signature_0', 'c2/signature_1', 'c2/glow', 'c2/candle', 'fill/amber', 'fill/white'}
       - {'c2/dark#0', 'c2/dark#1', 'c2/dark#2', 'c2/dark#3', 'c2/dark_1', 'c2/dark_2'},  # scaled, but their edge stays hard
    3: {key for key in DEPTH[3] if '#close' not in key} - {'fill/white'},  # twice as large on whole pixels needs no smoothing
    4: set(DEPTH[4]) - {'c4/sky', 'fill/white'},
    5: set(DEPTH[5]) - {f'c5/{name}{s}' for name in ('sky_', 'wheel_', 'shade#') for s in SEASONS} - {'c5/wipe_trunk', 'fill/white'},
}
SEE_THROUGH = {'c1/sun_glow', 'c1/window_glow'}  # any other layer with `#next` must have only clear and solid pixels


def camera(cut, f):
    """The placement of each layer that shows on frame `f` of the cut."""
    return {1: _cut1, 2: _cut2, 3: _cut3, 4: _cut4, 5: _cut5}.get(cut, lambda f: {})(f)


def ramp(f, start, frames=20):
    """0 until `start`, 1 from `frames` later, eased at both ends."""
    t = min(1, max(0, (f - start) / frames))
    return t * t * (3 - 2 * t)


def glide(f, start, frames, ease):
    """0 to 1 at a steady speed that is eased in and out over `ease` frames: a lower top speed than `ramp`."""
    def begun(t):
        s = min(t / ease, 1)
        return ease * (s ** 3 - s ** 4 / 2) + max(0, t - ease)
    t = min(frames, max(0, f - start))
    whole = frames - ease
    return begun(t) / whole if t <= frames / 2 else 1 - begun(frames - t) / whole


SIGNATURE = 400, 120  # the size of a picture of c2/signature_0 and _1
WRITING = 60, 120  # the frames in which the 64 pictures of the writing hand run
INK_FROM = 11  # the hand's picture with which the ink begins; there is one picture of the ink for each of the hand
# The signature: how high above its line the pen turns (a top after every bottom), and how far it swings to the side
# there. The hand and the ink are both drawn along it.
TURNS = 20, 78, -6, 22, -28, 34, -2, 12, 2, 66, -26, 58, -12
SWING = 2, 18, 18, 18, 17, 17, 15, 8, 13, 17, 17, 14, -2


def writing_x(f):
    """How far along the signature the writing arm is, in pixels."""
    return 10 + 382 * glide(f, 80, 91, 16)


def pen(f):
    """The quill's tip on the signature at frame `f`, in its pixels: the arm glides, the fingers draw loops of many
    sizes and a closing sweep around it."""
    along = (writing_x(f) - 10) / 382 * (len(TURNS) - 1)
    k = min(len(TURNS) - 2, int(along))
    t = (1 - math.cos(math.pi * (along - k))) / 2
    high, wide = (v[k] + (v[k + 1] - v[k]) * t for v in (TURNS, SWING))
    return writing_x(f) + wide * math.sin(math.pi * along) + .02 * high, 84 - high


def writing(f):
    """The picture of the writing hand (0..63) on frame `f`."""
    return min(63, max(0, f - WRITING[0]) * 64 // WRITING[1])


def drawn_at(k):
    """The moment of `pen` that picture `k` of the writing hand shows: the middle of its time."""
    return WRITING[0] + (k + .5) * WRITING[1] / 64


def arm_gives(f):
    """How far the arm goes along with the pen's way around the middle of its stroke, x and y down, in pixels."""
    x, y = pen(f)
    return .3 * (x - writing_x(f)), .3 * (y - SIGNATURE[1] / 2)


def arm_drawn(k):
    """The same in picture `k` of the writing hand: whole art pixels, so that the sleeve is the same in every picture."""
    return tuple(2 * snap(v / 2) for v in arm_gives(drawn_at(k)))


WINDOW = 526, 556  # the middle of the lit window's panes when cut 1's push-in is over
FLAME = 220, 214  # the middle of the candle's flame in cut 2, where cut 1's light ends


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
    plume = at(299, -30, village, frame=sprite_frame(f, 60, 2, True))
    layers[f'c1/smoke_{int(hour(20))}'] = plume
    if share := hour(20) % 1:
        layers[f'c1/smoke_{int(hour(20)) + 1}'] = plume._replace(alpha=share)
    lit('c1/houses', hour(30), at(-80, -45, village))
    lit('c1/ground', hour(40), at(-80, -45, village))
    lit('c1/window_glow', ramp(f, 88) + ramp(f, 160), at(367, 395, village, alpha=min(1, fade(1, .4) * glow)))
    layers['c1/fog_b'] = moved(at(-400, -45, village, alpha=fade(.35, .15)), -slow)
    lit('c1/handcart_empty', hour(50), at(-80, -45, village))
    layers['c1/fog_a'] = moved(at(-400, -45, near, alpha=fade(.20, .10)), fast)
    if f <= 180:
        return layers

    # The camera leaves the cart for the lit window. The nearer a layer, the more it moves and grows, as in the push-in.
    go = ramp(f, 188, 51) ** 1.8  # slow at first: until 210 a line of text lies over the sky
    zoom = 2 ** go - 1
    pan = [(b - a) * go for a, b in zip(WINDOW, FLAME)]
    depth = {'c1/hills': .42, 'c1/fog_a': 1.9, **dict.fromkeys(
        ('c1/sky', 'c1/sun', 'c1/sun_glow', 'c1/clouds_far', 'c1/clouds_near'), .21)}  # the rest is the village: 1

    def closer(p, share=1.):
        scale = 1 + zoom * share
        return p._replace(x=WINDOW[0] + (p.x - WINDOW[0]) * scale + pan[0] * share,
                          y=WINDOW[1] + (p.y - WINDOW[1]) * scale + pan[1] * share, scale=p.scale * scale)
    layers = {key: closer(p, depth.get(key.split('#')[0], 1.)) for key, p in layers.items()}

    # The dark takes all but the window's light, which at last draws together to the point where the candle will catch.
    # The panes go first, so that the glow is never the smaller of the two.
    dark, shrink = glide(f, 188, 46, 10) ** 2, 1 - .8 * ramp(f, 229, 10)
    light = layers['c1/window_glow']
    layers['fill/black'] = Placement(0, 0, alpha=dark)
    layers['c1/window_pane'] = closer(at(500, 527, village, alpha=ramp(f, 180, 10) * (1 - ramp(f, 217, 12))))
    half = 160 * light.scale * (1 - shrink)
    layers['c1/window_halo'] = light._replace(frame=0, x=light.x + half, y=light.y + half, scale=light.scale * shrink,
                                                alpha=dark * (light.alpha + (1 - light.alpha) * ramp(f, 205, 24)))
    return layers


WRITING_TIP = 66, 330  # the quill's tip in the pictures of hand_quill while the pen is on the middle of a stroke
COINS = {'left': (1036, 372), 'middle': (1130, 344), 'right': (1208, 404)}  # where they lie before the hand comes
COIN_SHADOWS = 1020, 330, 320, 192  # the corner and the size of the picture of all their shadows
GLINTS = {'left': 264, 'middle': 268, 'right': 272}  # the first frame of each, once the hand has left the coins
PUSH = 223, 35, 180  # the first frame of the push, its length and how far up the desk it goes, away from the signer


# The black pictures with a hole: name, size and the hole's radius. None is shown at more than three times its size, so that
# the steps of its edge stay small. The large ones cover the frame at their own size.
DARK = ('dark', 900, 120), ('dark_1', 2800, 360), ('dark_2', 2800, 1080)


def light_reach(f):
    """How far the candle's light reaches: it leaps out of the point, slows, and passes the farthest corner by 60."""
    return 1600 * math.exp(-5.67 * (1 - min(f / 60, 1)) ** 1.76)


def _candle_light(f):
    """The point of light that cut 1 ends with, and the dark round the candle, whose hole opens from there."""
    layers = {}
    if f < 20:
        size = .4 + .5 * ramp(f, 0, 14)
        layers['c1/window_halo'] = Placement(FLAME[0] + 2 - 160 * size, FLAME[1] - 2 - 160 * size, size, alpha=1 - ramp(f, 6, 14))
    if 0 < f < 60:
        reach, n, name = light_reach(f), 0, 'dark'
        while name == 'dark':  # the small one does not cover the frame: each lies round the one before, a large one last
            name, wide, hole = next(d for d in DARK if reach <= 3 * d[2])
            size = reach / hole
            layers[f'c2/dark#{n}' if name == 'dark' else f'c2/{name}'] = Placement(
                FLAME[0] - wide / 2 * size, FLAME[1] - wide / 2 * size, size)
            reach, n = reach * 3.4, n + 1
    return layers


def _cut2(f):
    layers = _candle_light(f)
    if f == 0:
        return layers
    flicker = .05 * (math.sin(f / 17) ** 2 + math.sin(f / 11) ** 2) * (1 - ramp(f, 250, 40))
    layers |= {'c2/desk': Placement(0, 0), 'c2/glow': Placement(0, 0, alpha=1 - flicker),
               'c2/candle': Placement(140, 120, frame=sprite_frame(f - 20, 60, 2, True))}
    if f < 20:  # the light has not reached the rest
        return layers
    if f > 80:
        ink = writing(min(f, 171)) - INK_FROM
        layers[f'c2/signature_{ink // 25}'] = Placement(520, 540, frame=ink % 25)
    push = -PUSH[2] * glide(f, *PUSH[:2], 10)
    layers['c2/coin_shadows'] = Placement(COIN_SHADOWS[0], COIN_SHADOWS[1] + push)
    for name, (x, y) in COINS.items():
        layers[f'c2/coin#{name}'] = Placement(x, y + push)
    if f < 200:
        picture = writing(f)
        away, come = ramp(f, 171, 29), 1 - ramp(f, 24, 54)
        # The pictures change every second frame, so the layer adds what the arm has moved since then, or it would shake.
        # `rest` keeps the arm on whole pixels until it sets off.
        rest = [a - b for a, b in zip(arm_gives(WRITING[0]), arm_drawn(0))]
        dx, dy = (now - then - r for now, then, r in zip(arm_gives(f), arm_drawn(picture), rest))
        layers[f'c2/hand_quill_{picture // 16}'] = Placement(
            520 + writing_x(f) - WRITING_TIP[0] + 70 * come + 700 * away + dx,
            600 - WRITING_TIP[1] + 50 * come + 330 * away + dy,
            frame=picture % 16)
    else:
        picture = min(35, (f - 200) // 2)
        # It reaches out to the coins' near side, gathers, pushes with them as one, slides a little too far, then draws
        # back so far that the coins lie open before the white.
        away, back = 1 - ramp(f, 198, 21), ramp(f, 262, 18)
        reach = -24 * (ramp(f, 203, 9) - ramp(f, 214, 9)) - 8 * (ramp(f, 249, 10) - ramp(f, 259, 9))
        layers[f'c2/hand_push_{picture // 12}'] = Placement(
            854 + 150 * away + 14 * back, 322 + push + reach + 590 * away + 110 * back, frame=picture % 12)
    for name, start in GLINTS.items():
        if start <= f < start + 24:
            layers[f'c2/sparkle#{name}'] = Placement(  # on the painted highlight
                COINS[name][0] - 10, COINS[name][1] - 2 + push, frame=sprite_frame(f - start, 12, 2, False))
    if f > 275:  # the candle's colour comes first, so that the dark does not turn grey on its way to white
        layers['fill/amber'] = Placement(0, 0, alpha=ramp(f, 275, 21))
        layers['fill/white'] = Placement(0, 0, alpha=ramp(f, 275, 24))
    return layers


LANDS = 120, 180, 210, 240  # the frames of cut 3 on which the four crates land on the cart
TAKES = 74, 154, 195, 225  # and on which the protagonist lifts them off the counter
PUSHES = (86, 24), (158, 22), (198, 14)  # the merchant pushes the next one to the counter's end: first frame and length
SLAP = 270  # the protagonist's hand comes down on the load
SHAKE = (0, 5), (-3, -4), (2, 3), (-2, -2), (1, 1)  # how far the picture is thrown on each frame from an impact on


def shake(f, hits):
    return next((SHAKE[f - hit] for hit in hits if 0 <= f - hit < len(SHAKE)), (0, 0))


def wobble(f):
    """How far the upper crates are tipped after the slap, -1..1."""
    t = f - SLAP
    return math.exp(-t / 8) * math.sin(2 * math.pi * t / 11) if t > 0 else 0.


# The merchant's pictures: 0 is the greeting, 15 the hand almost on the crate; from 16 on the body leans, from -.3 to 1; from
# 30 on the raised hand waves from the left to the right.
TRADER_LEANS, TRADER_WAVES, TRADER_PICTURES = 16, 30, 47
TRADER_SWAY = 7  # how far his shoulders go, in art pixels


def trader_lean(picture):
    return (picture - TRADER_LEANS - 3) / 10 if TRADER_LEANS <= picture < TRADER_WAVES else 0.


def trader_reach(picture):
    """How far right of the merchant's hips the palm lies that pushes, in art pixels."""
    return 50 + 9 * max(0., trader_lean(picture))


def trading(f):
    """The merchant's picture on frame `f` of cut 3, not yet rounded: his hand lies on the last crate and pushes three
    times; when that crate is taken too, it rises and waves."""
    up = f - TAKES[3]
    if up >= 24:
        return TRADER_WAVES + 8 + 8 * math.sin(2 * math.pi * (up - 24) / 24) * ramp(up, 24, 12)
    if up > 0:
        return (TRADER_LEANS - 1) * (1 - ramp(up, 0, 24))
    lean = 0.
    for start, long in PUSHES:
        lean += -.3 * ramp(f, start - 9, 9) + 1.3 * ramp(f, start, long) - ramp(f, start + long + 2, 14)
    return TRADER_LEANS + 3 + 10 * max(-.3, min(1, lean))


def _exchange(f):
    """Cut 3's first shot, from above. The coins go up and the crate comes down until it stops with a thud; then the
    hands change places and each draws home what it has got."""
    dx, dy = shake(f, (30,))
    layers = {'c3/counter_top': Placement(dx - 8, dy - 8)}

    def put(key, x, y, **kw):
        layers[key] = Placement(x + dx, y + dy, **kw)
    home = max(0, (f - 46) / 14) ** 1.8  # both draw at the same time
    coins = 60 - 80 * (1 - (1 - min(1, f / 28)) ** 2) - 100 * home
    box = -330 * (1 - min(1, f / 30) ** 1.2) + 200 * home
    put('c2/coin_shadows', COIN_SHADOWS[0], COIN_SHADOWS[1] + coins)
    for name, (x, y) in COINS.items():
        put(f'c2/coin#{name}', x, y + coins)
    put('c3/crate_top', 312, -150 + box)
    over = ramp(f, 31, 15)  # each hand on its way to the other thing: his own low, the merchant's high
    arc = math.sin(math.pi * over)
    picture = round(20 * (1 - ramp(f, 29, 8) + ramp(f, 36, 10)))
    x, y = 854 - 540 * over, (322 + coins) * (1 - over) + (258 + box) * over + 120 * arc
    tx, ty = 190 + 556 * over, (box - 360) * (1 - over) + (coins - 355) * over
    put(f'c2/hand_push_{picture // 12}', x, y, frame=picture % 12)
    put('c3/hand_trade', tx, ty, frame=picture)
    if f < 13:
        layers['fill/white'] = Placement(0, 0, alpha=1 - ramp(f, -1, 13))
    return layers


CLOSE = 370, 400  # the corner of the part of the market that the third shot shows at twice its size


def _cut3(f):
    if f < SHOTS[3][1]:
        return _exchange(f)
    layers, close = {}, f >= SHOTS[3][2]
    dx, dy = shake(f, LANDS)
    pan = 2.5 * (f - 60)  # the camera passes along the stalls
    if close:  # it follows each crate to the cart and arrives with it, then goes back for the next, and rests at the end
        pan = 74 - 14 * ramp(f, 122, 30) + 100 * ramp(f, 154, 26) - 44 * ramp(f, 182, 14) + 54 * ramp(f, 194, 16) \
            - 36 * ramp(f, 212, 13) + 46 * ramp(f, 224, 16)

    def stand(key, x, y, near=1., **kw):
        """`x` and `y` are the corner before the pan; `near` is the layer's share of it."""
        if close:
            key = f'{key}{"" if "#" in key else "#"}'.replace('#', '#close')
            layers[key] = Placement(round(2 * x) - round(2 * near * pan) - 2 * CLOSE[0] + dx, round(2 * y) - 2 * CLOSE[1] + dy, 2, **kw)
        else:
            layers[key] = Placement(x - near * pan, y, **kw)

    def breeze(late):
        return sprite_frame(f + late, 60, 2, True)
    stand('c3/sky', 0, 0, 1 / 6)
    stand('c3/buildings', 0, 0, 1 / 2)
    stand('c3/ground', 0, 0)
    stand('c3/stalls', 0, 0)
    slid = [ramp(f, *push) for push in PUSHES]
    trade = trading(f)  # his palm stays on the last crate's edge, within an art pixel: he walks along behind the counter
    stand('c3/merchant', 622 - 2 * trader_reach(trade) - 76 * (3 - sum(slid)), 436 + 2 * math.sin(2 * math.pi * f / 110),
          frame=round(trade))
    for name, left, late in (('red', 118, 0), ('teal', 716, 50)):
        for n in range(3):
            if name == 'red' or not close:
                stand(f'c3/valance_{name}#{n}', 2 * (left + 100 * n - 2), 416, frame=breeze(late))
    if not close:
        for n, (x, late) in enumerate(((118, 0), (329, 46), (716, 22), (927, 78))):
            stand(f'c3/pennant#{n}', 2 * x, 212, frame=breeze(late))
    for n, take in enumerate(TAKES):
        if f < take:  # from then on it is in the protagonist's hands, on the same pixels
            stand(f'c3/crate#{n}', 780 - 76 * (n - sum(slid[:n])), 568)
    if f > SLAP:
        stand('c3/cart_wobble', 832, 444, frame=4 + round(4 * wobble(f)))
    else:
        stand('c3/cart', 832, 444, frame=sum(f >= land for land in LANDS))
    sheet, picture = (2 + (f - 120) // 45, (f - 120) % 45) if close else divmod(f - 60, 30)
    stand(f'c3/hero_load_{sheet}', 838 if sheet == 5 else 760, 458, frame=picture)  # the last sheet begins farther right
    return layers


STEP = .13  # a step of cut 4's protagonist, where the gate is 1 from the camera: .41 of his height
WHEEL = 102.6  # degrees that a wheel of the cart turns in a step: 132 pixels on a radius of 74, at his distance
RISE = 426  # how far the portcullis goes up
ENTER, LEAVE = 75, 270  # the frames between which Luna is in cut 4
LUNA_FRAMES = *range(74, 104, 2), *range(104, 119), *range(120, 270, 2)  # the frame from which each of her pictures shows: one a frame while the arm goes up


def gate_walk(f):
    """In frame `f` of cut 4: how much larger the gate has become, the cart's scale, and the steps the protagonist has made."""
    gone = (1 - 1 / 2.3) * glide(f, 150, 209, 60)  # the camera's way, the gate being 1 away; at the end it is out of the picture
    steps = f / 30  # one on every beat
    return 1 / (1 - gone), .56 / (.56 + STEP * steps - gone), steps  # the cart starts at .56 and leaves the camera behind


def rolled(f):
    """The cart's scale on the drawn field, and how far it has rolled there, in steps. The field is one flat picture that
    hardly grows, so his feet hold to it only if he walks away along it as fast as his pictures step."""
    away = .56 / gate_walk(min(f, 150))[1] * math.exp(sum(gate_walk(k + .5)[1] for k in range(150, f)) * STEP / 30 / .56)
    return (1 + glide(f, 150, 209, 60) / 10) * .56 / away, (away - .56) / STEP


def risen(f):
    """How far the portcullis is up: it reaches the top on beat 2 at full speed, goes a little too far and settles."""
    speed = RISE / 48
    if f < 60:
        return speed * (f * f / 48 if f < 24 else f - 12)
    return RISE + speed / .5 * math.exp(-.35 * (f - 60)) * math.sin(.5 * (f - 60))


def luna_way(f):
    """How far Luna is from her place: the tips of her ears look into the picture and duck, then she springs up, gathers, throws the arm
    up and bobs as she waves."""
    t = max(0, f - 81)
    t = t * t / 6 if t < 3 else t - 1.5  # she needs three frames to get up speed
    off = math.exp(-.307 * t) * (math.cos(.24 * t) + 1.28 * math.sin(.24 * t)) * (1 - .18 * ramp(f, ENTER - 3, 7))
    act = 4 * (ramp(f, 79, 3) - ramp(f, 82, 3)) + 9 * ramp(f, 100, 8) - 17 * ramp(f, 108, 9) + 8 * ramp(f, 116, 9)
    bob = -3 * (1 - math.cos(math.pi * (f - 120) / 15)) if 120 <= f < 240 else 0
    return 150 * off, 560 * off + act + bob


def _cut4(f):
    push, (cart, turned) = gate_walk(f)[0], rolled(f)
    layers = {'c4/sky': Placement(0, 0)}
    dx, dy = shake(f, (60,))

    def at(key, x, y, scale, near=1, **kw):
        """`x` and `y` are the corner at scale 1, from the vanishing point (800, 520); the shake is `near` as strong."""
        layers[key] = Placement(800 + x * scale + round(near * dx), 520 + y * scale + round(near * dy), scale, **kw)
    at('c4/field', -880, -565, (10 + glide(f, 150, 209, 60)) / 11, .5)  # at first exactly as wide as the picture
    at('c4/portcullis', -800, -520 - round(risen(f)), push)
    at('c4/ground', -808, -530, push)
    at('c4/wall', -808, -530, push)
    for n, (x, late) in enumerate(((204, 0), (1396, 46))):  # cut 3's flags on the towers' roofs
        at(f'c3/pennant#{n}', x - 950, -524, push, frame=sprite_frame(f + late, 60, 2, True))
    jolt = 1.5 * math.sin(2 * math.pi * f / 30)
    at(f'c4/hero_pull_{f // 72}', -120, -80, cart, frame=f % 72)  # his feet stay on their spots of the ground: every frame has its picture
    for n in (0, 1):
        at(f'c4/wheel_back#{n}', -160 + 232 * n, 164, cart, frame=int(2 * WHEEL * turned) % 60)
    at('c4/cart_back', -200, 32 + jolt, cart)
    if ENTER <= f < LEAVE:  # Luna, half as far from the camera as the gate: it passes her
        x, y = luna_way(f)
        near = .5 / (.5 - (1 - 1 / push))
        picture = bisect_right(LUNA_FRAMES, f) - 1
        at(f'c4/luna_{picture // 21}', round(x), round(y) - 186, near, frame=picture % 21)
        if 150 <= f < 170:
            at('c4/sparkle', 176, -260, near, frame=f - 150)
    if f > 319:
        layers['fill/white'] = Placement(0, 0, alpha=ramp(f, 319, 40))
    return layers


ROAD = 4  # pixels a frame at which cut 5's road passes: the feet and the wheel are drawn for this speed
PASSING = {'far': ROAD / 8, 'trees': ROAD / 2, 'ground': ROAD, 'near': ROAD * 1.5}  # the farther, the slower
WIPES = 120, 210, 330  # the beats on which a tree trunk stands in the middle of the frame, with the next season behind it
TRUNK = 520  # the width of its picture
WIDTHS = {'sky': 1600, 'far': 1820, 'trees': 2440, 'ground': 3280, 'near': 4120, 'shade': 640, 'handcart': 520, 'wheel': 200,
          'hero': 268, 'eyes': 96, 'petals': 2000, 'leaves': 2000}  # of cut 5's pictures
EYES = (222, 500, 210), (290, 512, 222)  # where the robbers' eyes are in the wood's picture, and when they open
LIDS = 2, 2, 2, 2, 1, 1, 1, *[0] * 31, 1, 1, 1, 2, 2, 2, 2, 2, 2, 1, 1, 1, *[0] * 16, 1, 1, 1, 2, 2, 2, 2  # they open, blink and shut
GUST = 334  # the frame from which the near snow falls faster; what comes down from then on is denser and denser
THICK = 352  # the frame from which the closest snow comes down


def trunk(t):
    """The x of the trunk's middle, `t` frames after its beat: a little slower there than at the frame's edges."""
    return 800 - 2 * round(43 * t + .009 * t ** 3)


def _cut5(f):
    layers = {}
    jolt = 1.5 * math.sin(2 * math.pi * f / 30)
    sway = 14 * math.sin(2 * math.pi * f / 150)
    edges = [-1, *(trunk(f - beat) for beat in WIPES), 1600]  # between two of them, one season
    for n, s in enumerate(SEASONS):
        if edges[n] >= 1600 or edges[n + 1] <= 0:
            continue
        since = f - (0, *WIPES)[n] + 12  # it is there, behind the trunk, 12 frames before its beat
        shown = {f'c5/sky_{s}': Placement(0, 0)}
        for name, speed in PASSING.items():
            shown[f'c5/{name}_{s}'] = Placement(-speed * f, 680 if name == 'near' else 0)
        shown[f'c5/shade#{s}'] = Placement(-8, 740)
        shown[f'c5/handcart_{s}'] = Placement(50, 372 + jolt, frame=f // 2 % 30)
        shown[f'c5/wheel_{s}'] = Placement(156, 564, frame=f % 60)
        # The shaft is in the walker's picture too. A foot lands on every beat.
        shown[f'c5/hero_walk_{s}_{f % 120 // 60}'] = Placement(432, 412 + jolt, frame=f % 60)
        if s == 'autumn':
            for i, (x, y, start) in enumerate(EYES):  # they stand in the wood and pass with it
                if 0 <= f - start < len(LIDS):
                    shown[f'c5/eyes#{i}'] = Placement(x + 1600 - PASSING['trees'] * f, y, frame=LIDS[f - start])
        if s == 'winter':
            shown['c5/snow'] = Placement(sway - 14 - 2.5 * since, 3 * since % 900 - 900)
            gust = .2 * min(max(0, f - GUST), 30) ** 2 + 12 * max(0, f - GUST - 30)
            shown['c5/snow_near'] = Placement(sway - 14 - 5 * since - .3 * gust, 6 * since + gust - 1460)
            if f >= THICK:
                shown['c5/snow_close'] = Placement(sway - 14 - 12 * (f - THICK), 36 * (f - THICK) - 2420)
        else:
            across, down = {'spring': (1.5, 1.8), 'summer': (2.2, 1.6), 'autumn': (2, 3)}[s]
            shown[AIR[s][0]] = Placement(sway - 14 - across * since, down * since - 500)
        for key, p in shown.items():
            if edges[n + 1] < 1600:  # the season ends behind the trunk
                width = WIDTHS[key[3:].replace('#', '_').split('_')[0]]
                p = p._replace(reveal=min(1, (edges[n + 1] - p.x) / width))
            if p.reveal > 0:
                layers[key] = p
    for beat in WIPES:
        if -TRUNK / 2 < trunk(f - beat) < 1600 + TRUNK / 2:
            layers['c5/wipe_trunk'] = Placement(trunk(f - beat) - TRUNK // 2, 0)
    if f < 24:
        layers['fill/white'] = Placement(0, 0, alpha=1 - ramp(f, -1, 25))
    elif f > 398:  # by now the snow has whitened most of the picture
        layers['fill/white'] = Placement(0, 0, alpha=ramp(f, 398, 16))
    return layers

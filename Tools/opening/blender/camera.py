"""Where every layer is on every frame. Imports nothing from Blender. Frames count from the start of the cut."""
import math

from pixel import Placement, sprite_frame

SEASONS = 'spring', 'summer', 'autumn', 'winter'  # of cut 5

# Each cut's layers from back to front; a cut without art in is not here. `#next` is a second instance of the same art:
# the picture a layer is changing to, over the one it still shows.
DEPTH = {
    1: ['c1/sky', 'c1/sky#next', 'c1/sun_glow', 'c1/sun_glow#next', 'c1/sun', 'c1/clouds_far', 'c1/clouds_far#next',
        'c1/clouds_near', 'c1/clouds_near#next', 'c1/hills', 'c1/hills#next', 'c1/smoke_0', 'c1/smoke_1', 'c1/smoke_2',
        'c1/smoke_3', 'c1/houses', 'c1/houses#next', 'c1/ground', 'c1/ground#next', 'c1/window_glow',
        'c1/window_glow#next', 'c1/fog_b', 'c1/handcart_empty', 'c1/handcart_empty#next', 'c1/fog_a', 'fill/black'],
    2: ['c2/desk', 'c2/signature_0', 'c2/signature_1', 'c2/coin#left', 'c2/coin#right', 'c2/coin#middle', 'c2/hand_push_0',
        'c2/hand_push_1', 'c2/hand_push_2', 'c2/hand_quill_0', 'c2/hand_quill_1', 'c2/hand_quill_2', 'c2/hand_quill_3', 'fill/black',
        'c2/glow', 'c2/candle', 'c2/sparkle#left', 'c2/sparkle#middle', 'c2/sparkle#right', 'fill/amber',
        'fill/white'],
    3: ['c3/sky', 'c3/buildings', 'c3/ground', 'c3/merchant', 'c3/pennant#0', 'c3/pennant#1', 'c3/pennant#2', 'c3/pennant#3',
        'c3/stalls', 'c3/valance_red#0', 'c3/valance_red#1', 'c3/valance_red#2', 'c3/valance_teal#0', 'c3/valance_teal#1',
        'c3/valance_teal#2', 'c3/crate#3', 'c3/crate#2', 'c3/crate#1', 'c3/crate#0', 'c3/cart', 'c3/hero_load_0',
        'c3/hero_load_1', 'fill/white'],
    4: ['c4/sky', 'c4/field', 'c4/portcullis', 'c4/ground', 'c3/pennant#0', 'c3/pennant#1', 'c4/wall', 'c4/hero_pull',
        'c4/wheel_back#0', 'c4/wheel_back#1', 'c4/cart_back', 'c4/luna_raise', 'c4/luna_wave_0', 'c4/luna_wave_1', 'fill/white'],
    # Of cut 5 each season has its own pictures; they lie over those of the season before.
    5: [f'c5/{name}_{s}' for name in ('sky', 'far', 'trees') for s in SEASONS] + ['c5/eyes#0', 'c5/eyes#1']
       + [f'c5/ground_{s}' for s in SEASONS] + ['c5/shade'] + [f'c5/{name}_{s}' for name in ('handcart', 'wheel') for s in SEASONS]
       + [f'c5/hero_walk_{s}_{n}' for s in SEASONS for n in (0, 1)] + ['c5/snow#0', 'c5/snow#1'] + [f'c5/near_{s}' for s in SEASONS]
       + ['c5/snow_near#0', 'c5/snow_near#1', 'c5/snow_near#2', 'c5/snow_near#3', 'fill/white'],
}
SCALED = {  # sampled smoothly, because they move or their scale changes in the cut
    1: set(DEPTH[1]) - {'fill/black'},
    2: set(DEPTH[2]) - {'c2/desk', 'c2/signature_0', 'c2/signature_1', 'c2/glow', 'c2/candle', 'fill/black', 'fill/amber', 'fill/white'},
    3: set(DEPTH[3]) - {'fill/white'},
    4: set(DEPTH[4]) - {'c4/sky', 'fill/white'},
    5: set(DEPTH[5]) - {f'c5/{name}_{s}' for name in ('sky', 'wheel') for s in SEASONS} - {'c5/shade', 'fill/white'},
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


WRITING_TIP = 66, 330  # the quill's tip in the pictures of hand_quill while the pen is on the middle of a stroke
COINS = {'left': (1040, 372), 'middle': (1070, 444), 'right': (1130, 404)}  # where they lie before the hand comes


def _cut2(f):
    if f < 20:
        return {}
    layers = {'c2/desk': Placement(0, 0)}
    if f > 80:
        ink = writing(min(f, 171)) - INK_FROM
        layers[f'c2/signature_{ink // 25}'] = Placement(520, 540, frame=ink % 25)
    push = 220 * glide(f, 222, 50, 10)
    for name, (x, y) in COINS.items():
        layers[f'c2/coin#{name}'] = Placement(x, y + push)
    if f < 200:
        picture = writing(f)
        away, come = ramp(f, 171, 29), 1 - ramp(f, 24, 54)
        layers[f'c2/hand_quill_{picture // 16}'] = Placement(
            520 + writing_x(f) - WRITING_TIP[0] + 70 * come + 700 * away, 600 - WRITING_TIP[1] + 50 * come + 330 * away,
            frame=picture % 16)
    else:
        picture = min(35, (f - 200) // 2)
        away, back = 1 - ramp(f, 199, 23), ramp(f, 244, 32)  # the coins slide on a little when the hand lets go
        layers[f'c2/hand_push_{picture // 12}'] = Placement(
            920 + 420 * away + 30 * back, -220 + push - 470 * away - 72 * back, frame=picture % 12)
    if f < 61:  # the light reaches the desk
        layers['fill/black'] = Placement(0, 0, alpha=1 - ramp(f, 20, 41))
    flicker = .05 * (math.sin(f / 17) ** 2 + math.sin(f / 11) ** 2) * (1 - ramp(f, 250, 40))
    layers['c2/glow'] = Placement(0, 0, alpha=ramp(f, 19, 42) * (1 - flicker))
    layers['c2/candle'] = Placement(140, 120, frame=sprite_frame(f - 20, 60, 2, True), alpha=ramp(f, 19, 13))
    for start, (name, (x, y)) in zip((250, 260, 270), COINS.items()):
        if start <= f < start + 24:
            layers[f'c2/sparkle#{name}'] = Placement(x + 40, y + 34 + push, frame=sprite_frame(f - start, 12, 2, False))
    if f > 275:  # the candle's colour comes first, so that the dark does not turn grey on its way to white
        layers['fill/amber'] = Placement(0, 0, alpha=ramp(f, 275, 21))
        layers['fill/white'] = Placement(0, 0, alpha=ramp(f, 275, 24))
    return layers


def loading(f):
    """The picture of the protagonist (0..63) on frame `f` of cut 3: 16 fetch a crate, then 12 for each of the four put
    it on the cart. A crate is on the cart from frames 60, 120, 180 and 240; every picture stays for two frames, but
    the hands rest on a crate for six before they lift it."""
    n, t = divmod(f, 60)
    if t < 10 and n:
        return 16 + 12 * (n - 1) + 7 + t // 2
    if n == 4:  # the work is done: a look back at the merchant
        return min((f - 262) // 2, 3) if f >= 262 else 63
    if t < 10:
        return 27  # at rest
    if t < 46:
        return (t - 10) // 2 if t < 26 else max(7, (t - 14) // 2)
    return 16 + 12 * n + (t - 46) // 2


def _cut3(f):
    pan = .5 - .5 * math.cos(math.pi * f / 299)
    layers = {'c3/sky': Placement(-80 * pan, 0), 'c3/buildings': Placement(-240 * pan, 0)}

    def stand(key, x, y, **kw):
        """`x` and `y` are the corner before the pan. All that stands on the ground moves with it."""
        layers[key] = Placement(x - 480 * pan, y, **kw)

    def breeze(late):
        return sprite_frame(f + late, 60, 2, True)
    stand('c3/ground', 0, 0)
    stand('c3/stalls', 0, 0)
    slid = [ramp(f, 60 * n + 30, 24) for n in range(3)]  # the merchant pushes the next crate to the counter's end
    push = sum(4 * s * (1 - s) for s in slid)
    stand('c3/merchant', 526 + 10 * push, 424 + 2 * math.sin(2 * math.pi * f / 110) + 3 * push)
    for n, (x, late) in enumerate(((118, 0), (366, 46), (716, 22), (964, 78))):
        stand(f'c3/pennant#{n}', 2 * x, 212, frame=breeze(late))
    for name, left, late in (('red', 118, 0), ('teal', 716, 50)):
        for n in range(3):
            stand(f'c3/valance_{name}#{n}', 2 * (left + 100 * n - 2), 416, frame=breeze(late))
    for n in range(4):
        if f < 60 * n + 24:  # from then on it is in the protagonist's hands, on the same pixels
            stand(f'c3/crate#{n}', 780 - 76 * (n - sum(slid[:n])), 568)
    stand('c3/cart', 832, 444, frame=f // 60)
    picture = loading(f)
    stand(f'c3/hero_load_{picture // 32}', 760, 458, frame=picture % 32)
    if f < 24:
        layers['fill/white'] = Placement(0, 0, alpha=1 - ramp(f, -1, 25))
    return layers


def _cut4(f):
    push = 2.3 ** glide(f, 110, 249, 60)  # how much larger the gate has become: it is out of the picture at the end
    walked = 2.8 * glide(f, 84, 550, 60)  # the protagonist sets off and is still walking when the cut ends
    # Distances from where the camera starts, the gate's being 1: the cart starts at .56 and leaves the camera behind.
    cart = .56 / (.56 + walked - (1 - 1 / push))
    layers = {'c4/sky': Placement(0, 0)}

    def at(key, x, y, scale, **kw):
        """`x` and `y` are the corner at scale 1, from the vanishing point (800, 520)."""
        layers[key] = Placement(800 + x * scale, 520 + y * scale, scale, **kw)
    at('c4/field', -880, -565, (10 + glide(f, 110, 249, 60)) / 11)  # at first exactly as wide as the picture
    at('c4/portcullis', -800, -520 - 420 * glide(f, 0, 121, 30), push)
    at('c4/ground', -800, -520, push)
    at('c4/wall', -800, -520, push)
    for n, (x, late) in enumerate(((204, 0), (1396, 46))):  # cut 3's flags on the towers' roofs
        at(f'c3/pennant#{n}', x - 950, -524, push, frame=sprite_frame(f + late, 60, 2, True))
    step = sprite_frame(max(0, f - 84), 60, 2, True)
    jolt = 1.5 * math.sin(2 * math.pi * f / 30) * ramp(f, 84, 40)
    at('c4/hero_pull', -124, -50, cart, frame=step)
    for n in (0, 1):
        at(f'c4/wheel_back#{n}', -160 + 232 * n, 164, cart, frame=step)
    at('c4/cart_back', -200, 32 + jolt, cart)
    if f < 84:  # Luna's paw comes up, then waves in a loop
        luna, picture = 'raise', sprite_frame(max(0, f - 60), 12, 2, False)
    else:
        luna, picture = f'wave_{(f - 84) // 60 % 2}', (f - 84) // 2 % 30
    at(f'c4/luna_{luna}', 240, -112 + 2 * math.sin(2 * math.pi * f / 110), push ** 1.1, frame=picture)
    if f > 319:
        layers['fill/white'] = Placement(0, 0, alpha=ramp(f, 319, 40))
    return layers


ROAD = 4  # pixels a frame at which cut 5's road passes: the feet and the wheel are drawn for this speed
PASSING = {'far': ROAD / 8, 'trees': ROAD / 2, 'ground': ROAD, 'near': ROAD * 1.5}  # the farther, the slower
CHANGES = 72, 162, 282  # the frames at which the next season begins, in the sky; 48 later, on a beat, it is everywhere
LAG = {'sky': 0, 'far': 6, 'trees': 12, 'ground': 18, 'near': 18}  # it comes from the horizon to the ground
EYES = (222, 500, 210), (290, 512, 222)  # where the robbers' eyes are in the wood's picture, and when they open
BLINK = 1, 1, 1, 2, 2, 2, 2, 2, 2, 1, 1, 1


def _cut5(f):
    layers = {}

    def season(name):
        """The seasons that show in a layer, with their opacity. The next one comes in over the present one in 30 frames.
        Then what the present one still shows beside it, such as leaves on a bare tree, goes in 12."""
        begun = [-99, *(start + LAG[name] for start in CHANGES)]
        for s, start, after in zip(SEASONS, begun, [*begun[1:], 999]):
            alpha = ramp(f, start, 30) * (1 - ramp(f, after + 30, 12))
            if alpha:
                yield s, alpha
    for s, alpha in season('sky'):
        layers[f'c5/sky_{s}'] = Placement(0, 0, alpha=alpha)
    for name, speed in PASSING.items():
        for s, alpha in season(name):
            layers[f'c5/{name}_{s}'] = Placement(-speed * f, 680 if name == 'near' else 0, alpha=alpha)
    for n, (x, y, start) in enumerate(EYES):  # they stand in the wood and pass with it
        if start < f < 292:
            since = f - start - 38
            layers[f'c5/eyes#{n}'] = Placement(x + 1600 - PASSING['trees'] * f, y, frame=BLINK[since] if 0 <= since < 12 else 0,
                                               alpha=ramp(f, start, 10) * (1 - ramp(f, 280, 12)))
    jolt = 1.5 * math.sin(2 * math.pi * f / 30)
    layers['c5/shade'] = Placement(120, 740)
    for s, alpha in season('ground'):  # the light on the walker changes with the light on the road
        layers[f'c5/handcart_{s}'] = Placement(138, 372 + jolt, frame=f // 2 % 30, alpha=alpha)
        layers[f'c5/wheel_{s}'] = Placement(244, 564, frame=f % 60, alpha=alpha)
        # The shaft is in the walker's picture too. A foot lands on every beat.
        layers[f'c5/hero_walk_{s}_{f % 120 // 60}'] = Placement(432, 412 + jolt, frame=f % 60, alpha=alpha)
    sway = 14 * math.sin(2 * math.pi * f / 150)
    for key, first, across, down, start in (('snow', 0, 2.5, 3, 304), ('snow_near', 0, 5, 6, 312), ('snow_near', 2, 7, 9, 350)):
        if f > start:  # the last fall is the thick one that hides the road
            x = (sway - across * f - 700 * first) % -1600
            for n in (0, 1):  # two side by side
                layers[f'c5/{key}#{first + n}'] = Placement(x + 1600 * n, down * f % 900 - 900, alpha=ramp(f, start, 40))
    if f < 24:
        layers['fill/white'] = Placement(0, 0, alpha=1 - ramp(f, -1, 25))
    elif f > 383:
        layers['fill/white'] = Placement(0, 0, alpha=ramp(f, 383, 36))
    return layers

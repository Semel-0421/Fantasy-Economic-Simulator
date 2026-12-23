# Making still pixel art and web UI feel animated (no new art frames)

Target: HTML/CSS/JS client in Tauri/WebView2 (Chromium). Research date 2026-12-23.

Verification marks: **[R]** = page fetched and read (through a fetch tool that returns a condensed answer, so check exact code on the page before copying). **[S]** = search-result snippet or search summary only. **Inference** = my own reasoning, not stated by any source.

## Q1. How is each technique done, with what parameters and pitfalls?

### Takeaway
Nearly all of the wanted motion can be built from `transform`, `opacity`, `steps()`, SVG path APIs and one small canvas. The two recurring traps are fractional pixel positions (soft or uneven pixel art) and animating layout or paint properties.

### Cited Findings

Pixel correctness
- **[R]** `image-rendering: pixelated` keeps hard edges on scaled `<img>` and canvas. For canvas: keep `width`/`height` attributes at native size and scale with CSS. A non-integer `devicePixelRatio` (for example 110% zoom) makes some pixels larger than others, which the page treats as not solvable in CSS. Non-integer `drawImage` destination sizes or `ctx.scale()` blur. — [MDN crisp pixel art](https://developer.mozilla.org/en-US/docs/Games/Techniques/Crisp_pixel_art_look)
- **[R]** Canvas: round coordinates (`Math.floor`), avoid rescaling inside `drawImage`, draw at native resolution and scale up with CSS, do not apply high-DPI canvas scaling to pixel art. — [MDN optimizing canvas](https://developer.mozilla.org/en-US/docs/Web/API/Canvas_API/Tutorial/Optimizing_canvas)
- **[S]** Fractional transform positions land between device pixels and soften pixel art. Forum advice: keep float positions, snap only at draw time. Trade-off: rounding gives visible 1px stepping. — [Kirupa forum](https://forum.kirupa.com/t/why-do-my-pixel-art-sprites-blur-only-while-moving-on-canvas/680221), [WebKit bug 265882](https://bugs.webkit.org/show_bug.cgi?id=265882)

Sprites, squash, bob
- **[R]** Sprite sheet: `animation: sprite 1s steps(5, jump-none) infinite;` moving `object-position` 0% to 100% with `object-fit: cover`. `jump-none` gives each of the 5 frames equal time; `steps()` handles interrupted transitions badly. — [Josh Comeau, sprites](https://www.joshwcomeau.com/animation/sprites/)
- **[R]** `steps()` keywords: `jump-end` (default), `jump-start`, `jump-none` (integer must exceed 1), `jump-both`. — [MDN steps()](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Values/easing-function/steps)
- **[R]** Squash and stretch: about 25-50% on a bouncing ball in the author's demo; `transform-origin: center bottom`; bounce easing `cubic-bezier(0.123, 0.5, 0.5, 1)`; spring stiffness 300, damping 12; an icon stretch that snaps back after about 150ms. Over-exaggeration looks cartoonish. — [Comeau, squash and stretch](https://www.joshwcomeau.com/animation/squash-and-stretch/)
- **[S]** CodePen-style values: `scale(1.1,.9)` at impact, `scale(.9,1.1)` at peak (community examples). — [search hit: Comeau transforms / CodePen](https://joshwcomeau.com/css/transforms)

Parallax, scrolling, loops
- **[R]** Start the farthest layer at 1px/frame and make each nearer layer a faster whole-pixel rate. Below 1px/frame can jitter; if needed use 1px per 2 frames. Loop: 96px canvas = 96 frames; each layer's px/frame equals the number of screen widths repeated; any vehicle cycle (their car: 4 frames) must divide into the loop. — [Slynyrd Pixelblog 23](https://www.slynyrd.com/blog/2019/11/12/pixelblog-23-parallax-scrolling)
- **[R]** Nine-layer example, px/frame: 32, 24, 16, 6, 4, 3, 2, 1, 0.5; 192x96 canvas, 192 frames at 0.05 (seconds per frame as I read it); each rate must divide the canvas size. — [Slynyrd Pixelblog 46](https://slynyrd.com/blog/2023/9/25/pixelblog-46-anti-gravity-racing-scene)
- **[R]** Scroll-driven parallax: CSS `perspective: 1px` + `translateZ(-2px) scale(3)`. Do not drive parallax from scroll events and do not animate `background-position` (repaints, jank). — [Chrome, performant parallaxing](https://developer.chrome.com/blog/performant-parallaxing)

Paths and map
- **[R]** Line drawing: set `stroke-dasharray` and `stroke-dashoffset` to `path.getTotalLength()`, animate offset to 0, `animation-fill-mode: forwards`. Example uses 5s linear. Commenters note closed-path and length differences across browsers; `pathLength` attribute helps. — [CSS-Tricks SVG line animation](https://css-tricks.com/svg-line-animation-works/)
- **[R]** CSS motion path: `offset-path: path(...)`, animate `offset-distance` 0% to 100%, `offset-rotate: auto` by default (can add an angle). MDN example: 3000ms linear infinite. — [MDN CSS motion path](https://developer.mozilla.org/en-US/docs/Web/CSS/CSS_motion_path)
- **[R]** `getPointAtLength(d)` returns a DOMPoint; Baseline widely available since January 2020. — [MDN getPointAtLength](https://developer.mozilla.org/en-US/docs/Web/API/SVGGeometryElement/getPointAtLength)

UI movement, numbers, text
- **[R]** FLIP: First (`getBoundingClientRect`), Last, Invert (transform back), Play. Do measurement within about 100ms of input; scaling can distort content. — [Aerotwist, FLIP](https://aerotwist.com/blog/flip-your-animations/)
- **[R]** View Transition API: `document.startViewTransition(updateDom)`; `view-transition-name` animates an element separately. — [MDN View Transition API](https://developer.mozilla.org/en-US/docs/Web/API/View_Transition_API)
- **[R]** Count-up with `@property` `<integer>` + `counter-reset` + `content: counter()`; integers only; `@property` was Chromium-only when written; screen readers may announce intermediate values; commenters reported trouble above about 8 digits in older Chrome. JS start/end/duration function is the alternative. — [CSS-Tricks number counters](https://css-tricks.com/animating-number-counters/)
- **[R]** Typewriter: animate `width` 0 to 100% with `overflow: hidden; white-space: nowrap`; example 3.5s `steps(40, end)`, caret blink .75s `step-end infinite`. Step count must match text length; single line only. — [CSS-Tricks typewriter](https://css-tricks.com/snippets/css/typewriter-effect/)
- **[S]** Coin-fly implementation: randomised Bezier scatter, staggered spawn, counter updates after icons land. — [MarbleMaze blog](https://sstyles93.github.io/blogs/mmgs_bezier)

Timing values
- **[R]** Ease-out/ease-in about 200-500ms; bounce/elastic about 800-1200ms; ease-out is the good default. — [web.dev easing](https://web.dev/articles/choosing-the-right-easing)
- **[R]** (A third party's agent-review standards file, not an official spec.) Button press 100-160ms, `scale(0.97)`; tooltips 125-200ms; dropdowns 150-250ms; modals 200-500ms; stagger 30-80ms; ease-out `cubic-bezier(0.23,1,0.32,1)`; ease-in-out `cubic-bezier(0.77,0,0.175,1)`; never enter from `scale(0)` (use 0.9-0.97 + opacity 0); spring duration 0.5 bounce 0.2. — [emilkowalski STANDARDS.md](https://raw.githubusercontent.com/emilkowalski/skills/main/skills/review-animations/STANDARDS.md)

Shake, camera, light, weather
- **[R]** Trauma shake: trauma 0..1, strength = trauma^2, decay 0.5/s, max angle 10 deg, max offset 20px, noise speed 20. — [Bevy 2D screen shake](https://bevy.org/examples/camera/2d-screen-shake/)
- **[R]** Same model, other defaults: decay 0.8, max offset (100,75)px, max roll 0.1 rad, power 2 or 3. — [KidsCanCode](https://kidscancode.org/godot_recipes/3.x/2d/screen_shake/)
- **[R]** Ken Burns: `scale3d` + `translate3d` keyframes over 20s infinite, 1.5x at 95% and 2x at 100% with fade in/out. — [Kirupa Ken Burns](https://www.kirupa.com/html5/ken_burns_effect_css.htm)
- **[S]** Other Ken Burns examples: scale to about 1.2; 15s or 30s durations. — [Quackit](https://www.quackit.com/css/animations/examples/css_animation_ken_burns.cfm)
- **[S]** Night tint: overlay with `mix-blend-mode: multiply` over the scene, colour by time of day (multiply only darkens). — [MDN mix-blend-mode](https://developer.mozilla.org/en-US/docs/Web/CSS/mix-blend-mode)
- **[S]** Rain/snow: drop-in `weather rain|snow` classes; or many `span` drops with varied left/duration; snow as 3 layers at different speeds. — [weather.css](https://github.com/moqmar/weather.css)
- **[S]** Fog: two tiled layers at reduced opacity drifting (one reversed), examples of 60s and 160s linear loops; use translate and avoid blur filters. — [fog-layer component](https://mintlify.wiki/apursley2012/dev-haunt/components/fog-layer), [CodePen](https://codepen.io/thomasvaeth/pen/EevQPV)
- **[S]** Candle flicker: radial-gradient flame/glow with keyframes on opacity, transform, blur or box-shadow. — [CodePen OuterVale](https://codepen.io/OuterVale/pen/QwypMYz)
- **[S]** Sine wobble/water shimmer: draw 1px rows with `drawImage`, each offset by a sine of row and time; distort at native size then upscale nearest-neighbour. — [engineered.at underwater effect](https://engineered.at/articles/underwater-effect-with-html5-canvas), [Playdate forum](https://devforum.play.date/t/recreating-pokemon-wavy-sprite-effect/16960)

Particles
- **[R]** Pre-render the particle once to an `ImageBitmap`, `drawImage` it per particle; avoid `shadowBlur`; static background on a separate canvas; use rAF. — [MDN optimizing canvas](https://developer.mozilla.org/en-US/docs/Web/API/Canvas_API/Tutorial/Optimizing_canvas)
- **[S]** Basic model: position, velocity, gravity, lifetime; opacity tied to remaining life. — [Particle System 101](https://riccastelhano.github.io/2024-01-02-particle-system-101), [Hengine guide](https://elkwizard.github.io/ParticleInstructions)

Performance and WebView2
- **[R]** Animate `transform`/`opacity`; `top`/`left` demo dropped 50% of frames vs 1% for `transform`; use `will-change` sparingly. — [web.dev animations guide](https://web.dev/articles/animations-guide)
- **[R]** CSS transform animations can run off the main thread on a promoted layer; without that, CSS and rAF perform about the same. — [MDN CSS vs JS animation](https://developer.mozilla.org/en-US/docs/Web/Performance/Guides/CSS_JavaScript_animation_performance)
- **[R]** WebView2 guidance: use CSS rather than JavaScript for animations; keep GPU enabled; test on target hardware; `TrySuspendAsync()` for unused views. — [MS Learn WebView2 performance](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/performance)
- **[S]** Set the WebView2 controller `IsVisible=false` when minimised and true on restore; `TrySuspend` requires it. — [MS Learn TrySuspendAsync](https://learn.microsoft.com/en-us/dotnet/api/microsoft.web.webview2.core.corewebview2.trysuspendasync)
- **[R]** rAF rate follows the display (60/75/120/144Hz): advance by timestamp, not per frame. It is paused in background tabs in most browsers. — [MDN requestAnimationFrame](https://developer.mozilla.org/en-US/docs/Web/API/Window/requestAnimationFrame)
- **[R]** Chrome runs no rAF in background; timers limited to once per second; use `visibilitychange`. — [Chrome background tabs](https://developer.chrome.com/blog/background_tabs)

### Inferences
- Windows display scaling of 125%/150% gives non-integer `devicePixelRatio`, so size sprites as `natural * n / devicePixelRatio` CSS px (n integer) and recompute on DPR change. Test at 100/125/150%.
- For crisp motion, move pixel art in multiples of one art pixel (`n` screen px). A `steps()` timing on a translate does this: distance / scale = step count (e.g. bob of 1 art px at 3x = `translateY(-3px)`, `steps(1)`).
- Scale-based breathing, rotation and Ken Burns zoom resample pixel art and can shimmer; prefer whole-art-pixel offsets on sprites and keep smooth zoom for large town paintings.
- Animating `stroke-dashoffset`, `filter` and `background-position` causes paint; keep them short or on small areas. (The sources state the paint cost only for background-position and non-transform properties in general.)
- View transitions and `@property` should work in Evergreen WebView2 because it is Chromium; verify on the target build.

### Gaps
- No authoritative numbers for bob amplitude/period, wheel rotation speed, weather particle counts or flicker timing.
- Rain/snow/fog/candle/day-night sources were snippets only.
- No source on rotating pixel art cleanly; CSS `rotate` of a pixel wheel may look jagged (Inference).

## Q2. How do games fake travel with a static vehicle sprite?

### Takeaway
Keep the vehicle fixed and move the world: layered scrolling at whole-pixel rates, plus small vehicle bounce and dust. I found no devlog covering all of these together.

### Cited Findings
- **[S]** The Oregon Trail travel-screen designer (Philip Bouchard) reports that moving the wagon across the screen did not convey long distance, so it stayed in place; scrolling the horizon was tried then dropped, and animate-in-place over a fixed background was judged effective. The article itself returned HTTP 403, so this is snippet only. — [Designing the Travel Screen](https://medium.com/the-philipendium/designing-the-travel-screen-for-the-oregon-trail-535491bc2cfc)
- **[S]** itch.io comments: matching road and item speed reads as moving on the road; shadow blobs plus a little bouncy squish help; "dust trails definitely add a lot" even without scrolling. — [itch.io post](https://itch.io/post/9133805) (comment attribution to a specific post not verified)
- **[S]** CSS driving loops nest wheels as separate elements spinning 0 to 360deg linear while scenery layers scroll inside an `overflow: hidden` wrapper. — [CodePen](https://codepen.io/ggbhat/pen/LYbpmZ), [GeeksforGeeks](https://www.geeksforgeeks.org/?p=531215)
- **[R]** Vehicle loop cycles must divide the scroll loop length (see Slynyrd 23 above). — [Slynyrd Pixelblog 23](https://www.slynyrd.com/blog/2019/11/12/pixelblog-23-parallax-scrolling)

### Inferences
- Cart recipe from existing stills: (1) background strip tiled twice and translated by -50% linear; (2) cart bob 1 art px, irregular two-beat loop; (3) wheel = second copy of the image clipped with `clip-path: circle()`, `transform-origin` at the hub, rotated (works only if the wheel is near-circular and unobstructed; a `steps(8)` rotation looks more pixel-like); (4) dust puffs spawned behind the wheel, drifting backwards and fading; (5) shadow ellipse that shrinks slightly when the cart is up.
- Boat: slow sine bob plus 1-3 deg roll, water rows offset by sine, small wake particles.
- Town scenes without separable layers: cloud strip, chimney smoke, window glow flicker, passing bird dots.

### Gaps
- No engine-agnostic devlog with concrete bob/dust numbers for a static cart was found.
- Whether the existing stills have the vehicle on a separate transparent layer and seamlessly tileable backgrounds was not checked.

## Q3. What do visual-novel and motion-comic techniques offer for single stills?

### Takeaway
Breathing is a tiny vertical offset or scale, blink is a small overlay toggled briefly, and scenes get slow pan/zoom. Sourced numbers for these are weak.

### Cited Findings
- **[S]** Pixel artists report a one-pixel shift of the body in one frame reads as breathing; tiny sprites often need none. — [pixel art chapter](https://web.cs.wpi.edu/~claypool/courses/frontiers-06/samples/pixel-artist/chapter10.htm), [itch.io post](https://itch.io/post/7597240)
- **[S]** An RPG Maker MZ breathing plugin adds minimal breathing to still sprites; a user asked for vertical-only because it also squashes sideways. — [Breath effects plugin](https://leashagamesdev.itch.io/breath-effects-for-rpg-maker-mz)
- **[S]** Blink by animating eye/mask Scale Y 100% to 0% with ease in-out. — [Rive blink guide](https://rivemasterclass-v2.vercel.app/blog/rive-blink-animation-how-to-make-any-character-feel-alive-with-3-keyframes)
- **[S]** Ren'Py builds blinking portraits as layered images (separate eye layer), useful when a character has many variants. — [Ren'Py blink devlog](https://karita0101.itch.io/depthofsky/devlog/837963/how-to-make-a-blinking-side-layeredimage-mc-corner-sprite-in-renpy)
- **[R]** Changing only the `animation-duration` can express state (a sprite cat breathes slower asleep). — [Comeau, sprites](https://www.joshwcomeau.com/animation/sprites/)
- Ken Burns values: see Q1.

### Inferences
- Without new frames, a blink can be a code-drawn skin-coloured rectangle over each eye (or a 2-3px patch sampled from the image), shown for about 100-150ms every few seconds at random intervals. The durations are my guess, to tune by eye.
- Breathing for the shopkeeper: split the portrait with `clip-path` at chest/neck height and move the upper part 1 art px on a 3-4s loop, which avoids resampling. Again a tuning guess.
- Motion-comic style: parallax of 2-3 cut-out layers plus slow zoom; needs the cut-outs made from the stills (editing, not new art).

### Gaps
- No sourced blink interval/duration or breathing period.
- No good motion-comic technique source was read.

## Q4. Mark Ferrari's colour cycling and the HTML5 implementation

### Takeaway
Rotating palette entries animates water, rain, snow, fog and fire inside one still image; Joseph Huckaby's canvas engine redraws only the cycling pixels and blends between steps.

### Cited Findings
- **[R]** The demo draws 35 of Ferrari's 640x480 scenes on canvas; redrawing all 307,200 pixels per frame was too slow in browsers of the time, so it precomputes the coordinates of animated-palette pixels on load and redraws only those. "BlendShift" interpolates between palette steps for smoother motion. Scenes are Amiga ILBM converted to JSON, about 100K gzipped. Ferrari used one 256-colour palette, no layers or alpha. Code is LGPL v3.0; the artwork is copyrighted and not reusable. — [effectgames write-up](http://www.effectgames.com/effect/article-Old_School_Color_Cycling_with_HTML5.html)
- **[R]** GDC 2016, "8 Bit & '8 Bitish' Graphics-Outside the Box": colour cycling and palette shifting for background animation without frame animation; also Thimbleweed Park. (Description read; talk not watched.) — [GDC Vault](https://gdcvault.com/play/1023586/8-Bit-8-Bitish-Graphics)

### Inferences
- Art not authored for cycling: pick a few colours in a masked region (water, lanterns), store those pixel indices once via `getImageData`, and rotate 3-6 shades a few times per second. It only works if the region has banded shades; anti-aliased or dithered art may sparkle.
- LGPL obligations apply if Huckaby's code is shipped; writing the small loop yourself avoids that.

### Gaps
- Did not read cycle rates or the engine source; no sourced speed values.

## Q5. Accessibility and animation-performance guidance

### Takeaway
Ambient motion that starts by itself and lasts over 5 seconds needs a pause/stop/hide control (2.2.2, level A); interaction-triggered motion should be disableable (2.3.3, AAA). Honour `prefers-reduced-motion` and provide an in-game toggle.

### Cited Findings
- **[R]** 2.2.2: moving/blinking/scrolling content that starts automatically, lasts more than five seconds and runs beside other content needs pause, stop or hide, unless essential. Level A. — [WCAG Pause, Stop, Hide](https://www.w3.org/WAI/WCAG22/Understanding/pause-stop-hide.html)
- **[R]** 2.3.3 (AAA): interaction-triggered motion can be disabled unless essential; techniques C39/SCR40 (`prefers-reduced-motion`) or a user setting. Decorative parallax is acceptable with a way to turn it off. — [WCAG Animation from Interactions](https://www.w3.org/WAI/WCAG22/Understanding/animation-from-interactions.html)
- **[R]** `prefers-reduced-motion: reduce`; Windows 10: Settings > Ease of Access > Display > Show animations in Windows. MDN's example swaps a scale pulse for an opacity fade. — [MDN prefers-reduced-motion](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/At-rules/@media/prefers-reduced-motion)
- **[R]** Add motion inside `(prefers-reduced-motion: no-preference)`; in JS use `matchMedia` with a `change` listener; disable movement, scale, spin, parallax, springs; fades are generally safe; avoid one global near-zero-duration rule. — [Comeau, reduced motion](https://www.joshwcomeau.com/react/prefers-reduced-motion/)
- Performance guidance: see Q1 (web.dev, MDN, MS Learn).

### Inferences
- One "움직임 줄이기" setting, defaulting from the media query, that stops ambient loops, shake and Ken Burns covers both criteria.
- WCAG is a web standard; applying it to a Steam game client is good practice rather than a confirmed legal requirement.

### Gaps
- Flash thresholds (WCAG 2.3.1) for lightning or flicker effects were not researched.

## Catalogue table

Verification: read / snippet / none (inference only).

| # | Category | Technique (source) | On screen | How | Numbers | Pitfall | Verif. | URL |
|---|---|---|---|---|---|---|---|---|
|1|performance|Pixelated scaling (MDN)|Crisp upscales|`image-rendering: pixelated`|none|Non-integer DPR uneven|read|https://developer.mozilla.org/en-US/docs/Games/Techniques/Crisp_pixel_art_look|
|2|performance|Native-res canvas (MDN)|Crisp, cheap canvas|small canvas, CSS upscale, rounded coords|none|Fractional draw blurs|read|https://developer.mozilla.org/en-US/docs/Web/API/Canvas_API/Tutorial/Optimizing_canvas|
|3|performance|Snap positions (Kirupa forum)|No soft moving sprites|float state, round at draw|none|1px stepping|snippet|https://forum.kirupa.com/t/why-do-my-pixel-art-sprites-blur-only-while-moving-on-canvas/680221|
|4|performance|Transform/opacity only (web.dev)|Smooth motion|`transform`, `opacity`|50% vs 1% dropped frames|Layer overuse|read|https://web.dev/articles/animations-guide|
|5|performance|CSS vs rAF (MDN)|Off-main-thread motion|CSS animations|none|rAF runs on main thread|read|https://developer.mozilla.org/en-US/docs/Web/Performance/Guides/CSS_JavaScript_animation_performance|
|6|performance|Delta-time rAF (MDN)|Same speed at any Hz|timestamp argument|60/75/120/144Hz|Per-frame steps run fast|read|https://developer.mozilla.org/en-US/docs/Web/API/Window/requestAnimationFrame|
|7|performance|Pause when hidden (Chrome)|Less CPU|`visibilitychange`|timers 1/s|rAF stops in background|read|https://developer.chrome.com/blog/background_tabs|
|8|performance|WebView2 practice (MS Learn)|Lower load|CSS animation, GPU on|none|disable-gpu hurts|read|https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/performance|
|9|performance|Hide/suspend on minimise (MS Learn)|No hidden rendering|`IsVisible`, `TrySuspend`|none|Best-effort; needs host code|snippet|https://learn.microsoft.com/en-us/dotnet/api/microsoft.web.webview2.core.corewebview2.trysuspendasync|
|10|scene motion|Whole-pixel parallax (Slynyrd 23)|Depth while travelling|layers at 1,2,3.. px/frame|96px/96 frames|<1px/frame jitters|read|https://www.slynyrd.com/blog/2019/11/12/pixelblog-23-parallax-scrolling|
|11|scene motion|Looping background (Slynyrd 46)|Endless road|wrap; rate divides width|32..0.5 px/frame|Seams if not divisible|read|https://slynyrd.com/blog/2023/9/25/pixelblog-46-anti-gravity-racing-scene|
|12|scene motion|Scroll parallax (Chrome)|Depth on scroll|`perspective` + `translateZ`|1px, -2px, scale 3|No scroll events / background-position|read|https://developer.chrome.com/blog/performant-parallaxing|
|13|scene motion|Ken Burns (Kirupa)|Still painting drifts|`scale3d`+`translate3d`|20s, 1.5-2x|Resamples pixels (inference)|read|https://www.kirupa.com/html5/ken_burns_effect_css.htm|
|14|scene motion|Trauma shake (Bevy)|Impact jolt|trauma^2 + noise|20px, 10deg, decay 0.5/s|Motion sensitivity|read|https://bevy.org/examples/camera/2d-screen-shake/|
|15|scene motion|Shake variant (KidsCanCode)|Same|power 2-3|decay 0.8, roll 0.1 rad|Use roll sparingly|read|https://kidscancode.org/godot_recipes/3.x/2d/screen_shake/|
|16|scene motion|Day/night multiply (MDN)|Time-of-day tint|`mix-blend-mode: multiply` overlay|none|Only darkens|snippet|https://developer.mozilla.org/en-US/docs/Web/CSS/mix-blend-mode|
|17|scene motion|CSS rain/snow (weather.css)|Weather|drop-in classes / layered drops|3 snow layers|DOM count|snippet|https://github.com/moqmar/weather.css|
|18|scene motion|Two-layer fog|Drifting mist|tiled layers, translate, opacity|60s, 160s loops|Avoid blur|snippet|https://codepen.io/thomasvaeth/pen/EevQPV|
|19|scene motion|Candle flicker (CodePen)|Living light|radial-gradient + keyframes|none|Blur cost|snippet|https://codepen.io/OuterVale/pen/QwypMYz|
|20|scene motion|Vignette pulse|Darkened edges breathe|radial-gradient overlay, animate opacity|none|none sourced|none|-|
|21|scene motion|Sine row distortion (Playdate)|Water/heat shimmer|1px rows offset by sine|none|CPU cost|snippet|https://devforum.play.date/t/recreating-pokemon-wavy-sprite-effect/16960|
|22|scene motion|Colour cycling (effectgames)|Water, rain, fire move|redraw only cycling pixels, BlendShift|640x480, 35 scenes|Art must suit; LGPL code|read|http://www.effectgames.com/effect/article-Old_School_Color_Cycling_with_HTML5.html|
|23|vehicle motion|Fixed wagon (Bouchard)|Travel without crossing screen|animate in place|none|Article blocked (403)|snippet|https://medium.com/the-philipendium/designing-the-travel-screen-for-the-oregon-trail-535491bc2cfc|
|24|vehicle motion|Separate spinning wheels (CodePen)|Rolling cart|`rotate` 0-360 linear|none|Needs wheel layer|snippet|https://codepen.io/ggbhat/pen/LYbpmZ|
|25|vehicle motion|Wheel cut from still|Rolling wheel|`clip-path: circle()` copy, rotate at hub|steps(8), my guess|Occlusion, jaggies|none|-|
|26|vehicle motion|Bounce + shadow (itch comment)|Weight on road|bob/squish, black ellipse|none|Overdoing it|snippet|https://itch.io/post/9133805|
|27|vehicle motion|Squash and stretch (Comeau)|Soft landing|`scale`, origin bottom|25-50% demo|Cartoonish|read|https://www.joshwcomeau.com/animation/squash-and-stretch/|
|28|vehicle motion|steps() sprite (Comeau)|Frame playback|`steps(n, jump-none)`|1s, 5 frames|Interrupts|read|https://www.joshwcomeau.com/animation/sprites/|
|29|particles|Pre-rendered particles (MDN)|Dust, smoke, sparkle, coins|`ImageBitmap` + `drawImage`|8x8 sprite|`shadowBlur`|read|https://developer.mozilla.org/en-US/docs/Web/API/Canvas_API/Tutorial/Optimizing_canvas|
|30|particles|Lifetime/gravity model|Puffs fade and fall|velocity, gravity, life→alpha|none|Unbounded count (inference)|snippet|https://riccastelhano.github.io/2024-01-02-particle-system-101|
|31|path and map|Route drawing (CSS-Tricks)|Road draws itself|`stroke-dashoffset`|5s linear example|Closed paths differ|read|https://css-tricks.com/svg-line-animation-works/|
|32|path and map|CSS motion path (MDN)|Cart icon follows road|`offset-path`, `offset-distance`|3000ms|`offset-rotate:auto` rotates pixel art (use 0deg; inference)|read|https://developer.mozilla.org/en-US/docs/Web/CSS/CSS_motion_path|
|33|path and map|getPointAtLength (MDN)|JS-placed traveller|point per frame via rAF|none|Round coords (inference)|read|https://developer.mozilla.org/en-US/docs/Web/API/SVGGeometryElement/getPointAtLength|
|34|number and text|FLIP fly (Aerotwist)|Item flies shop to bag|measure, invert, play|100ms budget|Distortion|read|https://aerotwist.com/blog/flip-your-animations/|
|35|number and text|View Transitions (MDN)|Morph between screens|`startViewTransition`|none|Verify in target build|read|https://developer.mozilla.org/en-US/docs/Web/API/View_Transition_API|
|36|number and text|Coin fly to counter|Coins arc to purse|Bezier scatter, stagger|30-80ms stagger (row 39)|Update count on landing|snippet|https://sstyles93.github.io/blogs/mmgs_bezier|
|37|number and text|Count-up (CSS-Tricks)|Gold ticks up|`@property` + counter, or rAF|none|Integers; screen reader chatter|read|https://css-tricks.com/animating-number-counters/|
|38|number and text|Typewriter (CSS-Tricks)|Shop dialogue types|width + `steps()`|3.5s/40, caret .75s|Single line; step count|read|https://css-tricks.com/snippets/css/typewriter-effect/|
|39|number and text|Timing standards (emilkowalski)|Snappy UI feedback|press scale, stagger, curves|0.97, 100-160ms, 30-80ms|Third-party opinion|read|https://raw.githubusercontent.com/emilkowalski/skills/main/skills/review-animations/STANDARDS.md|
|40|number and text|Easing/duration (web.dev)|Natural movement|ease-out|200-500ms; bounce 800-1200ms|Ease-in jolts|read|https://web.dev/articles/choosing-the-right-easing|
|41|portrait|1px breathing|Portrait alive|offset upper body 1 art px|1px|Scale also widens|snippet|https://itch.io/post/7597240|
|42|portrait|Breathing plugin (MZ)|Idle breath|scale still sprite|none|Sideways squash|snippet|https://leashagamesdev.itch.io/breath-effects-for-rpg-maker-mz|
|43|portrait|Blink scaleY (Rive)|Eyes close|mask/eye Scale Y|100→0%|Needs eye layer|snippet|https://rivemasterclass-v2.vercel.app/blog/rive-blink-animation-how-to-make-any-character-feel-alive-with-3-keyframes|
|44|portrait|Blink overlay (Ren'Py layered)|Blink over still|separate eye layer|none|Per-expression placement|snippet|https://karita0101.itch.io/depthofsky/devlog/837963/how-to-make-a-blinking-side-layeredimage-mc-corner-sprite-in-renpy|
|45|accessibility|Pause/Stop/Hide 2.2.2|User stops ambient motion|setting or button|>5s, level A|No control = failure|read|https://www.w3.org/WAI/WCAG22/Understanding/pause-stop-hide.html|
|46|accessibility|Animation from Interactions 2.3.3|Disable triggered motion|media query or setting|AAA|Decorative is not essential|read|https://www.w3.org/WAI/WCAG22/Understanding/animation-from-interactions.html|
|47|accessibility|prefers-reduced-motion (MDN)|Fade instead of move|`@media (... : reduce)`|none|Windows animation setting drives it|read|https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/At-rules/@media/prefers-reduced-motion|
|48|accessibility|No-preference pattern (Comeau)|Safe default, live toggle|`matchMedia` listener|250ms example|Global 0ms rule|read|https://www.joshwcomeau.com/react/prefers-reduced-motion/|

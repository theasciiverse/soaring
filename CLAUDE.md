# Soaring

A flight sports game for the Asciiverse catalog: gliding as a sport, in the
terminal. Our own game, Rust + Ratatui. First playable prototype built
2026-12-07 (see "Prototype" below). Repo github.com/theasciiverse/soaring
(public, branch `main`).

## Where it comes from

David, 2026-11-16: "I would love for us to make a flight/glider style
sports game." Said the same day he asked for more sports and platformers,
the two genres the catalog is thinnest in (6 sports games of 278).

## Design (David, 2026-12-07)

David's picture: gliding across different environments, in 3D, flying into
the screen, with rings to pick up, things to avoid, and wind that blows you
around. And one game holding both that and the gliding sport below, as
different levels or degrees of complexity.

- **One glider, one air.** A single flight model everywhere: height, speed,
  glide ratio, lift, sink and wind behave the same in every level. Levels
  differ in what they ask and how much the game shows you, so what is
  learnt in one carries into the next.
- **Courses, the arcade end.** Short levels through changing environments
  (coast, canyon, forest, mountains, a city at dusk, a storm front), each
  with rings to fly through, hazards (birds, power lines, cliffs, rotor
  turbulence behind ridges, gusts across a gap, lightning) and wind that
  pushes you about. Stars or times. Assists on: wind arrows, lift shown
  plainly.
- **Soaring, the sport end.** The same glider in open air with real tasks:
  climb in thermals, ride ridges, race round turnpoints, fly for distance,
  land on the spot. Assists off: the air read from clouds, birds and trees.
- **The bridge.** A campaign that moves from one end to the other, one
  thing at a time: rings rising in a spiral teach thermalling without
  saying so, rings along a hillside teach ridge lift, a course whose rings
  run out teaches finding your own climb. Difficulty, or a free choice,
  sets how much of the air is shown.
- **3D, into the screen, over real landscape.** Chosen over a side view.
  Hills, mountains, ridges, valleys, canyons and coast, not a road or a
  track: a terrain renderer of its own. Plan: ray march a heightfield
  (fractal noise, water, forests and towns laid on it) per pixel on every
  core, as Calm marches its fractals (shadows, occlusion, fog, coarse while
  moving and sharp when still), shaded as ASCII City shades (linear light,
  the sun's shadows into valleys, haze growing with distance so ranges
  stand behind each other), drawn with ASCII City's blitters. Not the
  Comanche-style column renderer: fast, but it cannot roll the horizon, and
  a glider banks in every turn and thermal. Sleighride's voxels are its
  racers and its ground a track, and Ratty's Runner draws a road, so
  neither carries over.

## Story (draft, 2026-12-07)

David asked for a story, then for it to be global and imaginary, with New
Zealand as perhaps the better home. (A first draft followed the common
cranes' real migration from Spain to Lapland; dropped for this.)

**Following the Wind** (working title).

- **The club:** in an imaginary valley in the spirit of New Zealand's high
  country (tussock plains, a braided river, a turquoise lake, the snowy
  range behind; the Southern Alps are famous for mountain wave). A small
  clubhouse, a hangar, a windsock, and kea round the hangar stealing
  whatever is left out. The meeting point between flights.
- **The grandmother:** the club's legend. Her logbook records a flight
  round the world, a chain of soaring sites in lands on no map, and asks:
  "Go and fly them once." The player restores her glider.
- **The world:** imaginary lands, each after a kind of real place and each
  with its own air:
  1. **Home valley:** learn to fly, ridge lift along the range, then wave
     over the peaks.
  2. **Red mesa country:** desert thermals, dust devils, canyons.
  3. **The island sea** (David: islands round Polynesia): an imaginary
     ocean of high volcanic islands and atolls, the first journey out from
     the home valley. Island-hopping on the trade winds: lift on the
     windward slopes, sea-breeze lines, steam vents on the volcanoes, and
     sink over open water, so every crossing is a glide that must reach the
     next island. Land is found as Polynesian navigators found it: clouds
     piling over a high island before it shows, a lagoon's green on a
     cloud's underside, seabirds heading home at dusk.
  4. **Jungle escarpment:** towering clouds, cliffs, waterfalls, afternoon
     storms.
  5. **The fjord coast:** sheer walls, wind funnelled down the inlets.
  6. **Salt flats and the long plain:** pure distance, the cross-country
     test.
  7. **The far north:** fells, short days, the northern lights on the last
     long final glide home.
- **The birds as guides,** local to each land: hawks over the home valley,
  vultures over the mesas, frigatebirds and terns over the island sea, eagles on the
  fjords. Circling birds mark rising air everywhere, as real pilots read
  it.
- **Both ends of the design:** each land opens with her ring courses, which
  thin out as the player learns to read the air. After the story every
  land is open for free flight and the club's competitions. Calm and warm,
  tense on the long glides.

**The gliding club (David, 2026-12-07).** A club with its meeting point at
the club, and challenges in different degrees:

- **Home base:** the grandmother's old club in the home valley. Its members
  help restore her glider; the clubhouse is the meeting point between
  flights: the challenge board, the logbook of flights and best times, the
  other pilots (rivals, mentors, ghosts of their best runs to race), the
  hangar.
- **Challenges in degrees, after the real badge ladder:** first solo, first
  soaring flight, then Silver, Gold and Diamond badges for duration,
  height gained and distance (exact requirements not checked yet; check
  the FAI's current rules before using them). Low rungs are ring courses
  and landings, middle rungs thermals, ridges and distance, the top rungs
  big cross-country tasks with nothing shown; every rung in easy, normal
  and hard.
- **The story as the club's expedition:** the club ships its gliders from
  land to land and camps at an airfield in each (trailers, a tent, the
  coffee pot), so the meeting point travels along; the last glide lands at
  the club's own field in the home valley.

## Early notes (2026-11-16)

These came before the design above; the sport ideas in them are the
Soaring end of it.

Engineless flight as a sport: you have no motor, only height, and the air
around you. You find rising air, climb in it, and spend the height to get
somewhere fast or land somewhere exact. That trade (height for distance,
time for speed) is the whole game, and it is what real gliding,
hang gliding and paragliding competitions are about.

Nothing below is decided; these are starting points to talk over with
David.

- **Lift you can read:** thermals over sunlit fields and towns, ridge lift
  along hills facing the wind, wave lift behind mountains, sink over lakes
  and in shadow. Shown in the terminal as air you learn to read: cumulus
  clouds marking thermals, birds circling, dust devils, wind on the trees.
- **Sports events, like the real ones:** a race around turnpoints against
  the clock; distance (fly as far as you can); spot landing (land on the
  mark); duration (stay up); aerobatics as a stretch idea. Competition days
  with weather, a scoreboard, a season.
- **Rivals:** computer pilots who fly the same task in the same air, and
  ghosts of your own best runs; two players on one keyboard, or over the
  network (iroh, as our other multiplayer titles).
- **Views:** a side view (height matters, the cloud base above, the ground
  below) and a map view for the route; or one view that blends both. Half
  blocks and Braille for the terrain, the glider and its shadow.
- **Feel:** calm and thoughtful between thermals, tense on a long final
  glide when you are not sure you will make it home.

## Prototype (2026-12-07)

`cargo run --release` (`-c hang`, `para`, `wingsuit`, `needles` or `steps`, or keys 1 to 6 in
flight). One flight per craft in the home valley, each on its own day's
wind (6.7 m/s sailplane, 4.5 hang glider, 3.5 paraglider, 2 wingsuit):

- **Sailplane**: off tow at 850 m over the club, a ring course (north along
  the valley, the range's face in ridge lift, a spiral of rings up a
  thermal, final glide), then land on the strip.
- **Hang glider** and **paraglider** (asked for 2026-12-07): off a grassy
  launch on the range's east face into the wind, rings along the face in
  ridge lift, a thermal out over the valley circled up in a spiral until
  there is height for the glide home, then the strip.
- **Wingsuit** (David 2026-12-07: "more downhill in tighter terrain and
  higher speed"): a running jump off the summit at the head of the gorge,
  a dive for speed down its sheer headwall, then about 50 s at 210 km/h
  down a winding slot canyon, roughly 100 m over its floor between 300 m
  walls, out over the valley where the spur falls away, pull (`p`), land
  under the canopy.

- `terrain.rs`: a 2048 x 2048 heightfield at 12 m (24.6 km, wraps in every
  direction), baked on every core in about 0.2 s from wrapping value noise:
  the main range (ridged noise, snow), a lower eastern range, the flat
  valley floor, the lake, the flattened strip. Ray marching steps by the
  height above ground and skips 32 x 32 blocks a ray passes above; soft sun
  shadows by marching toward the sun.
- `air.rs`: wind from the east with gusts (surge and swing), 260 thermals
  on sunny ground that lean downwind as they rise (4.5 m/s), each with a
  sink ring and a cumulus at the 2900 m cloud base; ridge lift from the
  wind along the slope, capped, sinking and rough in the lee.
- The gorge (`terrain.rs`, `gorge()`): a spur built off the range's east
  face with a slot canyon down its spine, its floor falling 1:3.1 (a
  little steeper than the suit's best glide) for 3.3 km and winding, walls
  rising 300 to 400 m within 120 to 160 m of an 80 to 120 m floor, a
  flat-topped summit and sheer headwall above its head, the spur falling
  away to the valley at its foot. The east face itself is too short and
  steep (2 km, nearly a cliff) for a canyon to be cut into it, so the
  landform is built rather than carved; regular gullies across the whole
  face were tried and dropped (they looked like slices).
- `glider.rs`: one polar for each craft, sink = A v^3 + B n^2 / v:
  sailplane minimum sink 0.55 m/s at 76 km/h, best glide about 1:43; flex
  hang glider 0.9 m/s, about 13:1; paraglider 1.05 m/s, about 10:1 at 38
  km/h trim, 56 km/h on the bar; wingsuit about 14 m/s, 3.3:1 near 180
  km/h; the canopy 40 km/h and 4.5 m/s down. Total energy (speed and
  height trade), coordinated turns, stall below the stall speed times
  sqrt(n), airbrakes (sailplane), landing rules per craft (gentle, level,
  flat ground; the lake is a ditching; the wingsuit never lands).
  The nose sits at the flight path plus an angle of attack that grows as
  the speed falls (4 degrees at trim for the sailplane, 6 hang glider, 10
  wingsuit), and the view and the model follow it: pushing over shows the
  ground (about -23 degrees while the sailplane accelerates), pulling up
  the sky.
  Inertia (David, 2026-12-07: a pad press put the craft on its side or
  nose at once): the roll rate builds and dies over a roll lag, and the
  change of speed (so the nose) over a pitch lag, per craft: sailplane
  0.45 / 0.55 s, hang glider 0.6 / 0.6, paraglider 0.85 / 0.8, wingsuit
  0.28 / 0.35, canopy 0.7 / 0.6; the flight path follows at 2.5 per
  second. Full stick for 1 s banks the sailplane about 30 degrees (was 50).
  `roll_for` and `bank_for` (damped by the turn already going) steer the
  planner and the autopilot without swinging. The stick has Sleighride's
  curve (1.6 past the dead zone).
  Stalls (David, 2026-12-07: stalls kept coming and the craft jerked):
  stall speed grows with bank, and at full bank it was above trim (the
  sailplane's 60 degrees stalls at 25 m/s, trim 24), and the pad's stick
  wound the trimmed speed down with any back pressure. Now the pad's stick
  is a position (forward toward top speed, back toward minimum sink, let go
  the trimmed speed; `Controls::stick`), the keys still trim; the speed to
  fly never drops under 1.12 times the stall speed for the bank, and the
  bank never goes past what the speed holds; the stall has hysteresis
  (in below 0.97, out above 1.05 times) and its sink eases in. A test
  flies each craft through pad turns and checks for stalls and jumps.
  **Easy steering** (David, 2026-12-29: "still a bit too jittery ... hard to
  get into a flow movement"; wants it slower and more forgiving), on by
  default (`Controls::auto_level`, `l` or the menu's Steering): the stick is
  how far to lean (`Craft::lean`, 32 to 58 degrees at full), not how fast to
  roll, eased over three roll lags, so a stick held still is a steady turn
  and one let go flies level without weaving (tested); the nose answers a
  light push lightly; keys build up, so a tap is a small lean; rough air
  shakes the view less. Off, the stick is a roll rate as before, which is
  also what the planner and the autopilots fly.
- `course.rs`: the sailplane's rings laid on a 1:22 glide, the ridge rings
  found by looking ahead for the best lift at height with a clear line,
  the spiral 7.5 m a ring at 95 m round its own thermal. The other crafts'
  rings are placed by flying a copy of the craft (`fly_to`): each ring
  where it actually gets to at trim, so a ring is never out of reach; the
  ridge rings picked where the wind rises best, the climb rings (larger,
  as the thermal sets the climb) dropped every 40 degrees where the
  planning craft is as it holds a steady circle round the core
  (`Course::circle`), facing the way it flies. Planning legs get time
  for the way at 3 m/s over the ground (into the wind the glide home
  makes about 7). A later ring counts too, those between as missed.
- `render.rs`: per-pixel ray march on every core, tussock, pasture, beech
  forest, rock, snow, braided river and strip by height, slope and noise;
  sun with soft shadows and cloud shadows, sky light, the lake's ripples
  and reflection of the mountains, haze by distance and height, cumulus;
  rings and the glider drawn against the depth; Calm's passes; ASCII
  City's six blitters (`blit.rs`, `glyphs.rs`, `octants.rs`, copied).
- `gpu.rs`, `march.wgsl` (David, 2026-12-29: "we are going to want wgpu"):
  the same ray march as one compute shader, through wgpu 31 (optional `gpu`
  feature, on by default; Vulkan, Metal, Direct3D 12; offscreen and read
  back as in 130R). It returns linear colour and depth, so rings, gliders,
  tone mapping and characters are shared with the processor's pass, which
  stays as the fallback (no card, a software driver, `--cpu`, or an error in
  flight). `Scene::shade` and `march.wgsl` must stay the same picture: the
  test `the_card_draws_what_the_processor_does` compares seven views (0.00%
  of pixels off), `COMPARE=dir` writes them. The card always tries for full
  resolution, then up to 8 samples a pixel. `--bench` on rover (Iris Xe),
  octants, with the rich picture: 80x24 10 ms with 8 samples (processor 13
  ms with 1, plain); 160x48 11 ms (15 at half resolution); 320x90 28 ms (20
  at a quarter). The clubhouse at rest: 18, 28 and 51 ms, most of it the
  room, which the processor draws (`TIMES=1 cargo test --release club_times
  -- --nocapture` shows where it goes).
- `air.rs`, 2026-12-29: `CloudMap` files the cumulus for drawing, for both
  renderers; `lift` looks at every thermal (the old lookup lost those rising
  from high ground: clouds with no lift under them, now tested). The course
  autopilots are touchy: a change in the air too small to feel can leave the
  paraglider circling above a ring for good.
- `app.rs`: the start menu (six flights, then settings: stick
  direction, auto-level, view, drawing; help, quit) over a camera circling
  the craft, set beside the panel; the pause menu on Esc, q or Start (fly
  on, fly again, another flight, the settings); pad buttons by place (A
  parachute or again, Y view, X again, shoulders and triggers airbrakes);
  keys (arrows or WASD, b brakes, l auto-level, i swap pitch,
  v chase or cockpit, n characters, space pause, r again, h help), held
  keys by release events or the 0.32 s rule, the HUD (height, speed,
  vario, rings, time, next ring, wind, vario tape), session logging.
- `score.rs` (David, 2026-12-07: "now we just need to gamify it a
  little"): ring 100 times the streak's multiplier (1, up 0.2 a ring to
  4; a miss resets it), bonus ring 250 times it, the wingsuit's proximity
  (50 a second at the rock, none past 60 m; clearance is height or the
  wall either side), time 1500 at par down to 0 at 1.5 par, landing 500
  on the strip plus up to 1000 by the mark (none at 200 m) plus 300 for
  a soft touchdown (100 in a paddock, 500 a safe canopy landing). Pars
  (to the landing; the wingsuit to its last ring): sailplane 840 s, hang
  glider 800, paraglider 1100, wingsuit 56; the autopilot test must beat
  them. Stars, each needing the one before: finish and land safely; at
  most two missed and on the strip (wingsuit: one missed, 300
  proximity); none missed, under par, within 50 m of the mark (wingsuit:
  none missed, every bonus ring, under par). `Progress` keeps bests,
  stars, flights and the settings as key=value lines in the data folder;
  only the game loads it, so tests never write it. Bonus rings
  (`Course::add_bonus`): up to four, on straight stretches, 70 m to the
  side and 10 m down (wingsuit 38 m below the line), 0.8 of the ring's
  size, where the ground leaves room; one or two a course on this terrain.
  The landing mark is 220 m in from the strip's north end, drawn once the
  rings are done. The results screen opens 2.5 s after the end.
- Map: north up in the bottom left, 4 km across (wingsuit 2.4 km), land
  shaded by height, strip, next six rings (the next pinned to the edge
  when off the map), bonus rings, the mark, the craft's heading; `m` or
  the menu.
- `audio.rs` (2026-12-29): all synthesised, one endless rodio source (0.22,
  optional `sound` feature, on by default; Linux needs ALSA) fed a `Live`
  once a frame by `App::sounding`. Vario: beeps from +0.3 m/s (off under
  0.15), 620 Hz and an octave every 5 m/s, 1.6 to 8 a second; a low tone
  under -2.4 m/s sink (off over -1.9), not with the brakes out; none on the
  wingsuit and canopy. Wind by speed and craft, brakes, rough air, stall
  buffet, roll-out; ring chimes climb with the streak. `x` or the menu:
  on, no vario, off. `WAV=file.wav cargo test --release wav` writes a tour.
- `ghost.rs` (2026-12-29): the best-scoring run of each flight, sampled 4
  times a second with its ring times, in `ghost-<craft>.txt` beside
  `progress.txt`; drawn in blue (fading out within 33 m of the craft) and
  on the map, seconds ahead or behind in the ring's popup. `g` or the menu.
  `GHOST=file.ppm cargo test --release ghost_picture` draws one.
- `pad.rs`: game pads through gilrs 0.11 (xinput backend), as in
  Sleighride: optional `gamepad` feature, on by default; only pads with an
  SDL mapping are used (`SOARING_ANY_PAD=1` for the rest), which also
  leaves out the 3D mice and tablets that look like pads; buttons by place,
  read as state each frame. Linux links libudev dynamically, so the
  release is a glibc build with `libudev1` as a system dependency, as
  Sleighride's.
- Tests: `cargo test --release` checks the clouds sit over thermals and
  flies every craft's course with an autopilot: sailplane 45 of 45 rings
  and the strip in about 13 minutes, hang glider 36 of 36 and the strip,
  paraglider 54 of 54 and the strip, wingsuit 13 of 13 (one missed and
  made up) and a canopy landing. `MAP=file.ppm cargo test --release map`
  draws a hillshade map of the range for looking at.
- `--bench` (frame time at 100x30: 3.5 ms octants, 1.5 ms half blocks on
  beast), `--shot FILE` (a 640x360 PPM of the view, printing speed, flight
  path and nose angle), `--fly SECS,ROLL,PITCH`, `--cockpit` and `-c CRAFT`
  for screenshots.

- **The rich picture** (David, 2026-12-29: yes to the card's picture being
  better than the processor's): `march.wgsl` with `rich()` on, as the game
  draws, adds cumulus with depth (a march through the slab above
  `CLOUD_BASE`, noise from a 64-cubed texture, two looks toward the sun),
  standing trees within 1.5 km (one to a 9 m plot where `terrain::forest`
  says, only drawn: nothing hits them), beds and grain in the rock, tufts in
  the grass, clouds in the lake. With it off the picture is the
  processor's, and that is what the comparison test compares; `COMPARE=dir`
  writes the rich ones too. The woods' formula is in both `terrain.rs` and
  the shader.
- `mesh.rs` (2026-12-29): things made of triangles, drawn by the processor
  on both paths against the land's depth: lofts, tubes, blobs, boxes;
  supersampled on small terminals, smooth-shaded, with a shadow map and
  darkening where things touch. The sailplane is one (`field::sailplane`);
  so is the suit (`people::wingsuit`); the hang
  glider, paraglider and canopy are still flat triangles.
- `field.rs`: the airfield beside the strip in the club's own space (x right,
  z out of the door, y up from the floor): clubhouse, hangar, parked
  gliders, trailers, trees, a windsock that follows the wind. Their shadows
  and the craft's own fall on the land (`shade_ground`). Flying into the
  buildings is a crash (`hits`).
- **The clubhouse** (David, 2026-12-29: "a more proper graphical scene at
  the clubhouse, with human characters, and a view"): `club.rs`, where the
  game starts and flights end up. One room, its tall front open on a deck and
  the real valley, facing the highest peaks (the lake cannot be seen from the
  ground). Eight places to turn to, left to right: the board, Hazel (chief
  instructor), the kea, Kit (wingsuits), the field (the flight menu), the
  logbook, Ines (sailplanes), Arlo (tows, mends, hang gliders). What people
  say first depends on how the player is doing (`lines`). `people.rs` builds
  them each frame from a pose (hands and feet reached for by the joints,
  heads turn, eyes blink, mouths talk). `club_best`: the members' scores to
  beat, set against the test autopilot's.
- **The trick jumps** (David, 2026-12-29: "more acrobatic flying courses for
  the wingsuit. More action"): `lines.rs`, two more wingsuit lines, each on
  a mountain of its own west of the main range (`raise`; kept clear of the
  range's east face, or the gliders' courses change). **The Needles**: a
  slalom round five spires and under two stone arches. **The Steps**: six
  cliffs, skimming each edge, under three arches. The rings (30 m) are laid
  where a suit steered by the curve's own bend gets to (`course`).
  Tricks (`glider::Trick`): rolls (`z` `c`, bumpers) slip 13 m to the side;
  a back flip (`e`, left trigger) pops up and holds back, a front flip
  (`f`, right trigger) drops and shoots on. Only the body turns
  (`spin`, `flip`): the flight and the chase camera go on beneath it, and
  one may be lined up behind another. Trick gates (`Course::gates`): violet
  asks for a roll, green for a flip, either way round, begun up to 1.2 s
  before (finished) or 0.8 s after the ring; worth 300 times the streak and
  a push along (`Glider::push`, over the ground: as airspeed it turned into
  35 m of height and the next ring was missed). Tricks score 100 or 150
  times the streak, up to double at the rock, half each time the same one
  is repeated. Flying into an arch is a crash. `score::Flight` is a craft
  and its line: bests, stars, pars and ghosts are kept for each
  (`needles`, `steps`). The tests fly both with the autopilot and as a
  player would: easy steering, 0.2 s late.
  `JUMP=dir cargo test --release jump_pictures` draws every ring.
- **The challenge board** (`board.rs`): eight challenges, each with a
  silver, a gold and a diamond mark; the badge is the lowest mark held in
  all eight. The marks are the club's own, sized to this valley, not the
  FAI's. Any flight counts; most start an open flight (no rings, no score,
  no ghost). Kept as `board.<key>` in `progress.txt`. Easy, normal and hard
  with less and less shown is not built.
- Pictures: `--shot FILE --club hazel` (or any place, or `wide`);
  `FIELD=dir cargo test --release field_pictures`.

Next: more lands, rings and hazards (birds, power lines, rotor), wave
lift, a better cockpit. The sound's levels and the vario's thresholds want
David's ear; the board's marks and the club's bests want David's flying.

## Release

In the catalog since 2026-12-30 (David: "ready to be launched"). 0.x while
more lands are planned. A tag `vX.Y.Z`, matching Cargo.toml, builds the six
archives (`.github/workflows/release.yml`). `asciiverse/` holds the catalog
entry, its page and the preview; copies go to `hub`. The preview is
`src/preview.rs`: `CAST=asciiverse/soaring.cast cargo test --release preview`
flies the game through its pad input and writes the cast.

## Not to be confused with

- **Glider** and **Glider PRO** (John Calhoun): a paper glider through the
  rooms of a house, already in the catalog.
- **Updraft**: our balloon-flight idea after Balloon Fight.
- **Skare**: our endless ski idea.

## Open

- How honest the one flight model is (lift, sink, glide ratio, speed to
  fly) under the arcade feel of the courses
- Which environments and which events make the first playable version
- The renderer: terrain as a heightfield (voxel space) or polygons, and
  how rings, hazards and wind are drawn so they read in a terminal

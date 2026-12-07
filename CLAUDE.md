# Soaring (working name)

A flight sports game for the Asciiverse catalog: gliding as a sport, in the
terminal. Our own game, Rust + Ratatui. First playable prototype built
2026-12-07 (see "Prototype" below). Repo github.com/theasciiverse/soaring
(private, branch `main`).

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

`cargo run --release`. One flight in the home valley: off tow at 850 m over
the club, a ring course (north along the valley, the range's face in ridge
lift, a spiral of rings up a thermal, final glide), then land on the strip.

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
- `glider.rs`: the polar sink = A v^3 + B n^2 / v (minimum sink 0.55 m/s
  at 76 km/h, best glide about 1:43), total energy (speed and height
  trade), coordinated turns, stall below 17.5 m/s times sqrt(n), airbrakes,
  landing rules (gentle, level, flat ground; the lake is a ditching).
- `course.rs`: rings laid on a 1:22 glide; the ridge rings found by looking
  ahead for the best lift at height with a clear line; the spiral 7.5 m a
  ring at 95 m round its own thermal (the climb worked out from the
  model). A later ring counts too, those between as missed.
- `render.rs`: per-pixel ray march on every core, tussock, pasture, beech
  forest, rock, snow, braided river and strip by height, slope and noise;
  sun with soft shadows and cloud shadows, sky light, the lake's ripples
  and reflection of the mountains, haze by distance and height, cumulus;
  rings and the glider drawn against the depth; Calm's passes; ASCII
  City's six blitters (`blit.rs`, `glyphs.rs`, `octants.rs`, copied).
- `app.rs`: keys (arrows or WASD, b brakes, l auto-level, i swap pitch,
  v chase or cockpit, n characters, space pause, r again, h help), held
  keys by release events or the 0.32 s rule, the HUD (height, speed,
  vario, rings, time, next ring, wind, vario tape), session logging.
- Tests: `cargo test --release` checks the clouds sit over thermals and
  flies the whole course with an autopilot (all 45 rings, none missed,
  landed on the strip in about 12 minutes).
- `--bench` (frame time at 100x30: 3.5 ms octants, 1.5 ms half blocks on
  beast), `--shot FILE` (a 640x360 PPM of the view), `--fly SECS,ROLL,PITCH`
  and `--cockpit` for screenshots.

Next: sound (the vario's tone above all), the clubhouse and its challenge
board, more lands, rings and hazards (birds, power lines, rotor), wave
lift, a better cockpit, gamepad, a ghost of the best run.

## Not to be confused with

- **Glider** and **Glider PRO** (John Calhoun): a paper glider through the
  rooms of a house, already in the catalog.
- **Updraft**: our balloon-flight idea after Balloon Fight.
- **Skare**: our endless ski idea.

## Open

- Name: Soaring for now (David, 2026-12-07). Candidate: Tauihi, Māori "to glide in the air, soar" (Te Aka; waka tauihi is a glider); have a te reo speaker confirm before using it. Check Steam and stores before choosing
- Which kind of craft first: sailplane, hang glider or paraglider
- How honest the one flight model is (lift, sink, glide ratio, speed to
  fly) under the arcade feel of the courses
- Which environments and which events make the first playable version
- The renderer: terrain as a heightfield (voxel space) or polygons, and
  how rings, hazards and wind are drawn so they read in a terminal

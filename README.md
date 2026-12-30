# Soaring

Gliding in the terminal: no engine, only height and the air. Fly a sailplane,
a hang glider or a paraglider over a ray-marched mountain valley, find rising
air under the cumulus and along the slopes, fly the rings, and land back on the
club's strip. Or jump off the summit in a wingsuit and fly the gorge.

Install it with `av install soaring`, or build it:

```
cargo run --release
```

You start in the clubhouse. Left and right look round it, Enter talks to who
is there, reads the logbook or the challenge board, or goes out to the field to
choose a craft (1 to 6 fly one at once). The board has eight challenges, each
with a silver, a gold and a diamond mark; most can be tried on an open flight,
with no rings and the whole valley to fly in.

The wingsuit has three jumps: the gorge, the Needles (a slalom through rock
spires and under stone arches) and the Steps (a stair of cliffs). `z` and `c`
roll, `f` and `e` flip, on a pad the bumpers and the triggers. Violet rings ask
for a roll and green ones for a flip: do it as you go through for points and a
push. Mixing the tricks, and doing them close to the rock, scores more.

Steering is easy at first: the stick is how far you lean, and let go you fly
level. `l` (or Steering in the menu) changes to a real glider's, where the bank
stays where you leave it.

The field's menu has the settings too; `Esc` pauses a flight. `-c sailplane|hang|para|wingsuit|needles|steps` skips it and flies straight away.
Arrows or WASD bank and set the speed, `b` holds the airbrakes, `p` pulls the
wingsuit's parachute, `v` switches between the chase view and the cockpit,
`n` changes the characters the picture is drawn in, `m` the map in the
corner, `h` shows every key.

Each flight is scored: rings (more for a streak of them, up to four times),
blue bonus rings off the line, the wingsuit's proximity to the rock, the
time against par, and the landing (on the strip, near the mark, gently).
One to three stars for how it went, each with its own ask; the best score
and the stars are kept with the settings in `progress.txt` in the data
folder (`~/.local/share/soaring`, `%APPDATA%\soaring`,
`~/Library/Application Support/soaring`).

The sound is made in the game, with no audio files. The vario beeps in rising
air, faster and higher the better the climb, so a thermal can be centred by
ear; strong sink is a steady low tone. The wind rises with the speed. `x`
goes through all sound, no vario, and none; `--mute` starts without any.

Your best run of each flight is kept (`ghost-*.txt`, beside the progress
file) and flies with you the next time, in blue in the view and on the map,
with the seconds ahead or behind it at every ring. `g` hides it.

The picture is drawn on the graphics card where there is one (Vulkan, Metal or
Direct3D 12), at full resolution and smoothed when there is time to spare,
with deep clouds and standing trees; otherwise, more plainly, or with `--cpu`, on every core of the processor. `--bench` times
both.

A game pad or joystick flies too: the stick or d-pad banks and sets the
speed, the shoulders and triggers hold the airbrakes, the bottom button pulls
the parachute (or flies again after a landing), the top one switches the
view, the left one starts again, Start opens the menu and Select the help.
Pads go through gilrs, buttons by place from SDL's mapping database;
`SOARING_ANY_PAD=1` takes pads missing from it. On Linux the build links
libudev (`libudev1`); the sound needs ALSA
(`libasound2`); `--no-default-features` builds without pads, sound and
the graphics card.
Use `RUST_LOG=soaring=debug` for the session log, as gilrs is chatty.

An [Asciiverse](https://asciiverse.sh) title. The ASCII glyph shapes are measured
from DejaVu Sans Mono.

## Licence

MIT.

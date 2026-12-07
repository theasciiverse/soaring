# Soaring

Gliding in the terminal: no engine, only height and the air. Fly a sailplane,
a hang glider or a paraglider over a ray-marched mountain valley, find rising
air under the cumulus and along the slopes, fly the rings, and land back on the
club's strip. Or jump off the summit in a wingsuit and fly the gorge.

```
cargo run --release
```

The start menu chooses the craft and the settings; `Esc` opens it again in
flight. `-c sailplane|hang|para|wingsuit` skips it and flies straight away.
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

A game pad or joystick flies too: the stick or d-pad banks and sets the
speed, the shoulders and triggers hold the airbrakes, the bottom button pulls
the parachute (or flies again after a landing), the top one switches the
view, the left one starts again, Start opens the menu and Select the help.
Pads go through gilrs, buttons by place from SDL's mapping database;
`SOARING_ANY_PAD=1` takes pads missing from it. On Linux the build links
libudev (`libudev1`); `--no-default-features` builds without pad support.
Use `RUST_LOG=soaring=debug` for the session log, as gilrs is chatty.

An Asciiverse title, in development. The ASCII glyph shapes are measured
from DejaVu Sans Mono.

## Licence

MIT.

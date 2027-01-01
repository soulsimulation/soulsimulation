# apps/web: the page

What a visitor sees on soul.game: the worlds as they are drawn, the home page, sign-in and the panels. It draws worlds
and runs none: worlds run on `v2/`. How people are drawn: [How the page draws people](../../docs/architecture/people.md).
Rules and test commands: [AGENTS.md](AGENTS.md).

| Path | Contents |
| --- | --- |
| `src/start/` | How the page starts: its entries, the build's settings read at run time, loading late parts, visitor counts |
| `src/world/` | `LiveWorld` and what it holds together: the layer of things and people, the stream's state, links into a world |
| `src/people/`, `src/humanoid/`, `src/creatures/`, `src/things/`, `src/places/`, `src/ground/` | What is drawn: people, animals and their bodies; objects, vehicles and activities; buildings, interiors and named places; terrain, water and plants |
| `src/atmosphere/`, `src/light/`, `src/drawing/`, `src/rendering/`, `src/fx/` | Sky, weather, wind and mood; the sun and lamps; quality, order and cost of drawing; the look; smoke, steam and sparks |
| `src/camera/`, `src/replay/` | Following, Broadcast and free views; past moments |
| `src/hud/`, `src/touch/`, `src/speech/`, `src/god-ui/` | The frame, menus and cards; fingers on a phone; words over heads and subtitles; God Mode |
| `src/souls/`, `src/account/`, `src/pairing/` | Cards, messages and doings of Souls; sign-in and pairing |
| `src/v2-engine/` | What the page reads from the engine |
| `src/gen-mesh/`, `src/score/` | Models and sounds made in the page; music |
| `src/build/` | What only the build runs: the manifest, the changelog and the documentation pages |
| `src/old-worlds/` | What only the worlds of the first engine need |
| `src/fixtures/`, `src/media/` | Samples the tests read; a picture |
| `test/` | Tests of several modules together, and checks a script runs (`*.cpu.mjs`) |
| `served/` | Checks of the page against a world that runs: the stream, its decoder, the owner's message box |
| `scripts/`, `pwa/` | Which media a first visit needs; the icons of the installed app |
| `public/` | Files built into the page |
| `public-assets/` | Static files the launcher serves beside the page: `/modular` (the people's character set), `/models`, `/engine` (campus scenes by year). `pnpm build:viewer` copies them to `dist-assets/` |

3D models and other media are not stored in git; they are served from cdn.soul.game. The building names used in the
scenes (Chiba and the other assemblies) are scene data.

## Credits

- People: Quaternius animated characters, CC0.
- Electric unicycle: Thingiverse model 3001166 by Qwertzu1029, CC BY 4.0 (assembled, scaled and recoloured).
- Retro computer and monitor: JasperTobias on Sketchfab, CC BY 4.0 (`public-assets/models/retro-computer-monitor.credit.json`).

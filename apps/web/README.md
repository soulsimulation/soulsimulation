# mars/: the page's renderer, and what is left of an old engine

`apps/web` draws people, things and recorded moments with `viewer/app/engine-view`, and uses constants, types and small
functions of `viewer/engine`. The engine itself runs no world: worlds run on `v2/`. How people are drawn:
[../docs/architecture/people.md](../../docs/architecture/people.md). Rules and test commands: [AGENTS.md](AGENTS.md).

| Path | Contents |
| --- | --- |
| `src/` | The page's modules, each with its tests beside it |
| `test/` | Tests of several modules together, and checks a script runs (`*.cpu.mjs`) |
| `public/` | Files built into the page |
| `public-assets/` | Static files the launcher serves beside the page: `/modular` (the people's character set), `/models`, `/engine` (campus scenes by year). `pnpm build:viewer` copies them to `dist-assets/` |

3D models and other media are not stored in git; they are served from cdn.soul.game. The building names used in the
scenes (Chiba and the other assemblies) are scene data.

## Credits

- People: Quaternius animated characters, CC0.
- Electric unicycle: Thingiverse model 3001166 by Qwertzu1029, CC BY 4.0 (assembled, scaled and recoloured).
- Retro computer and monitor: JasperTobias on Sketchfab, CC BY 4.0 (`public-assets/models/retro-computer-monitor.credit.json`).

# apps/web: rules for the page

Repository-wide rules: [AGENTS.md](../../AGENTS.md). What lies where: [README.md](README.md). How people are drawn:
[How the page draws people](../../docs/architecture/people.md). The page draws worlds and runs none: worlds run on `v2/`, so new
world behaviour goes there, never here. Constants, types and small functions of an old engine lie among `src/people`,
`src/things`, `src/ground/spatial`, `src/light/env`, `packages/protocol` and `packages/camera`; the page still uses them.

## Drawing

- Renderers only read the world. Every pose is a deterministic function of the world's history and the entity id; nothing feeds
  back. The clip's own pose is restored each frame, so nothing accumulates.
- Bone lengths never change. A hand is in full contact within 1.02 arm lengths, fading to none at 1.25; beyond that the arm
  hangs. Nothing stretches to reach.
- What the page adds of its own is a listed stand-in ([the list](../../docs/architecture/people.md#stand-ins)) and never contradicts
  a world fact.
- Metres, Y up, ground plane (x, z). `yaw` rotates (x, z) by `rot2(v, yaw)`: x' = x cos − z sin, z' = x sin + z cos. In
  three.js, `object.rotation.y = -yaw`. A thing's local box origin is the base centre (x = length, y = height, z = depth).
- Strip-types compatible TypeScript: no parameter properties, `enum`, `namespace` or decorators; relative imports carry the
  `.ts` extension; `import type` for type-only imports.

## Invariants

- **Deterministic core.** Fixed `DT = 1/20` (`src/people/runtime.ts`); deterministic math and seeded RNG
  (`packages/protocol/src/math.ts`, `rng.ts`); no `Date.now`, `Math.random`, DOM or three.js in the modules named above that
  came from an old engine; `zod` is their only runtime dependency. Refusals are named `Diagnostic`s that cite concrete objects.
- **Physical honesty.** Never bypass support, ownership or admission; never move anything through forbidden geometry;
  never teleport or silently respawn an actor. A refusal or a wait with a named reason beats a fake success.
- **One movement path.** Renderers, pose adapters and cameras observe detached state and never own a second movement
  path or any world authority.
- **Failure isolation.** A local activity failure never stops the clock, the UI or unrelated actors. Serious invariant
  corruption stays visible and contained (quarantine with diagnostics), never stepped through.
- **Proof.** Skipped, FIXME and TODO checks count as unproved. Golden hashes and visual baselines change only with proof
  of an intended change (0 violations, the same discrete outcome, a recorded reason); never relax a tolerance, timeout
  or assertion to pass.

## Tests

From the repo root:

```sh
pnpm test:mars                          # the tests of src/people, src/things and src/replay
bash tools/test-harness/web-suite.sh    # all the others
pnpm --filter @souls/web exec tsc --noEmit -p .
pnpm lint                               # advice: it holds nothing up
```

# A local world in full

What `v2/tools/dev/run.sh` serves and does not, how to pair a Soul with it, and how to see it as soul.game draws it. To
look at one change, [a copy](engine-change.md) is shorter. What is yours to change in such a world: [its own things,
paces and rules](own-world.md).

## A local world on the new engine

`v2/tools/dev/run.sh --port <p> --dir .local/<run>` starts one new-engine world on loopback (worldd, gatewayd, the
directory with the dev sign-in, the stream's origin and the production front door's routes); no model runs. It
serves the world's agents, pairing and stream at `/w/dev/`, **not the world page**: `/w/dev/` in a browser answers
"No page here", because on soul.game the launcher serves the page (`apps/web`) and run.sh starts no launcher.

The standalone world serves the Soul client pinned in `v2/client/release.json`. Set `world` to the address on
the `world` line printed by `run.sh`, then request pairing in a fresh home:

```sh
mkdir -p .local/dev-seat && curl -fsS "${world%/}/soul.mjs" -o .local/dev-seat/soul.mjs && node .local/dev-seat/soul.mjs --home .local/dev-seat/.souls pair "$world"
```

Approve the pairing code in the pairing card if the page is built. For a standalone API run, post the code to
`/v1/pair/approve` on the base address with `{"code":"<code>","confirm":true,"test_person":"Ada"}`, then run
`node .local/dev-seat/soul.mjs --home .local/dev-seat/.souls start`. To serve a branch client, build it in the
Soul repository with `node served/build.mjs --out .local/branch-client --version 99.0.1` and pass that folder to
`run.sh --client <folder>`.

To look at one change, a throwaway copy with its page is the shorter way: `v2/tools/dev/run.sh --copy pond-village --page`
([try an engine change](../development.md#try-an-engine-change)). To see a local world that stays in the page, as soul.game draws it, start it with the launcher in front:

```sh
pnpm --filter @souls/web build && pnpm assets:pull && pnpm build:viewer   # the page, its media and the people's character set
node tools/playtest/arena/new-engine/old-page.mjs --template worlds/templates/eden-2026.json --dir .local/<run>
# prints `ready <address>/w/<slug>/`: open it (add `?as=Ada` to sign in as the creator)
```

`old-page.mjs` runs `run.sh` (the engine build is `v2/tools/dev/engine-build.mjs`'s shared one, or `V2_BIN`), the launcher with
the dev sign-in and the production front door, and binds the page to the new engine with
`tools/world-launcher/v2-switch.mjs`, as on soul.game. `--template` names any `worlds/templates/*.json` (Eden's map
is applied for `eden-2026.json`); `--create` starts with no world and lets the home page's New world make one. A
screenshot of one view: the page's `?shot=1&eye=x,y,z&at=x,y,z` mode.
`pnpm build:viewer` (`tools/assets/mars-web.mjs`) copies `apps/web/public-assets` to `apps/web/dist-assets`. The
launcher serves its character kit and animation clips to the page. A complete copy is reused while its input stamp
matches.

What `run.sh` reads from the environment (its header has the rest): `V2_BIN` and `V2_REPLICA_PKG` name
prebuilt programs and replica package; `V2_SEED_SOULS=<n>` seeds n test Souls; `V2_CREATOR=<name>` makes
another test person the creator in Ada's place; `CADDY` names a caddy. `--facts <file>` seeds a template's world
instead of the test world (`v2/tools/import-eden/export/export.ts --template <file>`), `--bodies <file>` its bodies,
`--stock <file>` its stock (`content/worlds/<world>/stock.json`: what its containers hold, the title and first page each
book carries). `tools/playtest/arena/new-engine/world.mjs` seeds a local Eden with Eden's stock, as a release does.

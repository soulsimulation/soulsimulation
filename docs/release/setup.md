# A release's settings, and trying its scripts without a machine

For whoever sets up the deploy, or changes `release.sh`.

## Configuration

Configuration lives in GitHub, never in the repository; preflight names whatever is missing.

| Name | Kind | Purpose |
|---|---|---|
| `SIM_DEPLOY_HOST`, `SIM_DEPLOY_USER` | variables (or secrets) | SSH target of the production host, masked in every log |
| `DEPLOY_SSH_KEY`, `SIM_DEPLOY_KNOWN_HOSTS` | `production` environment secrets | SSH key and the host's known-hosts entry |
| `CLERK_SECRET_KEY` | `production` environment secret | Mints the one-time sign-in token of the look's test person, and of the eyes' probe's creator; without it the scripted first day is `not set up` and the probe fails, its edits not measured |
| `SIM_FIRST_DAY_USER` | `production` environment variable (or secret) | The marked test person's provider user id, for [the look](after.md#the-look)'s first day |
| `SOUL_READ_TOKEN` | secret | Reads the pinned client's release while `soulsimulation/soul` is internal |
| `MERGE_TRAIN_TOKEN` | secret | Opens the changelog pull request so `ci` runs on it |
| `SIM_ORIGIN` | optional variable | Public origin, default `https://soul.game` |

Outside the workflow, the scripts read the same variables from the environment or an untracked `deploy.env`
(copy [`deploy.env.example`](../../deploy.env.example)). The run's public artifacts hold only files that pass
`tools/proof/publication.mjs`; `ship.log` can name the host and never leaves the runner.

The engine's workflows run in the same environment (`production`, the only choice of the input `target`), on a machine
[`install-v2.yml`](../../.github/workflows/install-v2.yml) made. When a value is missing, the job stops before it does
anything and names it.

## Proving it without a machine

[`scratch.sh`](../../v2/tools/ops/release/scratch.sh) makes a throwaway machine in one folder (two Eden worlds seeded by
`worldd seed`, placed as `place-world.sh` places them and served by `worldd serve` from their pins, their gateways,
and a `systemctl` that plays systemd's part), and is release.sh's transport for it:

```sh
cd v2 && cargo build --release -p worldd -p gatewayd -p supervisor -p directoryd
cargo build --release -p ops --bin deploy --bin gateway-upgrade
bash tools/ops/install.sh bundle <install> target/release <page folder>  # the body files: tools/ops/release/bodies.ts
bash tools/ops/release/scratch.sh up <dir> <install> <eden facts.json> ../content/kinds
export RELEASE_SSH="bash tools/ops/release/scratch.sh ssh" RELEASE_TARGET=<dir>
bash tools/ops/release/release.sh bundle <out> <sha> <version> <bins> <page folder> client
bash tools/ops/release/release.sh remote stage <out>
bash tools/ops/release/release.sh remote move <sha>
bash tools/ops/release/scratch.sh down <dir>
```

The facts file is N1's export (`v2/tools/import-eden`). `<bins>` holds `worldd`, `gatewayd`, `directoryd`,
`deploy` and `gateway-upgrade`; `scratch.sh build <dir> <label> [plant|mute]` makes a `worldd` that runs the machine's, or one that
dies when served (`plant`), or one that never serves (`mute`).

## Known limits

- `rollback-v2.yml` has never been dispatched. The rollback and the undo it runs were run on a scratch
  machine; its look (`rollback check`) only with stand-ins.
- `install.sh apply` with an older bundle writes its own page, directoryd, origin and their units over released ones.
- The scratch machine runs no directory and no origin (`scratch.sh` sets `RELEASE_SERVICES` empty), so its move skips
  them; `release.test.mjs` proves that step with stand-ins for `systemctl` and `curl`.

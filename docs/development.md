# Development

From nothing to one running test, a local world, and your change in it. The folders are in the
[repository map](repository-map.md), the page's own in [apps/web/README.md](../apps/web/README.md).

**Get the sources with `git clone`, not as a zip**: `run.sh` asks git which engine they are, and stops in a plain zip with "not a
git repository". If a zip is all you have, run `git init && git add -A && git commit -m sources` in it first, before
any command here, `rule new` among them.

| When you want to… | Open |
|---|---|
| start a task: a worktree, and what it lacks | [A worktree for one task](#a-worktree-for-one-task) |
| run one test, in JavaScript or Rust | [One test](#one-test); which checks a change needs: [testing](testing.md) |
| have a world on your machine | [A local world](#a-local-world); pairing, the page, the options: [local world](development/local-world.md) |
| walk a Soul about in your change | [Try an engine change](#try-an-engine-change); downloads, its creator, pictures before and after, keeping it: [a copy in full](development/engine-change.md) |
| give a world you run an add-on: its own weather, pace or refusals, made by you or a friend; or a new thing | [its own things, paces and rules](development/own-world.md) |
| know why the engine is or is not built again | [engine builds](development/engine-change.md#engine-builds-on-your-machine) |
| set up a cloud machine, change the layout, move a checkout, change the TypeScript version | [the checkout](development/checkout.md) |
| find a file that is not where an issue or an old branch says | [A path that is gone](#a-path-that-is-gone) |

## Requirements

- Node ≥ 22.18. Node runs TypeScript directly by type stripping, so code must be erasable: no `enum`, no parameter
  properties, no namespaces.
- pnpm 10 (the version is pinned in `package.json`).
- For a local world `caddy` 2.10 or newer. Without one on PATH, or with an older one, `run.sh` fetches 2.10.0 for itself
  (`CADDY` names another). Older versions are not tried here; 2.6.2 does not start.
- The engine's Rust toolchain is pinned in `v2/rust-toolchain.toml`. It is needed only where the engine is built: a checkout
  whose `v2/` and `content/` are a published kit's takes the kit's programs ([a first copy without a build](development/engine-change.md#a-first-copy-without-a-build)),
  and one engine version is built once on a machine ([engine builds on your machine](development/engine-change.md#engine-builds-on-your-machine)).

## A worktree for one task

One task, one branch, one folder, from today's main. In the main checkout:

```sh
git fetch origin main
git worktree add -b agent/<issue>-<slug> .worktrees/<name> origin/main     # git ignores .worktrees/
cd .worktrees/<name> && pnpm install --frozen-lockfile
```

Git brings only what it holds. What else a fresh worktree lacks, and the command for each, run from its root:

| Missing, and how it shows | Command | Needed for |
|---|---|---|
| `node_modules`; `Cannot find package …`, no `tsc` | `pnpm install --frozen-lockfile` | nearly everything in JavaScript and TypeScript |
| models, pictures, sounds (`*.glb` and the like); `ENOENT … public-assets/…` | `pnpm assets:pull` (270 MB, once per machine; then from its cache) | the page drawn, and the tests that read media (below) |
| the built page, `apps/web/dist` | `pnpm --filter @souls/web build` | a launcher that serves the page. `run.sh --page` builds it by itself |
| the page's character set, `apps/web/dist-assets` | `pnpm build:viewer` | the same |
| the engine's programs, `v2/target` | nothing to do for `run.sh`; for another tool `node v2/tools/dev/engine-build.mjs` | a local world, benches. Without a change in `v2/` or `content/` nothing is compiled |
| Chromium for Playwright | `pnpm --filter ./apps/web exec playwright install chromium` | browser checks, an entry's sheets |
| in the client's repository, `kit/` | there: `npm run kit` | the client's tests against a world |

**Which web tests need the media:** those whose file names `public-assets`, `core-assets` or a `.glb`, about one in eight. Nearly
all others run without it.

When the change has landed: `git worktree remove .worktrees/<name>`.

## One test

```sh
node --test tools/entry/format.test.mjs                                        # a tool or a package
node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/<file>.test.ts   # the page; without the loader some fail at import
pnpm --filter @souls/web exec tsc --noEmit -p .                                # one package's types
(cd v2 && cargo test -p worldd --test <file> <part of the test's name>)        # Rust: v2/crates/worldd/tests/<file>.rs
(cd v2 && cargo test -p replica --lib <part of the test's name>)               # Rust: a test inside v2/crates/replica/src
```

A Rust test compiles its crate and everything under it first, which takes minutes and several gigabytes the first time. It
needs only this checkout, `rustup` and a C compiler, so it may run on any machine: if the people you work with name one for
builds, run it there. Without one, push the branch: `ci` runs the tests of the area you changed. A test marked `#[ignore = "…"]` says in its reason what it waits for, and `-- --ignored` runs it.

## A local world

```sh
v2/tools/dev/run.sh --port 7400 --dir .local/dev
```

It starts one world on this machine and prints `ready <its address>`; Ctrl-C stops everything it started. No model runs.
It serves agents, not the page. Its options, pairing a Soul with it, and the page: [local world](development/local-world.md).

## Try an engine change

To walk a Soul about in a world that runs your change, to the engine or to a kind of thing (its entry in
`content/kinds`: how it looks, what it does), before anybody reviews it:

```sh
v2/tools/dev/run.sh --copy pond-village
```

**Install first:** `git` and Node. For a change to `v2/` or `content/`, which is built, also `rustup` (the build takes the
toolchain `v2/rust-toolchain.toml` names) and a C compiler. `pnpm install` and the media are needed only to see the copy
drawn (`--page`). What else is missing `run.sh` says, then fetches ([what a first copy needs](development/engine-change.md#a-first-copy-without-a-build)). The pinned
Soul client (15 MB, once, checked by its hash) comes with `gh` when that is signed in, else without any sign-in. A sign-in
is not handed to the copy. `--client <folder>` serves a client you built and downloads none.

It runs the engine of this checkout as it is on disk, committed or not, and builds it when no published kit has it. It
serves a throwaway copy of the template's world on this machine only. When it is up it prints six lines: `ready` (the
address), `world`, `copy` (the template, the commit, how many files differ from it, the build), `soul` (the command
that drives a test Soul), `god` (the command that acts as the copy's creator) and `end`. **It starts no Souls client:** the first
`soul` command pairs the test Soul and starts its client, which takes some seconds, and the first `god` command the creator's.
Each starts a client program on your machine, which runs until the copy ends. `--with-soul` starts the test Soul's with the copy. To keep the world and go on with
it another day, give it a folder ([a copy that stays](development/engine-change.md#a-copy-that-stays)). In a second terminal, with
the folder the `soul` line names:

```sh
<folder>/soul act life:join --wait        # its body stands in the world
<folder>/soul look                        # what is around it, by name
<folder>/soul act bank-bench --wait       # it walks there
```

To see it drawn, add `--page`. As its creator, in pictures before and after, kept for another day: [a copy in
full](development/engine-change.md).

## A path that is gone

Folders moved and much went on 31 December 2026. What moved stands in the table "Before, now" at the end of
[#12300](https://github.com/soulsimulation/soulsimulation/issues/12300); what was deleted stands at the tag `before-maintenance`:

```sh
git log -M --diff-filter=R --name-status --format= | grep '<old name>'         # R100  <old path>  <new path>
git show before-maintenance:<old path>
```

## Conventions

- Engine code is deterministic: a fixed tick, no wall clock and no unseeded randomness; randomness comes from the
  world RNG. A change applies or is refused with a named reason ([engine contract](architecture/engine-contract.md)).
- Engine code names no kind; what a kind needs, its entry in `content/kinds` says.
- Local runs, tests and tools write under ignored paths (`.local/`, `.e2e/`), never into tracked folders.

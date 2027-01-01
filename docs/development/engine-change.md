# A copy of a world that runs your change

The short form is [Try an engine change](../development.md#try-an-engine-change). Here: what a first copy downloads, acting as
its creator, seeing it drawn, comparing it with one without the change, and keeping it.

## A first copy without a build

The engine's programs are published with each world kit, the package the Soul client is tested with. When a kit was built from
the same `v2/` and `content/` as your checkout, `run.sh` uses its programs and builds nothing. Each release has a kit,
so a clone of a release's tag needs no Rust (`<version>`: the one marked Latest under
[Releases](https://github.com/soulsimulation/soulsimulation/releases)):

```sh
git clone --depth 1 --branch v<version> https://github.com/soulsimulation/soulsimulation && cd soulsimulation
v2/tools/dev/run.sh --copy pond-village
```

**What it will do, first:** add `--plan`. It prints what that run would download, with sizes, and whether the engine would be
built, and ends. It asks only which kits there are and writes nothing. It exits with 1 when the run would stop, and says why.

```
what this run needs on this machine (linux-x64):
  fetches  the engine's programs, kit 2.48, built from these same sources: 28.3 MB, 72.2 MB unpacked
  fetches  caddy 2.10.0: 14.9 MB (yours is 2.6.2, too old: 2.10 or newer is needed; yours stays as it is)
  fetches  the Soul client 0.6.35: 13.9 MB
  builds   nothing of the engine
  once: the next start has them
```

- **It builds when** a file in `v2/` or `content/` differs from what every kit was built from, there are no programs for your
  machine (there are for Linux x64 and for Apple silicon Macs, below), GitHub is not reached, or a download is not whole. One
  sentence says which.
- **Where it goes.** Into the checkout's ignored folders (`.local/`, `v2/target`); npm and cargo keep
  their own caches in your home. An older `caddy` of yours stays as it is.
- **What is checked.** The kit against the sha256 published beside it, then each file against the kit's own list; `caddy`
  against the sha512 written in `v2/tools/dev/ready.mjs`. The kit's sum finds a download that broke or was cut short. It does
  not guard against somebody who can change this repository's releases: they could change the kit and its sum together, as
  they could the sources you cloned. Nothing here is signed. The sum of `caddy` is in the sources, so a file changed at its
  publisher later is refused too.
- **On an Apple silicon Mac** the programs are a second file beside the kit, 22 MB, built once the release is out and there some
  hours later; `--plan` says whether they are. Apple has not checked them: they carry no developer's signature. macOS refuses
  such programs when a browser or a mail program has marked them as downloaded. What `run.sh` fetches has no such mark, so they
  start without a question (seen on macOS 15.3 with its checks on). So let `run.sh` fetch them, not a browser; no protection of
  your Mac has to be turned off for them. Where a Mac refuses them all the same, as one managed by an employer may, `run.sh`
  says that they do not start and builds. For an Intel Mac and for Linux on ARM there are none.
- **A fork** that publishes kits of its own names its address in `SOULS_KITS`.

## What a creator does

When the change is about what a world's creator does (an edit, or its refusal), act as the copy's creator. The commands
are those of [the building guide](https://soul.game/docs/build-a-world), with `<folder>/god` in place of
`node ~/.souls/soul.mjs god`:

```sh
<folder>/god describe                     # what is there; the ground is the thing of kind eden:ground
<folder>/god place eden:bench --in <the ground's id> --at -6,0,-4
```

The first of them takes some seconds: it pairs the creator, a test person of this copy. Both commands are for this copy
on this machine alone, and their sign-in is gone with it. They use the copy's own home and address and refuse any other:
`--home`, an address of another world, `import` of a folder, and `cast up` without `--world <the copy's address>`.
Give a file by its full path: the commands run in the copy's folder, not in yours. Their answers name `<folder>/soul`;
where one still says `soul.mjs`, type `<folder>/soul` all the same, for `~/.souls/soul.mjs` is your own Soul's client.

**To measure what moves:** `<folder>/god describe <body>` gives a Soul's place (`at`, in metres), and `<folder>/soul status`
names its body; ask again and again for its way and its speed. What the world itself finds wrong stands in
`<folder>/logs/worldd.log`.

**To see the copy drawn,** add `--page`:

```sh
pnpm install --frozen-lockfile && pnpm assets:pull     # once: about 600 MB of packages, 270 MB of models, no account
v2/tools/dev/run.sh --copy pond-village --page
```

The copy's address, on the line `page`, then shows the world as soul.game draws it, live, with the test Soul in it once it has joined.
The page is built from this checkout, in some seconds and 30 MB, and again only when something in the checkout has
changed (the engine's source aside). It asks nothing of any address but the copy's, and ends with it.
For a picture before and one after, put `?shot&eye=<x>,<y>,<z>&at=<x>,<y>,<z>` (metres) behind the address: the camera stays there.

A kind whose shape you changed in its entry (`looks.shape` in `content/kinds`) is drawn with that shape, in a copy started
after the change. The page has an older drawing of its own for about half of the kinds, a chair, a house or a balloon among them
(`packages/world-compiler/src/core-kit`), and uses that one whatever the entry's shape says.

To catch the Soul on its way, send `<folder>/soul act walk:<x>,<z>` without `--wait`, then the creator's command.

To see what your change does, run the same acts in a copy without it (a second worktree at the commit you started
from; its first build is a whole one) and compare the answers. For example, with the speed of `WALK` halved in
`v2/crates/sim/src/gaits/mod.rs`, `look` says "about 57 s left" on the way to that bench where it said "about 27 s left".

To see your change in a world of your own, made at whatever release, give `--copy` the file its creator's client wrote
(`node ~/.souls/soul.mjs god export mine.souls.json`):

```sh
v2/tools/dev/run.sh --copy mine.souls.json
```

Its things stand where the file has them, each by this checkout's entry for its kind. The kinds and activities its
creator made come with it, under the names they have there and with the models uploaded for them: a Soul uses them, and
`<folder>/god` can change them and make more. A file an older client wrote has no models; its
kinds are then drawn as plain shapes, and the line `from` names them. A picture in a frame is an address and stays one:
the copy's page loads it, and any music, from the web.
Souls arrive where they do in that world; `--at 12,-4` has them arrive at x 12, z -4 metres. The file is read once and never written, and no served world is asked anything.

To keep what you built in a throwaway copy, export it to a full path: `<folder>/god export "$PWD/mine.souls.json"`. A short
name is written into the copy's own folder, and goes away with it. The file holds the things, not the Soul or the past.
`node ~/.souls/soul.mjs god import mine.souls.json --dry` says what would come into the served world your client is
paired with and what would stay away; without `--dry` it is built there. In an empty world it comes with its land. In one
that has things already, they stay as they are, land included: the file's come in beside them, and one that stands there
already isn't built twice. What can't stand there is left out and named, and one `god undo --build` takes the whole import
back. With a thing of a kind that world does not have, nothing is built until you say `--without-them`.

What a public viewer of the world could not read is not in the copy, in its folder or in its log: Souls and what they
held, accounts and past days, what lies in a closed container (a chest, a wardrobe), and the fields an entry keeps to
some (a hand of cards). Nor is whose a thing is, so nothing in the copy is private to anybody. A world may be exported
while Souls talk or carry: what they were doing stays out, and their load is laid back where it first lay, before any
crew took it up, or left out by name. (On open ground, something else may stand there by now.) One more line, `from`,
counts what came and what was left out.

There is one exception. Whether a container is closed stands in its kind's entry, so of a kind this checkout has no entry
for (the file is from a newer release, say) nobody can tell. What is in such a thing is in the copy, and `from` names
the kind. Look at that line before you show the copy, or anything from it, to somebody else.

A file that is no world's export, or one this engine cannot read, ends the command with a sentence that names the kind
or the field, never a value, an id or a path. A copy takes a file of 400 MB and 200,000 things at most.
`v2/tools/dev/export-file.mjs` holds the whole rule.

- **What a build costs.** Measured on a Linux x64 machine with 6 build jobs, an empty compiler cache and the toolchain
  already installed: 4 minutes to the first copy, 2.5 minutes after a one-line change in `sim`, 6 seconds with nothing
  changed, each in the same checkout. A hosted machine with 4 processors needed 7 to 12 minutes for a first copy (8 when last
  measured, and 4.7 after a one-line change in `sim`), and as long again in a second checkout.
  Disk, measured on the hosted machine: about 3 GB, of it 1.5 GB of build in the checkout, 1.3 GB of Rust toolchain and
  0.3 GB of cargo's downloads. A copy itself is about 50 MB while it runs.
  On a small Mac (Apple silicon, 3 processors, hosted): 14 and 12 minutes to the first copy (two runs), about 2.5 GB, and
  8 after a one-line change in `sim` (measured once). The first build also installs `wasm-bindgen`.
- **Ports.** It takes four in a row from 7400; a second copy, or a machine where one is taken, needs another first one
  (`--port 7500`).
- **What it is.** The copy is made from the repository's template (`worlds/templates/<name>/facts.json`; `--copy` with
  a wrong name lists those there are) or from your export file, never from a served world or a world's folder. Its
  name is `<template>-copy-<build>` (of a file, `world` in the template's place; without the build when it stays), the Soul's
  `status` gives that name and the whole build, and every answer carries the header `X-Souls-Copy`.
- **What stays out.** Its programs get none of your shell's environment, so no key or sign-in set there reaches them;
  its accounts are local test ones; it listens on this machine's loopback address only. Its Soul has a home inside the
  copy's folder: your own `~/.souls` is not read.
- **How a throwaway copy ends.** Ctrl-C ends its programs and its Soul and removes its folder. So does a kill, by a small watcher:
  mostly within 2 seconds, and up to about 15 when a program does not end by itself. If one of its programs falls
  over, the last lines of that program's log are printed first. A build under way when `run.sh` alone is killed goes on
  to its end. Only when `run.sh` and its watcher are killed together, or the power goes, does a `souls-copy.*` folder
  stay in the temporary folder, and possibly its programs.
- Without `--page` the address answers a Soul, not a browser.

## A copy that stays

With a folder of its own, new or empty, a copy is still there when you stop it:

```sh
v2/tools/dev/run.sh --copy pond-village --dir <folder>     # the first time; a file of `god export` goes too
v2/tools/dev/run.sh --dir <folder>                         # from then on; --page draws it, as above
v2/tools/dev/run.sh --dir <folder> --back                  # the worlds from before another engine ran it, if there are any
```

Its name, its address, its Soul, its creator and everything built in it are the same at every start. The folder keeps
the port it began with, for the Soul knows the world by its address. Its path has at most 68 characters and no space.

- **Its past.** While it runs, a copy saves what happens in it, minute by minute, in its own folder. With `--page` you can go
  back to any minute since the first start: things stand where they stood then, on the ground as it was. The hours it was
  stopped, or the computer slept, are not in it. For some seconds after a start, the last minute before the stop is not there yet. (A throwaway copy
  has a past as well, for as long as it runs.)
- **What it weighs.** The line `folder` says at each start how large the whole folder is and how far back the past goes. The
  saved minutes have a limit of 2 GB: over it, the oldest hours keep only their first minute. Another limit, in bytes, is
  `WORLDD_HISTORY_MOST_BYTES`, set for the command; it is the one thing a copy takes from your shell. What else the folder
  holds, the record of every act among it, has no limit and grows as long as the world runs. In a measured hour with three
  Souls at work the folder grew by 110 MB, 60 of them the past; the world's steps were as short as without a past.
- **Time goes on without you.** A world's time never stops. What it was stopped for, it goes through at the next start, much
  faster than the clock, with nothing left out: plants grow, and what was under way ends. When the computer slept with the
  world running, the world notices within some seconds and does the same. The lines `time` say how long it was, how far it
  has come, and when it is at the present again. A night of ten hours in the pond village takes about two
  minutes; its Soul and its creator can act meanwhile.
- **Another engine** may run it: your next build, a newer kit, or an older one. Before that engine gets at the folder, a copy of
  the world is set aside in `<folder>.before/`; on a Mac or another disk that shares equal files it takes hardly any room. An
  engine that cannot open the world ends, says why, and leaves the folder as it was, with the command that goes on with the
  last one. When it opened the world and you want the old one back, stop it: `--back` lists the copies, and `--back <number>`
  puts one in the folder's place. The world that was there is kept too, and a page that is still open shows it until you load
  the page again. Between your own builds one copy a day is kept, and from before or after a kit every one. They are yours
  to delete. A build you make while the world runs gets at it at the next start, never before.
- **Newer kinds of things** in your checkout do not change a world that is there. The line `kinds` counts them and gives the
  command that takes them. That command has no way back of its own, so copy the folder first. An older engine leaves out
  what it cannot read of them.
- **To be rid of the past,** stop the world and delete `store` in its folder, and `world/history` with it. The world goes on
  where it was; from then on it saves no past, and there is no way to begin a new one. The start says so.
- **How it ends.** Ctrl-C ends its programs and its Soul; the folder stays as it is. So does a kill, by the same small
  watcher. To delete the world, stop it and delete the folder.
- **One at a time.** A second start on a folder whose world runs says where that world is, and changes nothing.
- A plain `--dir`, without `--copy`, is what it was: a test world for tools, with no past.

## Engine builds on your machine

A local world (`v2/tools/dev/run.sh`, and everything that starts one: `old-page.mjs`, `world.mjs`, the playtest,
proof and test-harness tools) runs this engine version's shared build, not its own: `v2/tools/dev/engine-build.mjs`
builds the release programs and replica's WASM package once per version (the tree hash of `v2/` and `content/` as they
are on disk) into `.local/engine-builds/<key>/` beside the main checkout, publishes it with one rename, and clones it
into a checkout's `v2/target` (`release/`, `wasm-load/pkg/`), where every tool looks. A fresh worktree that does not
change `v2/` builds nothing; one that does builds once, through `sccache` (one cache, `.local/sccache`, 20 GB; without
sccache it says so and builds plainly), and shares the result. Cargo judges a source file by its time alone, so before
it compiles, engine-build gives the time now to every file whose content differs from what the build folder was last
compiled from (`engine-build.compiled`): a file put back with an old time is still built (#7626). `run.sh` first looks for a published kit
of the same version and puts its programs into that folder (`v2/tools/dev/ready.mjs`,
[a first copy without a build](#a-first-copy-without-a-build)); the kit's WASM package lacks the `vectors`
exports. `v2/tools/ci.sh` builds its own; `v2/tools/check/encoding-vectors/run.mjs` and
`v2/tools/bench/replica-equal`, run by hand, stop with an error without them and need a build. Run `node v2/tools/dev/engine-build.mjs` alone to
fetch a checkout's build for a tool that does not start a world (a bench). V2_BIN and V2_REPLICA_PKG still name
other builds; in CI (`CI` set) nothing is shared and the builds are as before.

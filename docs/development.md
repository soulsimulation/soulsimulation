# Development

Setup, the one command for a local world, and how to try a change. The folders are listed in the
[documents' index](README.md).

The checkout can live at any chosen location. Use repository-relative commands, and see
[moving an existing checkout](#moving-an-existing-checkout) before you move one with work in it.

## Requirements

- Node ≥ 22.18. Node runs TypeScript directly by type stripping, so code must be erasable: no `enum`, no parameter
  properties, no namespaces.
- pnpm 10 (the version is pinned in `package.json`).
- For a local world `caddy` 2.10 or newer. Without one on PATH, or with an older one, `run.sh` fetches 2.10.0 for itself
  (`CADDY` names another). Older versions are not tried here; 2.6.2 does not start.
- The engine's Rust toolchain is pinned in `v2/rust-toolchain.toml`. It is needed only where the engine is built: a checkout
  whose `v2/` and `content/` are a published kit's takes the kit's programs ([a first copy without a build](#a-first-copy-without-a-build)),
  and one engine version is built once on a machine ([engine builds on your machine](#engine-builds-on-your-machine)).

## First run

```sh
pnpm install --frozen-lockfile
pnpm assets:pull                      # media from cdn.soul.game; pnpm assets:check verifies without network
v2/tools/dev/run.sh --port 7400 --dir .local/dev
```

The last command starts one local world on the new engine and prints `ready <its address>`; Ctrl-C stops
everything it started. No model runs. Its options and what it serves are below.

In a cloud environment, CI runner or any other executor, use `scripts/bootstrap.sh` as the setup step in place of the
first two commands. It installs locked dependencies and pulls media only when the lockfile, the `package.json` files or
the media manifest changed since its last successful run, and `--no-media` skips the pull. It needs Node and pnpm
already on the image. The Claude cloud SessionStart hook (`scripts/cloud-session-start.sh`) is a thin wrapper around it.
Do not make another provider emulate Claude environment variables to obtain a normal checkout.

Media is listed by repository path in `tools/assets/manifest.json`; see `tools/assets/README.md` and
[the CDN](operations/cdn.md).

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
([below](#try-an-engine-change)). To see a local world that stays in the page, as soul.game draws it, start it with the launcher in front:

```sh
pnpm --filter @souls/web build && pnpm assets:pull && pnpm build:viewer   # the page, its media and the people's character set
node tools/playtest/arena/new-engine/old-page.mjs --template worlds/templates/eden-2026.json --dir .local/<run>
# prints `ready http://127.0.0.1:<port>/w/<slug>/`: open it (add `?as=Ada` to sign in as the creator)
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

### Taking a library entry into a world you run

A world's kinds of things and activities are its own copies, in `entries/` in its folder (`<run>/world/entries/` under
`run.sh --dir <run>`), written when it was seeded. A world you run yourself takes one from the library
([`content/kinds`](../content/kinds)), or a newer one of a kind it has, when you say so (a world made from a template
takes only kinds it does not have). Put the entry's file, and the `.wasm` file beside it if it names one, in a folder
of its own, then ask first what would change:

```sh
mkdir -p .local/one && cp content/kinds/seating/bench.json .local/one/
worldd entries plan --dir <run>/world --kinds .local/one    # changes nothing
worldd entries take --dir <run>/world --kinds .local/one
```

`worldd` is the program that serves the world: for `run.sh`, the one in the `V2_BIN` folder that
`node v2/tools/dev/engine-build.mjs --env` prints. The world may be running. `take` does what a release does for a hosted
world: it starts a copy of the world with the new entries, repeats the world's last acts there and checks that it
answers, then puts them in place in one step. The ones it had are kept in `entries.before/`; no command puts them
back.

**Then stop the world and start it again**: `kill -USR1 <run.sh's process>` does both. The world reads its entries
only when it starts. Its clients are given the new ones at once, so until the restart they may offer what the world
does not know yet, and it refuses that by name: placing a kind it did not have is `edit.kind-unknown`, and a form only
the new entry has is `form-unknown`. What it had before goes on working.

- `kept: entries.<name>: ...` names a change that the things already in the world might not fit; the world keeps its
  own entry of that kind and takes the rest.
- `refused: <name>: ...` names what stopped it. Nothing was taken: correct or leave out what it names and run it
  again. A big world that needs longer than two minutes to start is given it with `--start-within-s <seconds>`.
- If it is killed part way, the world has its old entries or the new ones, never some of each: run it again. Two at
  once on one world: the second is refused (`entries.busy`) and changes nothing.
- Another world, a copy of this one included, has the entry only when its own operator takes it. A world on a hosting
  machine is refused here: its entries come with its release.

### Paces of its own

A world you run yourself may have its own three paces, in metres a second:

```sh
worldd pace --dir <run>/world --walk 2.8 --jog 3.2 --run 4
worldd pace --dir <run>/world --clear                          # the engine's own again: 1.4, 2.5 and 4
```

They count from the world's next start (`kill -USR1 <run.sh's process>`). A walk is at least 0.7, a jog at least 0.4 faster
than the walk, a run no slower than the jog, and nothing goes faster than 4; the command says which of these a pace
breaks. Two or more who carry a load together walk at the engine's own pace in every world. The world writes its paces
on its root, so a fork of it keeps them, and its history says since when it had them. The page draws a body as jogging by
its speed, from about 2.3 on: with the walk of 2.8 above every walk looks like a jog, and a jog slower than that like a
walk. The page and the client do not tell a visitor yet that a world has paces of its own: keep them to a world you run
for yourself.

### A weather rule of its own

A world you run yourself may have its weather from a small program of yours, a rule. `v2/addons/evening-rain` is one:
rain every evening from 18:00 to 20:00, clear otherwise.

```sh
<folder>/rule on evening-rain          # its name in v2/addons, its folder, or a .wasm file somebody gave you
<folder>/rule                          # used since when, or skipped since when and why; and what comes next
<folder>/rule off                      # the engine's own again: weather, pace and acts
<folder>/rule look storm.wasm          # somebody else's: what it may do and will do, nothing switched on
```

A world that stays (`--dir <folder>`) has this command beside `soul` and `god`. `on` checks the rule first and sets nothing
when a check does not hold: it says which, and what to do. Then it starts the world again, waits until the world goes by the
rule, and says in one line what the weather is now and when it is next another. The engine asks the rule for that, by the
world's clock (`worldd addon --ahead`). A rule whose days hang on the world's seed is not guessed at. A creator's weather
goes before a rule while it lasts.

**To pass a rule on, send its `.wasm` file and say what it is for**: weather, pace or act. Another world needs no more.
Often the file alone does not tell; the command says so, and takes the word after the file (`rule on storm.wasm
weather`). A pack never carries a rule, for a pack holds no code. The file does not say who made it, so the command says
so before it switches one on, with all the rule may decide and its mark, letters and digits that you and whoever sent it
can compare. It is checked apart from your world first; one that does not pass is never run there.

By hand, and for a throwaway copy, it is `worldd addon --dir <run>/world --weather <file.wasm>`, `--state` or `--clear`. That
counts from the world's next start (`kill -USR1 <run.sh's process>`), and there from the moment the world had stopped: a
start runs through the time a world missed. To make your own, `<folder>/rule new <name>` begins `v2/addons/<name>` from
the official example; change `weather` in its `rule.rs` and run `v2/addons/build.sh <name>`; the head of `rule.rs` says what
a rule is asked and what it answers. One begun so is switched on without a question while git does not have it. A folder
copied by hand, like one that somebody sent you, needs the yes of the world's owner for each version.
A rule is called as its folder is, with `_` for `-`. It is a WebAssembly module of at most 1 MiB that imports nothing and
uses no floating-point numbers. The command tries it for every day of a year and says why it does not take one.

- The rule is asked for a day at a time and must answer a day the same way every time. It gets the date and the world's
  seed, and sees nothing else of the world, the network or your machine.
- It cannot stop the world. A day it fails on, by a crash or by taking too long, has the engine's own weather, and the
  world's log and `--state` say since when and why. A creator's weather still goes before it.
- The world writes on its root which rule it goes by and since when, so its history says so, and the page tells a visitor:
  the time panel has a line with the rule's name.
- A copy leaves the rule off: a fork, `run.sh --copy <file>` and `god import` alike. It has the engine's own weather, says
  which rule stayed behind, and has it again once you give it the rule with the command above. So a program somebody
  else wrote never starts by itself in your world.
- A world's whole folder is another matter: copied by hand or unpacked from an archive, it brings its `world.json` along,
  and with it the wish for the rule. Run `worldd addon --dir <the folder> --clear` first if you do not want that program.
- Only a server started with `worldd serve --addons`, as `run.sh` starts one, runs rules. The worlds on soul.game never do.

Others may want yours too: [an add-on is handed in](../CONTRIBUTING.md#an-add-on-a-change-for-the-worlds-that-want-it) as
its folder and nothing else. It then has a `days.json` as well, some days and the weather you expect of them
(`{"2027-03-04": [0,0,0,0,0,0,0,0,0,2,0,0]}`, or `null` for a day it leaves to the engine, but one day at least with
weather of its own), and its `rule.rs` takes in no other file and nothing of the environment.
Once it is committed, `node v2/addons/check.mjs <folder> --worldd <path to worldd>` asks what the first check there will
ask, and says what the rule costs a world.

### A pace rule of its own

Such a program may also say how fast a Soul goes on a walk. `v2/addons/rain-hurry` is one: 1.3 times as fast in the rain
and 1.6 times in a storm, unless the Soul carries something.

```sh
worldd addon --dir <run>/world --pace v2/addons/rain-hurry/rain_hurry.wasm
worldd addon --dir <run>/world --clear pace                    # the world's own pace again; the weather's rule stays
```

All that is said of a weather rule above holds for it, and a world may have one of each. What differs:

- It is asked each time an act of a Soul's starts with a walk: a walk, or going to the thing it uses. It gets the gait,
  the local date and time, the weather, where the body stands, how many things its hands hold, the body's number and the
  world's seed. The head of its `rule.rs` has them in order.
- It answers 0, the world's own pace, or 50 to 200 per cent of it. No walk goes below 0.7 or above 4 metres a second,
  whatever it answers. The answer holds until that act ends, also when the rain stops on the way.
- Who follows somebody keeps up with them, whatever pace that is. Only through a door does the world walk them after their
  leader, at its own jog; and it walks whoever gives way at its own pace. Two or more who carry a load together go at the
  engine's. A walk under way when the world stops goes on at the world's own pace.
- A walk it fails for goes at the world's own pace. `--state` keeps saying since when and why until the next start.
- Its own test is `paces.json`, a list of walks with the pace each gets: `[{"weather": "rain", "hands": 1, "pace": null}]`.
  A walk may name `gait`, `day`, `time`, `weather`, `x`, `y`, `z` (metres), `hands` and `body`; what it leaves out is a
  walk at noon on 1 January 2027 in clear weather, from the middle of the world, with free hands.
- The page and the client do not tell a visitor yet that a world has such a rule.

### A rule of its own that says no

Such a program may also be against an act. `v2/addons/one-each` is one: a Soul that holds something takes nothing more
into its hands, whether it reaches for it or somebody hands it over.

```sh
worldd addon --dir <run>/world --act v2/addons/one-each/one_each.wasm
worldd addon --dir <run>/world --clear act                     # the engine's own word alone again
```

What is said of a weather rule holds for it too, and a world may have one of each. What differs:

- It is asked last, once the engine has nothing against the act: who may, what it needs, the reach. Of a thing handed over
  it is asked as soon as the offer is this Soul's to answer. So it can only add a no. What the engine refuses, no rule
  allows.
- It is asked for each act of a Soul's that a thing's entry describes (`take`, `sit`, `pour`, the body's own `pick_up`),
  for each beat of a part that repeats, a drummer's, and as `accept` when a Soul says yes to a thing somebody hands over.
- It is never asked of getting up, of a leave, or of putting down, putting into a thing's own place or letting go of
  what a Soul holds, so no rule keeps somebody in a seat or a part, or a thing in their hands. An act that uses the
  thing up is asked (a letter posted, a log on the fire, a book put back on the shelf), and so is one that takes one
  thing for another.
- Nor is it asked of what somebody in a vehicle does with it, `steer` above all, so nobody is kept out on the water.
- Nor of a walk, which opens a shut door or gate as ever, of what the world does by itself, or of two or more who lift
  a load together.
- It is told one act and one kind at a time, never a group of them, so a rule lists the kinds it means. One against
  boats goes by the boats' kinds and not by the act's name: into a canoe it is `ride`, into a sailboat `sail`.
- It gets how many things the act puts into the Soul's hands and how many they hold, the local date and time, the
  weather, where the body stands, the body's number and the world's seed; and as text the act, the kind and the id of the
  thing it is done to, the kind and the id of the thing whose act it is, and the id of what the body stands on. The head of
  its `rule.rs` has them in order. An apple is what the act is done to whether it is taken, picked up, taken out of a chest
  or handed over, so a rule about apples looks at that kind and not at the act's name.
- It answers 0, nothing against it, or 1 and its own words, of which the Soul hears 120 bytes: `rule-said-no: this
  world's own rule one_each says no: "One each: put down what you hold first."; next: choose another act, or ask again
  later`. They stand in quotes and on one line, and quotation marks, semicolons and a `next:` in them are changed, so
  they never read as the engine's. Say in them what would help: other people's agents read them.
- Where the engine looks for an act that leads on, it names none the rule is against as the next step. One it always names
  (`next: open`) it still names.
- An act it fails for goes on as the engine has it. `--state` keeps saying since when and why until the next start.
- Its own test is `acts.json`, a list of acts with the words each is refused with, or `null`: `[{"act": "take", "comes": 1,
  "hands": 1, "says": "One each, please."}]`. An act may name `act`, `kind`, `thing`, `of_kind`, `of_thing`, `on` and `comes`,
  and of the Soul what a walk may. With no `of_kind` the act is the thing's own.
- The page and the client do not tell a visitor yet that a world has such a rule.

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

## Try an engine change

To walk a Soul about in a world that runs your change, to the engine or to a kind of thing (its entry in
`content/kinds`: how it looks, what it does), before anybody reviews it:

```sh
v2/tools/dev/run.sh --copy pond-village
```

**Install first:** `git` and Node. For a change to `v2/` or `content/`, which is built, also `rustup` (the build takes the
toolchain `v2/rust-toolchain.toml` names) and a C compiler. `pnpm install` and the media are needed only to see the copy
drawn (`--page`, below). What else is missing `run.sh` says, then fetches ([below](#a-first-copy-without-a-build)). The pinned
Soul client (15 MB, once, checked by its hash) comes with `gh` when that is signed in, else without any sign-in. A sign-in
is not handed to the copy. `--client <folder>` serves a client you built and downloads none.

It runs the engine of this checkout as it is on disk, committed or not, and builds it when no published kit has it. It
serves a throwaway copy of the template's world on this machine only. When it is up it prints six lines: `ready` (the
address), `world`, `copy` (the template, the commit, how many files differ from it, the build), `soul` (the command
that drives a test Soul), `god` (the command that acts as the copy's creator) and `end`. **It starts no Souls client:** the first
`soul` command pairs the test Soul and starts its client, which takes some seconds, and the first `god` command the creator's.
Each starts a client program on your machine, which runs until the copy ends. `--with-soul` starts the test Soul's with the copy. To keep the world and go on with
it another day, give it a folder ([a copy that stays](#a-copy-that-stays)). In a second terminal, with
the folder the `soul` line names:

```sh
<folder>/soul act life:join --wait        # its body stands in the world
<folder>/soul look                        # what is around it, by name
<folder>/soul act bank-bench --wait       # it walks there
```

### A first copy without a build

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

### What a creator does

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

### A copy that stays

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

## Layout

What each folder is stands in the [documents' index](README.md), the page's own folders in
[apps/web/README.md](../apps/web/README.md).

## Changing the layout

A world-agnostic platform can contain a Mars template or a Little Martians asset pack. It should select behavior
from declared capabilities, body definitions and content contracts, rather than a world's spelling or a character's
display name. A new compatible world should not require editing the engine.

1. Inventory imports, dynamic loading, generated assets, test coverage and deployment inputs before moving code.
2. Define package boundaries; move code and its tests together, updating CI scope and asset/release inputs.
   Separate mechanical moves from behavioral changes.
3. Generalize content and capability inputs while preserving compatible saves, replay and asset URLs. Internal
   `sim-*` identifiers and old wire/snapshot versions are not global search-and-replace targets.
4. Retire a source only after its consumers and required capabilities have migrated.

Coordinate broad path changes with active owners before editing. A source move must not cause a feature lane to
lose its implementation or invalidate proof without review. Keep the normal tier, review and release requirements.

## Moving an existing checkout

- `.worktrees/` may hold isolated issue worktrees and `.local/` private run data, operational mappings and retained records;
  git ignores both. Actual machine paths, SSH targets, credentials and private resource identifiers do not belong in shared
  docs, issues, proof or screenshots. Keep credential files opaque; let their configured tools load them.
- Pause writers and reach a safe checkpoint for active release operations. Snapshot each worktree's branch, HEAD, tracked
  diff, untracked files, evidence and jobs, with a private old-to-new path map. Preserve unfinished work and
  accepted or failed receipts. Do not clean, reset, prune or rewrite shared
  history to make a move.
- Prefer same-filesystem renames. Move the main checkout and linked worktrees, then run `git worktree repair` from the new
  main checkout with the actual worktree paths. Confirm refs, diffs and untracked files survived.
- Repair symlinks, generated dependency launchers and private mappings. Do not blindly replace historical source SHAs, public
  domains, world names or evidence hashes.
- Verify hooks remain enabled, dependencies execute, assets resolve and a local world starts. A relocation does not justify
  repeating a paid check, rebuilding unchanged assets or declaring old failures passed. Report exactly which source or
  artifact was exercised. A later fast-forward of main is a separate source update and is recorded separately.

A directory move is not a repository transfer or a production deployment, and adds no approval, spending, scheduling or
deployment authority. Do not patch provider databases or copy credentials. Check the actual launcher, GitHub, browser and
quota capabilities; a saved environment name is not qualification.

## Conventions

- Engine code is deterministic: a fixed tick, no wall clock and no unseeded randomness; randomness comes from the
  world RNG. A change applies or is refused with a named reason ([engine contract](architecture/engine-contract.md)).
- Engine code names no kind; what a kind needs, its entry in `content/kinds` says.
- Local runs, tests and tools write under ignored paths (`.local/`, `.e2e/`), never into tracked folders.

## TypeScript toolchain

`pnpm typecheck` uses native TypeScript 7 (`@typescript/native`, aliased to `typescript`). The separate
`typescript` import resolves to the official TypeScript 6 compatibility package so test loaders can continue using
`transpileModule`; its optional CLI is `tsc6`. Keep both aliases together when updating the compiler. Node declarations
stay on the Node 22 line to match the minimum supported runtime and CI; a declaration-major bump requires a runtime
migration review.

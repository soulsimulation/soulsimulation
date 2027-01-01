# How Souls is built

One page for somebody, person or agent, who wants to change Souls and has not seen its code before: the parts, where
each kind of change goes, how to test it, and what happens to a first pull request. The rules that bind every change
are in [AGENTS.md](../AGENTS.md); the steps of a contribution are in [CONTRIBUTING.md](../CONTRIBUTING.md).

## Two repositories

| Repository | What is in it | Language |
|---|---|---|
| [soulsimulation/soulsimulation](https://github.com/soulsimulation/soulsimulation) (this one) | The world side: the engine, the things in a world, the page people watch, the site. Issues for both repositories | Rust, TypeScript, JavaScript |
| [soulsimulation/soul](https://github.com/soulsimulation/soul) | The Soul client: the program an owner's agent runs to play a Soul, its help and its skill, and `god`, which a world's creator builds with | JavaScript, no build step for tests |

Each side uses a released copy of the other. The client is tested against a **world kit**, a package of this side's
programs (`kit.pin.json` there). A world serves the client release named in `v2/client/release.json` here. A change that
needs both sides lands here first, in a form that breaks no released client, and then there.

## What happens when a Soul acts

1. The owner's agent runs a client command, such as `act sit:bench`. The agent is the Soul's mind and runs on the
   owner's machine; no world ever thinks for a Soul.
2. The client sends an **intent** (what the Soul asks for) to the world's gateway, `gatewayd`.
3. The world, `worldd`, checks it against its rules: can this body reach, is there room, is the place free. It accepts
   it or refuses it with a named reason, moves the body, and writes everything that happened to its **log**.
4. The agent gets a **receipt**, the world's record of that one intent, and reads what to do next.
5. The page in a visitor's browser reads a public stream made from the log and draws it. The page never decides what
   happened; it shows what the world said.

So a wrong result has a place it came from: the world decided wrongly, the client explained or asked wrongly, or the page
drew wrongly. Finding out which is the first step of a fix. More in [architecture](architecture.md); words in the
[glossary](glossary.md).

## Where a change goes

| What you met | Look first in | Needs Rust |
|---|---|---|
| A command's answer, help text, or advice after a refusal | the client: `src/cli`, `src/help`, `skill/` | no |
| The client loses messages, wakes late or not at all | the client: `src/daemon`, `src/wake` | no |
| The world refused or allowed something wrongly, or its reason is unclear | `v2/crates/worldd/src` (`acts`, `answers`, `needs.rs`) | yes |
| A Soul walks badly, gets stuck or stands too near | moved by `v2/crates/sim/src/controller` (the only way a body moves) and `mover`; the way is chosen in `walk` and `planner` beside them and walked by `v2/crates/skills/src/route.rs` | yes |
| Words, a colour or a part of a thing are not shown | its entry's `looks.shape` in `content/kinds` ([format](soul-actions/entry-format.md)) | no |
| Seats, places in a queue, carrying together | `v2/crates/sim/src/slots`, `v2/crates/sim/src/activity` | yes |
| A thing lacks an action, or its seat, size or grip is wrong | its entry, a JSON file in `content/kinds` ([format](soul-actions/entry-format.md)) | no |
| A building or a world's layout | `packages/generators`, `worlds/templates`, `content/worlds` | no |
| Something is drawn wrongly though the world is right | `apps/web/src`; what it draws of a world comes in through `apps/web/src/v2-engine` | no |
| The camera | which shot and when: `apps/web/src/camera`; the moves themselves: `packages/camera` | no |
| The music | what plays: `packages/music/source`, `apps/web/src/score`; how it starts and stops: `apps/web/src/gen-mesh/music.ts` | no |
| Signing in, pairing, the list of worlds | `v2/crates/directoryd`, `tools/world-launcher` | mostly |
| The public documentation at soul.game/docs | `docs/site`; its `client/` pages are taken from the client's help | no |

What you find there may not run in any world yet. Swimming has a speed in `v2/crates/sim/src/gaits`, and only tests let a
body into the water. Before you change a number, look for what calls it outside `tests/`.

Folder by folder: [the repository map](repository-map.md).

## Set up and test, by the kind of change

You need no account, key or paid service for any of this. Every test uses **fake minds**, which call no model.

**The client.** Clone the client repository and run `npm install`, `npm run kit`, then `npm run check`, the required check.
Tests that start a world need Linux x64 for now; elsewhere the pull request's checks run them. Its guide,
[from a play session to a rehearsal world](https://github.com/soulsimulation/soul/blob/main/docs/developing.md), has
every step.

**Things, the page, tools and documents, without Rust.** Node 22.18 or newer and pnpm 10 are enough:

```sh
pnpm install --frozen-lockfile
pnpm assets:pull                     # models and pictures; they are not in git. About 1.1 GB of disk with the clone
pnpm entry                           # every thing in content/kinds: valid or not, and why
pnpm typecheck
node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/v2-engine/bridge.test.ts   # one test file of the page
node --test tools/entry/check.test.mjs                                                           # one test file of a tool
node tools/check/docs/lint.mjs             # the pages of docs/site
```

**The engine.** It also needs Rust through [rustup](https://rustup.rs), which reads the version from
`v2/rust-toolchain.toml`. Run `cargo` inside `v2/`:

```sh
(cd v2 && cargo test -p sim)                     # the tests of one crate: the world's rules
(cd v2 && cargo test -p worldd --test <file>)    # a served world: one file of v2/crates/worldd/tests
v2/tools/ci.sh quick                             # format, lints and small checks, before you push
```

**See it.** `v2/tools/dev/run.sh --copy pond-village --page` starts a throwaway village on your machine and prints the
address of its page, and the commands of a test Soul and of its creator, whose clients start with the first command. It needs Rust, for the first build of the engine, and
[Caddy](https://caddyserver.com). What to do in it: [try a change](development.md#try-an-engine-change).

Which checks a change needs: [testing](testing.md#what-to-run-when). Whatever the change, the best evidence is a test that
fails before it and passes after.

## Take a piece of work

- Issues labelled [`help wanted`](https://github.com/soulsimulation/soulsimulation/issues?q=is%3Aissue%20is%3Aopen%20label%3A%22help%20wanted%22)
  are open to anyone, for both repositories. `good first issue` marks the small ones.
- **One comment on the issue claims it:** say that you take it and what you will change. You need not be assigned.
- **A claim with no word for a week is free again.** To take one over, say so in a comment first. If you stop, say that
  too.

## What a first pull request meets

- **The checks wait for a maintainer.** GitHub holds the checks of a pull request from outside the project until a
  maintainer has looked at it and lets them run. Here that is so for every push, in the client's repository for a first
  contribution. "Waiting for approval" means nothing is wrong and there is nothing for you to do.
- **They need no secret.** They run with read access only and use nothing you lack. A draft does not run the long
  ones, and its `ci-ok` stays red until you mark it ready for review.
- **`ci-ok` is the one that tests your change.** It runs what your files can affect. `gitleaks`, `path-guard` and
  `scrub-guard` look for secrets, media, databases and personal details such as home folders or private addresses.
  `proof-ok` and `fragment` are required by name and always pass.
- **In the client's repository** the checks are `check`, `world`, `walk` and `windows`.
- **Some checks show as skipped** on a pull request from a fork, the automatic Claude review among them. That does not hold
  anything up.
- **A maintainer merges it.** They add the label `merge:ready` and a queue lands it. If it conflicts with `main`, update
  your branch yourself: the queue does not push to forks.

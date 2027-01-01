# Versioning and releases

Two repositories, one pin each way. This repository (souls) runs the worlds; `soulsimulation/soul` is the Soul client.
Each names the other's release by version and hash, and neither builds the other's code.

## The two pins

| Pin | Lives in | Names | Moved by |
|---|---|---|---|
| The client pin | `v2/client/release.json` here | a `soul` release: `{version, sha256, bytes, kit, minVersion, supported}` | a pull request here: `node v2/client/pin.mjs pin <x.y.z>` |
| The kit pin | soul's own pin file | a world kit, `kit-<protocol>.<n>`, published from here (`kit.yml`, or each Souls release) | a pull request in soul |

The kit carries what the client borrows from the world side (the replica library, the shared files); its first number
is the wire protocol, `PROTOCOL` in `v2/crates/replica/src/intents.rs`. A world serves a client only when the pinned
release's kit speaks the world's protocol (`pin.mjs` `checkProtocol`). What a kit is: [the world kit](#the-world-kit).

## The window

The world owns the floor, in the client pin:

- `version` is the client the world recommends.
- `supported` is the ones before it, newest first, each `{version, sha256, bytes}`. After a step back to an earlier
  release, the later ones stay in it.
- `minVersion` is the oldest client this Souls release accepts.
- `hold: "<reason>"`, when present, says why the pin is held (a release on a pin behind soul goes on).

`pin.mjs pin <x.y.z>` moves the first two: the release pinned before becomes `supported[0]`. `minVersion` stays, so no
home is refused by a new pin. Pinning the same version again changes nothing in the window.

To raise the floor, name it: `pin.mjs pin <x.y.z> --min-version <x.y.z> --site <url>`. The supported releases under it
go. The tool reads which client the site serves today, and stops without writing when the new floor would refuse it.
It never lowers the floor.
A change of protocol refuses that client on purpose ([a change that needs both repositories](#a-change-that-needs-both-repositories), rule 6); its floor is
written into `release.json` by hand.

Every release in the window is tested. The `pickup` job in `ci` (`.github/workflows/ci.yml`) runs on any change to the
pin or its tools: `pin.mjs check` fetches the pinned release and each `supported` one by hash, unpacks and checks
them file by file, and fails when one cannot be fetched or its bytes are not the pin's; then the compatibility tests
in `v2/client/test/compat/` run against each.

## Who moves what

- **A client release** is cut in soul: a GitHub release `v<x.y.z>` carrying `soul-client-<x.y.z>.tar` and its
  `release.json`.
- **A kit** is published here, by each Souls release or by `kit.yml` started on main.
- **The client pin and the window** move here, in a pull request that runs `pin.mjs pin`.
- **A Souls release** (`0.N`, patches `0.N.x`; 1.0 is kept for the first stable release) is named by the release
  owner. `release.sh bundle` lays the pinned client into the served set with a copy of the pin naming that release
  (`pin.mjs served --release <n>`); the tag `v<n>` and the GitHub Release follow ([release](../release.md)).

## Keeping the pins in step

`node v2/client/pin.mjs stale [--site <origin>]` answers three comparisons as JSON, each `equal`, `behind`, `ahead`
or `unknown`: the client pin against soul's newest release; what `<origin>/w/eden/v1/config` serves against the pin;
soul's kit pin against the newest kit here. A release's preflight (`release-v2.yml`) runs it on the release head's pin:
when soul has a newer release and the pin holds no `hold`, a real run stops with one line naming both versions and
`pin.mjs pin <x.y.z>`, and a dry run prints that line and goes on. The same release builds the kit for its commit
(`kit.yml`, called) and publishes it unless it is a dry run. Once a day `pin-watch.yml` runs the three against
soul.game; any difference opens or comments on the one issue titled "client and world are out of step", and it closes
that issue when all three are equal.

## How a home learns of it

Every world answers `GET /v1/config` (the front door, `tools/world-launcher/cutover.mjs`; the v2 origin,
`v2/client/served/serve.mjs`) with:

```json
{ "soulClient": { "version": "0.4.2", "sha256": "…", "minVersion": "0.4.0", "supported": [], "files": [] },
  "world": { "release": "0.158", "protocol": 2, "kit": "2.2" } }
```

`soulClient` is the served set's `soul-client.json` with the pin's `minVersion` and `supported` (as versions) laid
over it; `world` is the Souls release, its protocol and the pinned kit. A served set without the pin's copy (one a
machine's client switch laid alone) answers its `soul-client.json` as it is, with no `world`.

Holding to the window comes in two steps. First the client holds itself to what `/v1/config` says (soul, #6435).
Later, measured first, the gateway refuses an old client by itself (#6544).

## The world kit

One versioned download, published from this repository, holding everything the client borrows from the world side.
`soul` is plain JavaScript. It never builds Rust. One channel from this repository to `soul`: the kit. One channel
back: a `soul` release, taken here by the pin.

**What a kit is.** One file, `souls-kit-<version>.tar.gz`, attached to a GitHub release of this repository tagged
`kit-<version>`, with `kit.json` beside it and inside it:

```json
{ "version": "2.51", "protocol": 2, "commit": "<40 hex>",
  "sources": { "v2": "<git tree, 40 hex>", "content": "<git tree, 40 hex>" }, "platforms": ["linux-x64"],
  "library": { "sha256": "<of replica_bg.wasm>", "exports": ["WasmReplica", "WasmCopy", "wire_hello", "..."] },
  "files": [{ "name": "lib/replica_bg.wasm", "bytes": 0, "sha256": "..." }] }
```

| In the kit | Holds |
|---|---|
| `lib/` | the library, `replica.js` and `replica_bg.wasm`, the build of `v2/crates/replica` |
| `bin/linux-x64/` | the world programs the client's tests start (`PROGRAMS` in `tools/kit/pack.mjs`), built in release mode |
| `share/` | the files the client's creator commands and tests share with this repository (`SHARE` in `tools/kit/pack.mjs`) |

`sources` says what the programs were built from: the git trees of `v2/` and `content/`. Any checkout can compare them
with its own, which is how `run.sh` tells whether a kit fits it. Older kits do not have it.

**Programs for Apple silicon Macs** are a file of their own beside the kit, `souls-kit-<version>-darwin-arm64.tar.gz`
with its `.sha256`. It holds `bin/darwin-arm64/` with the same programs, and nothing else. `kit.json` does not name it:
the file comes later or not at all, and whoever wants it asks for it by its name. The reasons:

- **A release never waits for a Mac.** `kit-mac.yml` is a run of its own that starts when the run that published the
  kit is over. As a job of `kit.yml`, which a release calls, it would hold the release's run and with it the next
  release step and a rollback.
- **A red build costs nothing but the file.** The kit is out, its page says that there are none for Macs while the file
  is missing, and a Mac builds the engine as before. The next release run tries again, for the last three kits.
- **They are the kit's programs.** The build is of the kit's own commit, and the pack refuses it when its `sources` are
  not the kit's. A file once published is never replaced, because pins name it by hash.
- **They are not signed.** An Apple developer's signature needs an account and a key. Programs fetched by a program
  start without one ([development](../development/engine-change.md#a-first-copy-without-a-build)). The `.sha256` finds a broken
  download, no more.

**Its version** is `<protocol>.<n>`. The first number is the wire protocol the library speaks (`PROTOCOL` in
`v2/crates/replica/src/intents.rs`, 2 today). The second counts kits, one up each time.

**When one is published.** Each Souls release publishes one for its commit. Between releases, `kit.yml` is started by
hand on main when a client change is waiting for something. Nothing publishes a kit on every merge.

`soul`'s pin can name the Mac file too (`programs.darwin-arm64`: its address and sha256), and `soul`'s tests then start
those programs on a Mac. Without it, and on any other machine the kit has none for, `SOULS_KIT=<folder>` points `soul`'s
tests at a folder laid out the same way from a local build of this repository.

### The compatibility rule

1. **Client and library are one pair.** A `soul` release names one kit and carries that kit's library in its served
   set; a home stores the two together. They cannot drift apart on any machine. `soul`'s checks fail when the client
   calls an export that `kit.json` does not list.
2. **A world serves a client only when the kit's first number equals the world's protocol.** The pick-up here
   refuses any other pin; a world already refuses such a client in its first frame.
3. **Inside one protocol number, any kit works with any world, older or newer.** That is what the number means
   (the note on `PROTOCOL` in the code: a change to any frame after the first raises it). So world changes inside a
   protocol number are additive, and a client that uses something new must cope with a world that does not have it yet.

## A change that needs both repositories

1. **World first, alone, additive.** The change here (a new library export, a field number, a kind, a route) merges
   through this repository's normal queue with its own tests, and must leave every released client working.
2. **A kit.** `kit.yml` is run on main (or the next Souls release publishes one).
3. **Client second.** The `soul` pull request raises its kit and uses the new thing. It links the pull request
   here. Until the kit exists its check is red, so it is opened as a draft.
4. **If the new thing is in worlds, not only in the library,** production does not have it until a Souls release. The
   client asks the world, falls back with a plain sentence when it is missing, and never assumes it. A new library
   function that runs only on the owner's machine works at once in every world of the same protocol.
5. **One task may cover both halves.** It is two linked pull requests; it is done when a client release with it is
   pinned here. Both are tried together first with `SOULS_KIT`.
6. **A breaking change raises the protocol number** and is the one case that ships as a flag day: the change here,
   the client release on the new kit, and the pin with a raised `minVersion` all go out in one Souls release. Homes
   on the earlier client are told to upgrade through the [frozen addresses](../architecture/api.md#soul-client-upgrade-frozen).

A defect in the client alone is filed on `soul`.

### Compatibility tests

Tests against released clients run where the thing they guard lives:

| Guards | Test | Runs |
|---|---|---|
| A new client takes over a home from any released client, data untouched | the released bundles, upgraded to the head client | in `soul`, on every pull request and tag |
| The world keeps answering released clients: the frozen addresses, the upgrade refusal, pairing again by former ids | `v2/client/test/compat/` with the two 2.36 bundles, plus the pinned release and each one the pin lists as `supported`, fetched by hash | here, when world code, the origin or the pin changes |
| The first day works with the client the worlds will serve | the first-run walk with the pinned client | here, in the pick-up check and before a Souls release |

## Changelog

1. Each pull request with something for users adds a fragment under `changes/` ([format](../../changes/README.md)), or
   carries `no-changelog`.
2. `tools/changelog/compile.mjs --version <v>` folds the fragments into a new section of `CHANGELOG.md` and the
   release notes, and deletes them.
3. The tag `v<version>` goes on the commit that shipped, and the GitHub Release takes those notes: the job `publish` of
   `release.yml`, the job `release` of `release-v2.yml` when the engine is released alone, or `publish.yml` for a release shipped by hand.

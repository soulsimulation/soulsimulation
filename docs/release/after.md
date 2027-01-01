# After a release: the look and the post-checks

What the run looks at by itself on the real address, and what the release owner does by hand once it is live.

## The look

The release looks at the real address itself, after every deploy and in every dry run: the job `look`
([`tools/release/look.mjs`](../../tools/release/look.mjs), #7383), in headless Chromium on a `souls-timed` runner's GPU (#7960: the hosted runner's software drawing spent most of its time to Live linking shaders). Its summary is
one table, a row per step with its seconds; a failed step fails the job by name, and publish waits for it.

- **Signed out:** the home page draws (its hero and the listed worlds), the world is up (#8040: its public stream's
  pointer, written by the world itself, reaches now; the look waits up to 180 s for it, its own row and seconds, so a
  look that starts while the release restarts the worlds does not spend the draw's time on the start), a world draws
  (`/w/eden/` says Live within 120 s and its stream advances), a Soul moves on it, and Sign in's first step answers (the provider's form opens). A world whose
  Souls all stand still makes "a Soul moves" `unproved`, not failed: the first day's walk is then the check.
- **Signed in, the scripted first day:** the marked test person is signed in with a one-time sign-in token from the
  provider (Clerk's `POST /v1/sign_in_tokens`; no password, no mail). A fake agent (the client the world serves,
  `BRAIN_MODE=fake`, no model) runs `pair`; the page's own Approve on the card approves it; the Soul is seen on the
  page; it is told to walk and the page sees it move; at the end it is retired as the page's Retire does, also when a
  step failed. It needs `CLERK_SECRET_KEY` (production environment secret) and `SIM_FIRST_DAY_USER` (the test person's
  provider user id, a variable); without them the first day is `not set up`, named in the table, and does not fail.
- **Issue checks, in the same sign-in** (#7741), each under its issue number in the table and on one line below the
  verdict: the Soul's look is set from words through the served client and the page draws it changed (#7548); the Soul
  climbs Eden's ladder and the page has it on the holds (#7454); a click on God in a world the test person owns is timed
  from the click to a usable panel, as `tools/release/god-open-time.mjs` times it, against #7516's bar: the
  standing world `release-look` the test person keeps for it (`STANDING_WORLD` in `tools/release/made-worlds.mjs`, which
  no clean-up archives), never another of its worlds, and `unproved` when the test person does not own it (#8017). Each runs
  whatever the walk and the others gave (skipped only with no sign-in or no Soul in the world); a failed one is a
  warning and fails nothing: these are open issues' checks, not the release's. Together they add about 2 minutes to
  the look (at most about 8). #6535's kept words (a whisper to a stopped Soul, read in `pending` ten minutes later) is
  not one of them: its ten-minute wait and two more pairings would double the look for a check that is needed once.
- **A wrong address:** `gh workflow run release.yml --ref main -f version=<v> -f eyes_only=true -f
  look_origin=https://wrong.invalid` looks there, signed out only (a sign-in token is never sent anywhere but
  `SIM_ORIGIN`), and fails with each step named.

By hand: `node tools/release/look.mjs [--origin <url>] [--out <dir>] [--first-day ticket | --first-day
test-person:<name>]` (the first only where the key is, a job in the production environment; the second is a local
world's dev sign-in). The standing world of #8017 is made once by `gh workflow run first-day.yml --ref main -f
what=standing-world` (a production change: the coordinator's yes first).

## Post-checks

The naive-agent first day is the release's own (#8027): a real ship runs `first-day.yml` after its look (job
`first-day`, which gates no other job), a fresh agent that knows nothing of this repository, which the look's fake agent is
not, with the test person signed in by the look's ticket. Its stills are the run's artifact and its verdict the run's
summary; look at the stills. A release is not done until the
`first-day` skill passes on the real address: judge by the screen, never by a client's or another agent's report.
`gh workflow run first-day.yml --ref main` runs it alone; `-f what=post-check` runs
[`tools/release/post-check.mjs`](../../tools/release/post-check.mjs) (Eden, then a new world, made and archived), and
`-f what=approve -f names=<Name>,<Name>` approves those pending Soul cards for a run whose Souls are the test person's.
`-f what=retire-leftovers` retires every live Soul the test person owns, for good, through the page's own Retire
([`tools/release/retire-leftovers.mjs`](../../tools/release/retire-leftovers.mjs)), and lists them: by hand only, when no
release, film or day run is using one. It then archives the check worlds (`first-day-*`, `walk-*`, `god-walk-*`,
`recovery-release-*`) the test person still holds, and asks again for each one named in `-f names=` (a world whose archive
is pending is off the account's list, and only a completed archive frees one of its five worlds); never `release-look`,
never a film's world. Each world and its answer are in the run's summary (#8195).
`-f what=film` and `-f what=rack-bay` run a shoot ([`tools/playtest/films`](../../tools/playtest/films/README.md)) or the
rack-bay stage with the test person as the world's owner (#8029; worlds that stay: the coordinator's yes first).
No check signs in by hand or keeps a signed-in browser profile: the ticket's key never leaves GitHub. The naive agent
needs the repository secret `CLAUDE_CODE_OAUTH_TOKEN`; without it the walk says `not set up`. A check
leaves no world running that was not running before the release: every world holds about 1.9 GB from its start, even
empty, and on 28 Nov the five a post-check or a first-day run had made and only unlisted (walk-0148 to walk-0151,
fd-god-a) were 9.5 GB of the 19.9 GB the worlds held, until the memory limit ended a world every 35 s (#5492).

0. **Before the release**, the worlds running on the machine: `tools/release/running-worlds.mjs`, run there as root
   (`node - list` with this checkout's copy on its input), into `.local/release-<v>/worlds-before.json`.
1. **Eden:** `post-check.mjs eden` (`what: post-check`): the home page, Eden draws, stream requests 200, and no God
   Mode: the test person is not Eden's god, so the page offers none and the check records `godButton` and expects it
   false (#8206). God Mode is checked in a world the test person owns: step 2's new world and the release look's
   `release-look` (#8017).
2. **New world, God Mode for its maker:** `post-check.mjs newworld <out> walk-<run>` (`what: post-check`): made from the home page's New world (Eden village), it draws, its maker sees God Mode; then the check
   **archives the world it made**, also when a step failed, and passes only when the directory says `archived` and the
   world is off the account's list. The archive is the creator's own (`POST /v1/worlds/archive`, as God Mode's Forsake
   world sends it), carried out by the placement oneshot [`v2/tools/ops/archive-world.mjs`](../../v2/tools/ops/archive-world.mjs):
   both units stopped, all data kept, restorable by an operator ([world archive](../../v2/docs/runbook/world-archive.md)).
   Why archive and not one standing `release-walk` world: the step proves what a person does, making a world, from
   the button to its first frame and its maker's God Mode; a reset of a standing world would prove a different path,
   and that world would hold its 1.9 GB between releases. A leftover from an earlier check is archived with
   `post-check.mjs archive <out> <name>`.
3. **First day:** a `--site` run archives every world its account made during the run (the account's worlds before
   and after, each new one archived through the same route), also when it stops half way or is interrupted; a world
   it could not archive fails the run (`aborted`) and is named in `report.json`'s `archived`.
4. **Last, the worlds running again:** the same command into `.local/release-<v>/worlds-after.json`, then `node tools/release/running-worlds.mjs compare .local/release-<v>/worlds-before.json
   .local/release-<v>/worlds-after.json`. It fails with `release.extra-world: <name> (<instance>)` for each world
   running now that was not before; archive it (step 2's `archive`) and compare again. A world fewer (one the release
   skipped, disabled) is not a failure.

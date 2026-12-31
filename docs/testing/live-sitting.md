# A world for a live sitting

A live run on the real site whose world and Souls are the marked test person's (#6499): an unlisted Empty plain, one
creator, five Souls (a foreman and four builders). The test person's sign-in stays in GitHub (`first-day.yml`, modes
`stage-world`, `approve` with `pairs`, `stage-archive`; [`tools/release/stage-world.mjs`](../../tools/release/stage-world.mjs));
the creator and the Souls run on the operator's machine. None of these drives a Soul or starts a build, and no step
calls a model. The setup as approved on #6392: one installation of the client the world serves; the creator in a home
of its own; one ordinary Soul home holding all five Souls; the approvals one at a time; four fresh agents, each bound
to one builder; the Foreman run by the operator, never by an agent.

Rehearse first, on this machine, with fake minds and nothing of the real site:
- the setup: `node tools/release/stage-world.rehearsal.mjs` (every step below but the sign-in, the real directory's
  list and archive, and the agents);
- the two plans, built by scripted participants who each send one `join`:
  `node tools/playtest/rack-bay/site.mjs local --list tools/playtest/rack-bay/fixtures/single-bay-east-final-sheet.json --plan mars:deck_single`
  (13 of 13 places, 24 joints), then `node tools/playtest/rack-bay/site.mjs list --plan mars:shade_site > .local/shade.json`
  and `node tools/playtest/rack-bay/site.mjs local --list .local/shade.json --plan mars:shade_site` (5 of 5, 6 joints).
  This rehearsal pairs each of its Souls in a home of its own; the shared home is the setup rehearsal's.

Who: **C** is the coordinator, who dispatches; **O** the operator, whose machine runs the clients. An approval run takes
about 2 minutes (one minute of it setup), making the world 2 to 5; with five approval runs the whole setup is about 25.
One run at a time holds the test person, and GitHub keeps only one more waiting: let each run end before the next
dispatch. Start only when `gh run list --workflow release.yml --status in_progress` is empty.

1. **O**, once, in a checkout: a key for this sitting. It prints the public half; the private half stays in the folder.
   `node tools/release/stage-world.mjs key --dir .local/sitting`
   And a name nobody would guess, for instance `echo "Sitting $(openssl rand -hex 5)"`: letters, digits, spaces and
   dashes, 40 at most. The address is made from it. Hand the name to **C** privately, as the codes below.
2. **C**: the world. The same name again keeps the same world.
   `gh workflow run first-day.yml --ref main -f what=stage-world -f world='<the name>' -f key=<the printed key>`
   The run fails while the world is on the public list: dispatch it again, the same.
3. **O**: the world's address and its creator's grant, sealed to that key in the run's artifact (`-1` is the run's
   attempt).
   `gh run download <run id> -n first-day-stage-world-<run id>-1 -D .local/sitting`
   `read -r W WORLD GRANT <<< "$(node tools/release/stage-world.mjs open --dir .local/sitting --file .local/sitting/keep/stage.json)"`
   `W` is its url, `WORLD` its address on the site: give **C** `WORLD`, privately.
4. **O**: one client and two homes, in a new folder outside any checkout: the creator's, and one for the five Souls.
   `curl -fsSO "${W}soul.mjs"; G="$PWD/creator/.souls" S="$PWD/souls/.souls"; mkdir -p "$G" "$S"`
5. **The approvals, five runs, one at a time.** Each approval must come within ten minutes of its request: **O** asks
   only when **C** is ready to dispatch, and asks for the next only when the one before is approved and started.
   - **O** asks for the creator and the Foreman; each prints a `code`.
     `SOULS_HOME=$G node soul.mjs god pair "$W" --creator "$GRANT"`
     `SOULS_HOME=$S node soul.mjs pair "$W" --name Foreman`
     **C**: `gh workflow run first-day.yml --ref main -f what=approve -f world=<WORLD> -f pairs='creator=<code>,Foreman=<code>'`
     **O**, when that run is green: `SOULS_HOME=$G node soul.mjs god start` and `SOULS_HOME=$S node soul.mjs start --soul Foreman`.
   - Then Ada, Bo, Cy and Di, each the same way. **O**: `SOULS_HOME=$S node soul.mjs pair "$W" --name Ada --another`;
     **C**: the same dispatch with `-f pairs='Ada=<code>'`; **O**, when it is green: `SOULS_HOME=$S node soul.mjs start --soul Ada`.
     Without `--another` the client asks for nothing (`soul-here`): the home already holds a Soul of this world. The
     same `pair` again answers `here` with the Soul it has: no second Soul is born.
   - One wrong card and nothing in that run is approved: the summary names it; ask again for that one and dispatch again.
6. **O** checks the five: `SOULS_HOME=$S node soul.mjs status --soul <Name>` for each gives five different `soul` ids and
   five different `body` ids. Every command in the shared home names its Soul (`--soul <Name>`): one that does not moves
   the home's default Soul (#8283).
7. **O** gives each builder to a fresh agent, one agent per builder: its own application home with nothing of the
   operator's settings and one allow rule, the client (`node <that folder>/soul.mjs`, as a test seat's, #8238); the
   Souls' home `SOULS_HOME=$S`; and its one Soul, named in every command (`--soul Ada`; `Ada next` to listen). A refusal
   by an agent's own safety check ends that seat, with nothing typed back. The Foreman and the creator are the
   operator's, never an agent's.
8. **O** waits until `SOULS_HOME=$G node soul.mjs god describe` lists the ground; before that, `place` is refused
   `scene.where`.
9. **O**, in the checkout, places one site at a time (#6499): site A first, site B only once pass 1 is over and its four
   builders have left, the shade after pass 2. Each prints the plan's id, the Foreman's point, the four stations and the
   one act that opens the build (`open`, for `act --request-json`).
   `SOULS_HOME=$G node tools/playtest/rack-bay/site.mjs place --god '["node","<that folder>/soul.mjs","god"]' --list tools/playtest/rack-bay/fixtures/single-bay-east-final-sheet.json --plan mars:deck_single --at 4,8.5`
   Site B: the same with `--at 4,48.5`. The shade: `node tools/playtest/rack-bay/site.mjs list --plan mars:shade_site > .local/sitting/shade.json`,
   then the same with `--list .local/sitting/shade.json --plan mars:shade_site --at -36,8.5`.
   **The film** (a graphics card, and a checkout of the release the world runs) starts before the build is opened, by
   itself, from the page and the public stream alone: `node tools/playtest/rack-bay/film.mjs --world "$W" --out .local/sitting/film.mp4`.
   Open the build when it prints `open now`, about a minute later, and only once all four agents have answered and their
   Souls stand at their stations: the crew lifts the first part a few seconds after the third has joined. A fourth who
   joins 30 s late costs nothing; without a fourth the three put up one frame and one of them cannot leave it. Nobody is
   told to leave before the last part is in, and then only after about eight seconds, so that the film shows them step back
   and look at it. The film ends ten seconds after the last has left, or by itself after a minute in which no part is
   placed and nobody comes or leaves; then the take is over: nothing is taken out by force, and step 10 follows.
10. Afterwards **O** ends the clients (`SOULS_HOME=$G node soul.mjs god quit`; `SOULS_HOME=$S node soul.mjs quit --soul <Name>`
    for each of the five), then **C** retires the world's Souls, for good, and archives the world (all its data is kept):
    `gh workflow run first-day.yml --ref main -f what=stage-archive -f world=<WORLD>`
    About 2 to 6 minutes. `pending` in the summary: dispatch it again with `-f args=--pending` (the world is off the
    test person's list by then, and without it nothing is sent). **O** then deletes `.local/sitting` and the folder of
    step 4.

**What is public, what is not.** The run's log, summary and artifact are public. They show the
Souls' names and the answers. The world's name and address are kept out of all three, and masked: strangers who know an
unlisted world's address can walk their Souls into the set. (A new world is on the site's list for the few seconds
before it is taken off.) The creator's grant is an id that names its owner, not a key: pairing with it still needs
that owner's approval. Older public reports of the first-day walk hold the test person's; it is sealed here all the
same. A pairing code is a key while its request waits: whoever is signed in and holds a new Soul's code can approve that Soul as their own, and can decline any
request. The job reads the codes from its event file and masks them before any step could print them. Never re-run these modes with debug logging on: it prints
more than the masks were written for. Hand codes, name and address to **C** privately and never write them in an issue. A card that is not exactly what was named (a creator or a new Soul,
that name, that world, the test person's own grant) is refused, and then nothing in that run is approved; if an approval itself fails after that, the ones before it stay
approved and the summary names the rest. A request lives
seven days at the directory; the client gives it up after ten minutes.

# Recording a proof clip on a GPU runner

When the local machine is busy, record the clip on a `souls-timed` runner with its GPU: write a clip kit in
`tools/proof/clips/<kit>/` (`kit.json` with the template, viewport and any `localStorage` such as
`{"sim.dev": "admin"}`, and `steps.mjs`), push it to an `agent/` branch, then dispatch the timed run from that branch.
The runner brings up the ref's page on a world of the template
(`tools/playtest/arena/new-engine/old-page.mjs`, built in the job); `_shared/cast.mjs` pairs the kit's Souls through
the new client, names them and joins them, and its `walk`, `actOn` and `find` act by words in a Soul's own copy. The
ride kits board by the ride's `board` form, waiting while it is away on its course (`_shared/ride.mjs`). A kit whose
verbs have no new-engine form yet (the television, the core ferris wheel) carries `skip` in its kit.json, saying why
and what is missing, and the runner refuses it by name:

```bash
gh workflow run timed-run.yml --ref agent/<kit-branch> -f command=clip -f ref=agent/<pr-branch> -f args='--kit <kit>'
gh run download <run-id> -D .e2e/clip-<run-id>
node tools/proof/upload.mjs --pr <n> .e2e/clip-<run-id>/clip/<kit>-desktop.mp4
```

The kit and the recorder come from the workflow's branch, the app from `ref`. The recorder runs with
`SIM_PROOF_GPU=hardware`: it fails (exit 5) rather than fall back to SwiftShader, and the log and the sidecar's `gl`
name the renderer. The log also prints the clip's frame timing (frames, mean fps, largest gap) beside the take's wall
clock. The job holds no write token, so the clip comes back as the run's artifact and `upload.mjs` attaches it.

A carry page survey (`runOwnedAttempt` with `tools/proof/drivers/carry-native-page.mjs`, #5418) runs wholly on
one machine: world, page and a headless browser, in a checkout of the tool beside one of the product with
its natives, replica and page built there. On Linux `launchArgs` (`tools/playtest/lib/platform.mjs`) draws on the
graphics card through ANGLE over EGL when an NVIDIA card is found and on SwiftShader otherwise (a caller asking for
`swiftshader` keeps it; macOS is unchanged); the run records the WebGL renderer in `browserProvenance.gl`. It counts
the distinct pictures in its own film (`node tools/proof/distinct-pictures.mjs <film> [from to]`) and fails under 15 a
second over the seconds in which the picture moves: a film drawn slower cannot show whether a climb or a carry is
smooth. A ledger moved to another machine with its evidence records the move once (`ledgerMove`); its earlier records
keep their paths and are read at the new place.

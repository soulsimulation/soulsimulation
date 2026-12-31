# S3 live arms (#1098)

The specs behind #1098's arms, kept so anyone can run one from main. The declarations, arms' commits and results are on #1098.

| Files | Use |
|---|---|
| `s3-<entry>-dry` | scripted-owner seats, no model. Checks that the harness and a server still work together. Their seats act in words, so `act.not-an-id` there says nothing about a live seat. |
| `s3-<entry>-live-sonnet` | the baseline arm. World cap from its cast's `rails`. |
| `s3-<entry>-candidate-sonnet` | the candidate arm: the same casts with `worldBudgetUsd` 0.75. |
| `s3-<entry>-remeasure-sonnet` | the candidate's casts, scored with the v3 questions. |

Entries: `steer-refuse`, `reasonable-actions`, `sustained-intent`.

**Scorer.** The scorer and the question files these specs named read the old client's transcripts and went with #7806.
The arms were scored at scorer version 3; don't compare a card across scorer hashes.

**Run one, no model:**

```bash
node tools/playtest/runs/run.mjs start tools/playtest/runs/specs/1098/s3-steer-refuse-dry.json --out .local/s3-dry
```

**The live arms** (`-live-`, `-candidate-`, `-remeasure-`) do not run today: the engine module refuses a live seat.
They are kept with their casts as the record of what was declared. `run.mjs compare` is gone with the scorer; a run is
judged by the playtest review ([Soul Runs](../../README.md#evaluation-and-comparison)).

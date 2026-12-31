# Safety and abuse limits

What protects a world, its owner and its visitors today. Words of one Soul that turn into actions of another's agent are in
the [threat model](threat-model.md).

## Identity

- **Sign-in** is the directory's (`directoryd`): Clerk in production, and the dev sign-in only on loopback (a local
  world's `v2/tools/dev/run.sh` refuses to start with any other host). The launcher refuses dev auth on a public
  `https` origin. Pairing a Soul is an owner's approval on the world page ([Souls](souls.md)).
- **A god label is not an identity.** The `godName` shown on a world card is free text chosen at creation; the launcher
  refuses a label already shown on another account's world (409 `god-name-taken`). God Mode opens only for the account
  the directory records as the world's creator.

## Limits

The engine's fixed limits, and how they are measured, are in [the limits run](../../v2/docs/runbook/limits-run.md) and
[capacity](capacity.md); work that raises them starts from [scaling](scaling.md).

## World creation

The directory limits how many worlds an account owns and how fast a new account creates them
([worlds](worlds.md#account-limits)), beside each machine's own room. The counts are in its store.
Account caps limit one identity; they do not prove that two accounts are two people.

## Uploads and moderation

Every uploaded file passes the gate of the program that takes it: a creator's models and pictures at the gateway and a
Soul's picture at the directory, both by the engine's own check (`v2/crates/assets`: `check.rs`, `hold.rs`), and a
world's list picture at the launcher (`tools/world-launcher/moderation/`). A gate knows the format by its first bytes,
holds the file to its size, triangle and texture budgets, refuses malformed containers and strips metadata (glTF
`extras`, EXIF/XMP, PNG text chunks). A clean file comes back byte-identical, so its content address is stable.

A classifier then allows, holds or rejects the file; one that fails or takes too long holds it. **None is in force:** the
engine ships only `none`, which allows everything, and so does the launcher unless `SIM_UPLOAD_CLASSIFIER=heuristic`
selects its local stub.

## Model spend

The engine runs no mind. Souls' minds run, and are paid for, in their owners' own agents; launcher worlds run with no
provider keys. The model budget AGENTS.md sets (at most $1 per world per rolling 24 h, default $0.50, reserved before
each provider call) binds any model call a world makes.

## Privacy

Owner words, private rules, journals, feedback, prompts and recovery details stay out of public projections
([views](../../v2/docs/views.md)). An owner's messages to their Soul and a Soul's prayers are kept by the directory, never
in a world's log. Feedback and session reports go to the developers' queue, whose rows never name an account; their
sender's owner can list and delete them.

Joining or organizing shared work, or owning a world, gives nobody another owner's private prompts, agent trace or
media. Records of several participants are put together only when each owner agreed.

A page served on a person's own computer that shows private data checks host and origin on every request, and its key
before it gives any private data: loopback alone is not protection. Text from a world is drawn as text, never as HTML.

A thing's `access: private` (its own, or its nearest owned ancestor's) decides who may use it: other Souls are refused it.
Who sees what is the engine's views: a private view is the public one plus a difference
([views](../../v2/docs/views.md)).

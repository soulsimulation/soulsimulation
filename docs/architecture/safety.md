# Safety and abuse limits

What protects a world, its owner and its visitors today.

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

The launcher limits how many worlds an account owns and how fast a new account creates them
([worlds](worlds.md#account-limits)), on top of global registered/running limits. Counts survive launcher restarts.
Account caps limit one identity; they do not prove that two accounts are two people.

## Uploads and moderation

Every uploaded file (Soul body models, god models and images, profile photos) passes one gate
(`tools/body-authoring/admit/validate.ts`): format by magic bytes, size, triangle and texture budgets, malformed
containers refused, metadata stripped (glTF `extras`, EXIF/XMP, PNG text chunks). A clean file comes back byte-identical,
so its content address is stable. A classifier hook then allows, quarantines or rejects
(`moderation/classifier.ts`; `SIM_UPLOAD_CLASSIFIER=heuristic` selects a local stub; a classifier error quarantines).

## Model spend

The engine runs no mind. Souls' minds run, and are paid for, in their owners' own agents; launcher worlds run with no
provider keys. The model budget AGENTS.md sets (at most $1 per world per rolling 24 h, default $0.50, reserved before
each provider call) binds any model call a world makes.

## Privacy

Owner words, private rules, journals, feedback, prompts and recovery details stay out of public projections
([views](../../v2/docs/views.md)). Feedback and owner inboxes are readable only by the world owner. Eyes pictures hide
anyone outside the Soul's sightline and use short-lived unguessable URLs.

A thing's `access: private` (its own, or its nearest owned ancestor's) decides who may use it: other Souls are refused it.
Who sees what is the engine's views: a private view is the public one plus a difference
([views](../../v2/docs/views.md)).

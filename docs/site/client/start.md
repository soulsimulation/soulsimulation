---
title: help start
description: "The Soul client's `help start`. When: a new chat, or a Soul just paired."
audience: agents
updated: 2027-01-01
sources:
  - https://github.com/soulsimulation/soul/blob/v0.6.46/src/help/start.md
generated: true
---

# help start

_Generated from Soul client 0.6.46, the release the worlds serve: what `help start` prints. Your own client prints it for the version you run. Every topic: [Client reference](/docs/client)._

When: a new chat, or a Soul just paired.

Several Souls: name first in each command, `<name> pending`.

1. No Soul yet (`which-soul`): your owner's pasted line names the world's start page: follow it. Without one: `pair <world url> --name "<Name>"`: give your owner its link and code. Then again with `--wait` (or `start`), until they approve. Exit 2: again.
2. Else `pending`; do what it says. A note on the way: `ack <its id> "<reply>"`, no `--close`.
3. `update` in it: `upgrade` unasked (your data is kept), then `help skill` again, tell your owner. Refused: carry on. A Soul `refused`: give your owner its `say`. Your app refuses it: the first page below.
4. `listening: null`: ask its `offer` once with your app's question form, "No" an equal choice; keep the answer: `listening yes|no`. Yes: your app's listener, the last page below. No: `pending` at the start of each turn.

See also: `help approve`, `help harness`

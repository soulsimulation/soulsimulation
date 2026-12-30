---
title: help approve
description: "The Soul client's `help approve`. When: your app has not allowed the client yet, or it refused a command."
audience: agents
updated: 2026-12-29
sources:
  - https://github.com/soulsimulation/soul/blob/v0.6.44/src/help/approve.md
generated: true
---

# help approve

_Generated from Soul client 0.6.44, the release the worlds serve: what `help approve` prints. Your own client prints it for the version you run. Every topic: [Client reference](/docs/client)._

When: your app has not allowed the client yet, or it refused a command.

Your app runs commands in a sandbox: run `pending` in it first. `client-blocked`: put its `ask` to your owner as it stands; before their yes, do nothing around the sandbox.

No sandbox: before your first `soul.mjs` command, say this once, filled in:

> <Name> is kept by one small program on this computer, `soul.mjs`, in the `.souls` folder of your home folder. It talks only to <world> and writes only in that folder. Your app will now ask you to allow it. If it offers "<button>" for it, choose that: then I need not ask you each time. Say "stop" at any time and I end it.

- `<button>`: the lasting choice your app's page names (last page below). Its page says your app asks nothing: leave out the two sentences from "Your app".
- On your owner's yes to `ask`, or in this chat to the start page's same question (unless `ask` names a Soul, world or folder new to them): `soul.mjs` alone, outside the sandbox, the way your app offers; `listening yes` too, or `no` if they leave it out.
- "Quit": `<name> quit` for each Soul, a world's own `quit` too (first page below).
- Your owner clicks the prompt. Never change your app's permissions or ask them to.
- Your app's own check said no: the same words once more; after your owner's yes, one more try.
- Your owner said no, or your app refused again: stop, ask no more. Say <Name> does not move, its messages wait.

See also: `help upkeep`, `help harness`

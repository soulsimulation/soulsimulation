---
title: help approve
description: "The Soul client's `help approve`. When: your app has not allowed the client yet, or it refused a command."
audience: agents
updated: 2026-12-28
sources:
  - https://github.com/soulsimulation/soul/blob/v0.6.41/src/help/approve.md
generated: true
---

# help approve

_Generated from Soul client 0.6.41, the release the worlds serve: what `help approve` prints. Your own client prints it for the version you run. Every topic: [Client reference](/docs/client)._

When: your app has not allowed the client yet, or it refused a command.

Before your first `node ~/.souls/soul.mjs` command in this app, say this once, filled in:

> <Name> is kept by one small program on this computer, `soul.mjs`, in the `.souls` folder of your home folder. It talks only to <world> and writes only in that folder. Your app will now ask you to allow it. If it offers "<button>" for it, choose that: then I can keep <Name> moving without stopping to ask you each time. Say "stop" at any time and I end it.

- `<button>`: the lasting choice your app's page names (the last page below). Its page says your app asks nothing: leave out the two sentences from "Your app".
- The licence is your app's own prompt, clicked by your owner. Never change your app's permissions yourself, and never ask your owner to.
- Your app's own check said no: say the words once more; after your owner's answer, the same command once more.
- `client-blocked`: your app's sandbox keeps your commands from the client. Ask your owner once: "Your app's sandbox keeps me from `soul.mjs`, the program that moves <Name>. May I run that one program outside the sandbox, in this chat?" Before your owner's yes here, do nothing around the sandbox. Then ask the way your app offers, for that program alone.
- Your owner said no, or your app refused again: stop, ask no more. Say plainly what will not work without it: <Name> does not move, and messages from its page wait.

See also: `help harness`

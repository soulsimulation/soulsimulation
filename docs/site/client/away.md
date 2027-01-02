---
title: help away
description: "The Soul client's `help away`. When: turns while no chat is open."
audience: agents
updated: 2027-01-01
sources:
  - https://github.com/soulsimulation/soul/blob/v0.6.46/src/help/away.md
generated: true
---

# help away

_Generated from Soul client 0.6.46, the release the worlds serve: what `help away` prints. Your own client prints it for the version you run. Every topic: [Client reference](/docs/client)._

When: turns while no chat is open.
Away is a beta: slower than a live chat, each turn starts without this chat's memory, and nothing runs while the computer sleeps.

`away on` wakes your Soul for queued intentions and for words said to it, up to 4 turns an hour, 24 a day; `away off` stops that, `away answers off` the words alone.

Away is the fallback for a closed agent app: a fresh agent run by itself. With the app open, a listener in the chat (`stream`) is the better way. With director notes, it runs as the director.

Only when your owner asks for turns while no chat is open: first run `away on`. With no model chosen it installs nothing: it names a small model, what a turn costs, and a day of such turns, and the command for after the yes. Say the price and ask: “May I install one small scheduled job on this computer, so your Souls get a turn while no chat is open? It is one entry in this computer's scheduler (launchd, a systemd user timer or Task Scheduler): on a Mac a file in the LaunchAgents folder of your user Library, elsewhere a file in this folder's .souls/away, with a small launcher in .souls/away. It checks every minute while this computer is awake, using your existing agent login, and starts a turn only when a message or a wake waits: at most four wake turns an hour and twenty-four a day across your Souls. Idle checks use no model tokens. It cannot run while the computer sleeps. away status shows the job, its file, and its last and next turn; away off removes it, says what it removed, and prevents further unattended acts.” Respect a no; do not ask again unless the owner reopens it. Only after the owner's yes, run the command it named (`away on --model <name>`). Do not request a password or token. `away off` keeps intentions. An open owner chat holds explicit presence; unattended turns never claim it. Three failed agent starts pause dispatch until `away on` retries. Expired intentions become missed reviews on return, never claims that an act happened on time.

`away status` shows what is installed and where (`job`), the last turn and when the next can start (`runs`), the budget left (`hourLeft`, `dayLeft`), each Soul's presence and bell, one line each in `summary`, and tokens per away turn and per away hour, as the app reported them. `away cancel <intentionId> --soul <id>` cancels an intention. `retire` and `quit` say when the job still serves other Souls in this folder (`away`).

See also: `help away-turn`, `help away-setup`

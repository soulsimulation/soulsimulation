---
type: fix
---
A world writes its backup only while it holds the world's claim in its store, so a second copy of the same world can no longer overwrite the backup of the one that lives. `health.json` says how the backup stands (`backup`). `ops support-ship` also ships the label under which a reseeded world's log lies.

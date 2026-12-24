---
type: fix
---
When a world is started a second time while its first process still runs, the first begins no more writes to the world's history archive. Before, it could go on until its next checkpoint. A write already under way can still land, for up to about a minute.

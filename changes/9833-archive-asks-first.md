---
type: fix
---
When a world is started a second time while its first process still runs, the first no longer adds to the world's history archive. Before, it could until its next checkpoint.

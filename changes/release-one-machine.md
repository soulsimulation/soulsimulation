---
type: fix
---
The engine's release and rollback, when started by hand, no longer offer a choice that had no machine behind it: `production` is the only one. A rollback started by hand only looks unless it is told `dry_run=false`: it says which build each world is pinned to and changes nothing. When a value the run needs is not set, it stops before it does anything and names the value.

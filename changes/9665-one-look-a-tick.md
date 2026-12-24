---
type: fix
---
When several loads are stopped on their way down at once, the world looks for another place for one of them at a time, so many of them no longer make one tick long (#9665). A stopped load whose first two places are refused now tries the others too; before, it began again at the first and stayed up.

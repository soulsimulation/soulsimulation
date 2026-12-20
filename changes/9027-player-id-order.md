---
type: fix
---
A public stream player given a baseline whose rows are out of id order plays it whole, as the history reader does, instead of updating it in place.

---
type: fix
---
A kind has at most 64 places in one slot for things, 256 in all of them, and 64 boxes. A new or changed definition with more is refused `kind.too-many`, naming the slot and the number; a world that holds one from before starts as it did (#10391).

---
type: fix
---
An undo (or a redo) that takes a thing out of the world in the very tick an act at it ends is refused `edit.stale` and can be asked again, as an edit is (#9728). Before, that act's end was lost.

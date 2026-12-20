---
type: fix
---
A thing that borrows another kind's places (as a Mars map row borrows an Eden entry) keeps them in a forked world whose kinds an older build read differently: the world judges a put there by the entry as its writes read it. God Mode now takes a put into a borrowed place: the world's edit check and the browser's both judge it by the borrowed entry's places, as the world's commit does, instead of refusing it.

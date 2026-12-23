---
type: fix
---
A world that restarts while crews hold loads always comes up. It used to work out where every held load can rest in its first tick; when that took longer than 15 s the watchdog ended the world, at every start. Now each load is held where it was and one is set down at a time, the lowest first, each saved before the next is begun. If one load alone takes too long, the next start leaves that one held, says so on its crew, in the log and in `health.json` (`left_held`), and sets the others down. It is tried again when its crew asks or leaves. If that ends the world too, this build never again works it out where it can hold the world up: when the last holder asks to leave, it is worked out beside the clock, and set down as soon as that is quick.

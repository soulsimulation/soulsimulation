---
type: fix
---
A public projection whose rows are out of id order never gets the digest of the same rows in order, so row-order drift in a reader is caught again.

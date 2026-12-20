---
type: fix
---
A forked world whose kinds an older build read differently now reads each such kind the way this build reads its entry, for every check of what a place takes: the world's writes, its commit, God Mode's check and the browser's. Before, a put straight into such a thing could be accepted by the write and refused by the commit, and God Mode showed the old places. Once this build has started a fork and rewritten its `world.kinds`, an older build refuses that fork (`served-fork-support-mismatch`) until this build serves it again; no data is lost.

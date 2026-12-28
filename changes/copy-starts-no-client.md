---
type: fix
---
A copy of a world on your machine (`v2/tools/dev/run.sh --copy`) starts no Souls client by itself any more. The first `soul` or `god` command of the copy starts the one it needs, `--with-soul` starts the test Soul's with the copy, and the lines it prints say which runs. A Soul in it that has rules of its own is named there with the command that wakes them; `--with-soul` wakes every such Soul.

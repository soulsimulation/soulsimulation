# One rule of `ground_read_again` taken out; it must be there once.
import sys
p, which = sys.argv[1:3]; s = open(p).read()
was, now = {
    "keep": ("            match self.store.delete(key) {\n                Ok(()) => {}\n                Err(e) if e.name == \"store-unreachable\"", "            match Ok::<(), Refusal>(()) {\n                Ok(()) => {}\n                Err(e) if e.name == \"store-unreachable\""),
    "claim": ("            self.still_ours()?;\n            match self.store.delete(key) {", "            match self.store.delete(key) {"),
    "pass": ("                Err(e) if e.name == \"store-unreachable\" => return Err(e),\n                Err(e) => {\n                    let why", "                Err(e) if !e.name.is_empty() => return Err(e),\n                Err(e) => {\n                    let why"),
    "once": ("            if self.check(key, &again.bytes).is_ok() {\n                return Ok(Ok(again));\n            }\n", ""),
}[which]
if s.count(was) != 1: sys.exit(f"{which}: {s.count(was)} places")
open(p, "w").write(s.replace(was, now)); print(f"{which}: taken out")

# One rule of the thinning taken out; it must be there once. arm-thin.py <repo's v2 folder> <arm>
import sys
root, which = sys.argv[1:3]; T = "tools/archive/src/thin.rs"; S = "crates/worldd/src/serve.rs"
path, was, now = {
    "mark": (T, "        self.mark(to)?;\n", ""),
    "back": (T, "        if self.kept.keeps(start) {\n            while", "        if self.kept.keeps(start) || start > 0 {\n            while"),
    "seam": (T, "                f.to = Some(to);\n", "                f.to = Some(from);\n"),
    "wait": (T, "        if !self.kept.all || behind() || self.older.keys().any(|k| self.thinning(k)) {", "        if !self.kept.all || behind() {"),
    "nolimit": (T, "most.is_none_or(|most| is.bytes <= most)", "most.is_some_and(|most| is.bytes <= most)"),
    "share": (T, "        to >= file.from && self.minutes.range(file.from..=to).next().is_some()", "        to == i64::MAX"),
    "held": (T, "            let later = last >= start.saturating_add(WINDOW);", "            let later = last < start;"),
    "claim": (T, "        may(&self.store)?;\n        let (day, to)", "        let _ = may;\n        let (day, to)"),
    "found": (T, "        if !self.kept.all || behind() ||", "        if !self.kept.all ||"),
    "row": (S.replace(S, T), "                    *ix = was;\n", "                    let _ = (ix, was);\n"),
    "whose": (S, " || key == archive::thin::KEPT {", " {"),
    "passed": (S, "            let Some(mut object) = self.store.get(&key)? else {\n                continue;\n            };", "            let mut object = self.store.get(&key)?.expect(\"there\");"),
    "again": (S, "        s.indexes_again();\n", ""),
    "grace": ("tools/archive/src/lib.rs", "                    self.older.insert(key.clone(), Older::Since(now));\n", "                    let _ = now;\n"),
    "folder": (S, "for key in copies.chain(self.exported_grounds()) {", "for key in copies {"),
}[which]
p = f"{root}/{path}"; s = open(p).read()
if s.count(was) != 1: sys.exit(f"{which}: {s.count(was)} places")
open(p, "w").write(s.replace(was, now)); print(f"{which}: taken out")

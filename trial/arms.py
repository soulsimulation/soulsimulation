# TRIAL: takes one part of the walk's half of the mend away. arms.py <route.rs> <no-coming|no-aside>
import sys
p, what = sys.argv[1:]
s = open(p).read()
a, b = {
    "no-coming": ("let lands_here = gap < 2 * ROOM + SLACK;", "let lands_here = gap < i64::MIN;"),
    "no-aside": ("Some(g) if g < most / 4 =>", "Some(g) if g < most / 4 && g == i64::MIN =>"),
}[what]
assert s.count(a) == 1
open(p, "w").write(s.replace(a, b))

"""Trial only: takes one rule out of the source; the test named beside it must then fail."""
import sys
W, D, T = 'v2/crates/sim/src/activity/carry/whole.rs', 'v2/crates/worldd/src/engine/let_down.rs', None
ARMS = {
    # What stands about a floor's treads, or over a sheet, is not asked about.
    'asked': (W, 'std::iter::once(area).chain(asked).collect()', 'std::iter::once(area).chain(asked.filter(|_| false)).collect()'),
    # What comes over a sheet counts for itself alone.
    'sheet': (W, 'about.extend(over(&about, kids()));', 'about.extend(over(&about, kids().take(0)));'),
    # A thing with no box set in a place counts for nothing.
    'set': (W, 'set: !held && n.slot().is_some(),', 'set: !held && n.slot().is_some() && false,'),
    # A thing that is gone is not seen.
    'gone': (W, 'gone.for_each(|(_, k)| reached(k));', 'gone.for_each(|_| ());'),
    # The clock never asks.
    'clock': (D, 'read.filter(|w| w.still(live, &self.loads, h))', 'read.filter(|w| w.still(live, &self.loads, h) || true)'),
}
p, a, b = ARMS[sys.argv[1]]
s = open(p).read()
assert s.count(a) == 1, (s.count(a), a)
open(p, 'w').write(s.replace(a, b))

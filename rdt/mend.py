p='v2/crates/sim/src/unstick/mod.rs'; s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,(a,s.count(a)); s=s.replace(a,b)
r('    /// A reroute has given this clock a new leg\'s end.\n    moved: bool,\n','    /// A reroute has given this clock a new leg\'s end.\n    moved: bool,\n    /// Back at a leg\'s end, not yet nearer than before; the way left now, and at the last mark.\n    behind: bool,\n    way: i64,\n    way_mark: i64,\n')
r('            moved: false,\n        }\n','            moved: false,\n            behind: false,\n            way: UNSET,\n            way_mark: UNSET,\n        }\n')
r('        self.best = self.best.min(left);\n','        if left < self.best {\n            self.behind = false;\n        }\n        self.way = left;\n        self.best = self.best.min(left);\n')
r('            self.idle = (self.idle - span).max(0);\n        } else {\n','            self.idle = (self.idle - span).max(0);\n        } else if !(self.behind && self.way_mark.saturating_sub(self.way) >= q) {\n')
r('        (self.mark, self.near_mark, self.from, self.at, self.turned) =\n','        self.way_mark = self.way;\n        (self.mark, self.near_mark, self.from, self.at, self.turned) =\n')
r('        self.rerouted();\n        (self.leg, self.from, self.at, self.turned) = (leg, here, now, false);\n','        (self.leg, self.from, self.at, self.turned) = (leg, here, now, false);\n        (self.behind, self.way, self.way_mark) = (true, UNSET, UNSET);\n')
open(p,'w').write(s)

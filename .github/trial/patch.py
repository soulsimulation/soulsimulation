"""Trial only: `timer` has the clock print each second's ticks; `looks` has it look for a place for every held load in one tick."""
import os, subprocess, sys
assert os.getcwd() == subprocess.check_output(['git', 'rev-parse', '--show-toplevel'], text=True).strip()
def put(p, a, b):
    s = open(p).read(); assert s.count(a) == 1, (p, s.count(a), a); open(p, 'w').write(s.replace(a, b))
if 'timer' in sys.argv:
    put('v2/crates/worldd/src/measures.rs', '        self.ticks.record(total);\n', '''        self.ticks.record(total);
        {
            static LAST: std::sync::Mutex<Vec<(u64, [u64; NPHASES])>> = std::sync::Mutex::new(Vec::new());
            let mut l = LAST.lock().unwrap();
            l.push((total, phases));
            if l.len() == 20 {
                let sum: u64 = l.iter().map(|t| t.0).sum();
                let worst = *l.iter().max().unwrap();
                eprintln!("TRIAL ticks 20 sum {sum} max {} phases {:?}", worst.0, worst.1);
                l.clear();
            }
        }
''')
if 'looks' in sys.argv:
    p = 'v2/crates/worldd/src/engine.rs'
    put(p, '        // None at a first tick that left a load held: that is on the disk before another\'s work can end the process.\n', '''        if std::env::var_os("TRIAL_LOOKS").is_some_and(|p| std::fs::remove_file(p).is_ok()) {
            self.trial_looks(tree.get_or_insert_with(|| live.frozen()), c, now);
        }
        // None at a first tick that left a load held: that is on the disk before another's work can end the process.
''')
    put(p, '    /// Where `carry`\'s load goes down: straight down first when `straight`,', '''    /// Trial only: looks for a place for every held load in this one tick, as [`Engine::look_elsewhere`] does for one.
    fn trial_looks(&mut self, tree: &Tree, c: &Controller, now: Micros) {
        let all: Vec<Id> = self.carries.keys().copied().collect();
        let began = std::time::Instant::now();
        let (mut each, mut grounds, mut found) = (Vec::new(), Vec::new(), [0usize; 3]);
        for a in all {
            let t = std::time::Instant::now();
            let node = tree.handle(a).and_then(|h| tree.node(h)).and_then(|n| n.place());
            let here = (self.kept.get(&a).and_then(|k| k.1))
                .or_else(|| node.map(|p| ((p.position, p.orientation), None)));
            let carry = &self.carries[&a];
            let ground = carry.ground;
            let mut plan = carry.planning_copy();
            plan.hoist = None;
            plan.track.clear();
            plan.aside = None;
            plan.bend = None;
            let fixed = Fixed::of(tree, ground).ok();
            grounds.push(t.elapsed().as_micros() as u64);
            let world = (now, Actor::World, Cause::World);
            let why = "souls:partner-left";
            let k = match self.place_beside(c, tree, plan, here, why, world, (fixed, false)) {
                Beside::Goes(_) => 0,
                Beside::Judging(_) => 1,
                Beside::Nowhere(..) => 2,
            };
            found[k] += 1;
            each.push(t.elapsed().as_micros() as u64);
        }
        let all = began.elapsed().as_micros();
        for v in [&mut each, &mut grounds] {
            v.sort_unstable();
        }
        let mid = |v: &[u64]| (v.get(v.len() / 2).copied(), v.last().copied());
        eprintln!(
            "TRIAL looks {} in one tick: {all} us; one: median, most {:?} us, of it the ground {:?} us; goes, judging, \\
             nowhere {found:?}",
            each.len(),
            mid(&each),
            mid(&grounds)
        );
    }

    /// Where `carry`\'s load goes down: straight down first when `straight`,''')

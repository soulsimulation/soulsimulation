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
                let kept = [0, 1].map(|i| TRIAL_KEPT[i].swap(0, std::sync::atomic::Ordering::Relaxed));
                eprintln!("TRIAL ticks 20 sum {sum} max {} kept {} us {} phases {:?}", worst.0, kept[0], kept[1], worst.1);
                l.clear();
            }
        }
''')
    s = open('v2/crates/worldd/src/measures.rs').read()
    open('v2/crates/worldd/src/measures.rs', 'w').write(s + '''
/// Trial only: how many kept loads were judged since the last line, and how long that took, us.
pub static TRIAL_KEPT: [std::sync::atomic::AtomicU64; 2] = [const { std::sync::atomic::AtomicU64::new(0) }; 2];
''')
if 'count' in sys.argv:
    p = 'v2/crates/worldd/src/engine.rs'
    put(p, '                let kept = if why == "souls:partner-left" {\n', '                let trial_t = std::time::Instant::now();\n                let kept = if why == "souls:partner-left" {\n')
    put(p, '                let Some(mut carry) = kept else {\n                    if !self.probe_out(a)', '''                {
                    use std::sync::atomic::Ordering::Relaxed;
                    crate::measures::TRIAL_KEPT[0].fetch_add(1, Relaxed);
                    crate::measures::TRIAL_KEPT[1].fetch_add(trial_t.elapsed().as_micros() as u64, Relaxed);
                }
                let Some(mut carry) = kept else {
                    if !self.probe_out(a)''')
if 'why' in sys.argv:
    p = 'v2/crates/worldd/src/engine.rs'
    put(p, '        let barred = std::cell::RefCell::new(lowering::Barred::default());\n', '''        let barred = std::cell::RefCell::new(lowering::Barred::default());
        let trial = std::cell::RefCell::new(BTreeMap::<&'static str, u32>::new());
        let tell = |what: &'static str| *trial.borrow_mut().entry(what).or_default() += 1;
''')
    put(p, '            barred.borrow_mut().by.extend(&there);\n', '            barred.borrow_mut().by.extend(&there);\n            tell(if there.is_empty() { "nobody there" } else { "somebody there" });\n')
    put(p, '            there.is_ok_and(|v| v.is_empty())\n        };\n        // #7353: straight', '            tell(if there.as_ref().is_ok_and(|v| v.is_empty()) { "rests" } else { "does not rest" });\n            there.is_ok_and(|v| v.is_empty())\n        };\n        // #7353: straight')
    put(p, '                let holder = self.offset_holder(tree, c, &carry, &h, start)?;\n', '                let holder = self.offset_holder(tree, c, &carry, &h, start);\n                tell(if holder.is_some() { "one holds it" } else { "the one left cannot hold it" });\n                let holder = holder?;\n')
    put(p, '                    holder.leg([0, 0], d)\n                        && holder.can_lower(d, band[0] + carry.load.rest - carry.load.above)\n', '''                    let leg = holder.leg([0, 0], d);
                    let low = holder.can_lower(d, band[0] + carry.load.rest - carry.load.above);
                    tell(match (leg, low) {
                        (true, true) => "in reach",
                        (false, _) => "out of reach on the way aside",
                        _ => "out of reach on the way down",
                    });
                    leg && low
''')
    put(p, '                        &|d| holder.reaches(d),\n', '''                        &|d| {
                            let r = holder.reaches(d);
                            tell(if r { "aside in reach" } else { "aside out of reach" });
                            r
                        },
''')
    put(p, '                if let Err(by) = free() {\n', '                if let Err(by) = free() {\n                    tell(if by.is_some() { "a body on the way there" } else { "the way there not to be planned" });\n')
    put(p, '        self.barred = Some(barred.into_inner());\n', '''        {
            let b = barred.borrow();
            let feet = |id: &Id| c.body(*id).map(|m| (m.pose.position.x / 1000, m.pose.position.z / 1000));
            let all = self.activities.everyone(activity).into_iter().flatten();
            let crew: Vec<_> = all.map(|m| (show(m.body), feet(&m.body))).collect();
            let by: Vec<_> = b.by.iter().map(|id| (show(*id), feet(id))).collect();
            let at = carry.release_landing(from).ok().flatten().map(|q| q.map(|p| p.map(|v| v / 1000)));
            eprintln!("TRIAL why {} at {} ms, {rings} places on the rings: {:?}; in the way {by:?}; more {}; its crew {crew:?}; it would lie on {at:?}", show(activity), now / 1000, trial.borrow(), b.more);
        }
        self.barred = Some(barred.into_inner());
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

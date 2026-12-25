# TRIAL, never merged. The rows' judge asks each body by its own size, bodies and joins are given by the environment, plans are timed.
import os, shutil, sys
def sub(p, a, b, n=1):
    s = open(p).read(); assert s.count(a) == n, (p, a, s.count(a)); open(p, 'w').write(s.replace(a, b))
T = 'v2/crates/worldd/tests/'
NEW = os.path.exists('v2/crates/worldd/src/engine/who_carries.rs')
if not NEW:
    # The rows and their judge as on the head after this one.
    shutil.copy('trial/new_member_sheets.rs', T + 'edit_served/member_sheets.rs')
    shutil.copy('trial/new_hand_up.rs', T + 'edit_served/hand_up.rs')
H = T + 'edit_served/hand_up.rs'
sub(H, "    pub(super) reach: i64,\n", "    pub(super) reach: i64,\n    /// Trial: each one's radius, height and reach, µm.\n    pub(super) own: Vec<[i64; 3]>,\n")
sub(H, "            reach: REACH,\n", "            reach: REACH,\n            own: Vec::new(),\n", 2)
sub(H, "    fn number(&self, name: &str) -> u64 {", "    fn size(&self, k: usize) -> [i64; 3] {\n        self.own.get(k).copied().unwrap_or([BODY.0, BODY.1, REACH])\n    }\n\n    fn number(&self, name: &str) -> u64 {")
sub(H, "        let mut bad = Vec::new();\n        let (mut least,", "        let mut bad = Vec::new();\n        let mut own: Vec<String> = Vec::new();\n        let (mut least,")
sub(H, "                high = high.max(at.y - f.y);\n            }\n", """                high = high.max(at.y - f.y);
                let s = self.size(who(h.body));
                if at.y - f.y > s[2] {
                    own.push(format!("Soul {} holds it {} mm over its feet and reaches {}", who(h.body), (at.y - f.y) / 1000, s[2] / 1000));
                }
            }
""")
sub(H, "                let head = pose.pos.y - (f.y + BODY.1);\n", """                let head = pose.pos.y - (f.y + BODY.1);
                let s = self.size(k);
                let under = f.y + s[1] - pose.pos.y;
                if gap < s[0] && under > 0 && pose.pos.y + bounds[1] > f.y {
                    let does = if carry.contains(b) { "carries it" } else { "is by it" };
                    let deep = (s[0] - gap) / 1000;
                    if !carry.contains(b) || deep > 60 {
                        own.push(format!("Soul {k}, {} mm high, who {does}, has it {deep} mm deep in it, {} mm under the top of its head, at {:?}", s[1] / 1000, under / 1000, mm(pose.pos)));
                    }
                }
""")
sub(H, "        assert!(\n            done == seated && ticks > 20,", """        println!("OWN {name}: {} times: {:#?}", own.len(), own.iter().step_by((own.len() / 6).max(1)).collect::<Vec<_>>());
        assert!(
            done == seated && ticks > 20,""")
S = T + 'edit_served/member_sheets.rs'
sub(S, "        super::member_bay::install_presets(&w, bodies);\n    }\n", """        super::member_bay::install_presets(&w, bodies);
    }
    let roster = rd_roster();
    if !roster.is_empty() {
        rd_presets(&w, &roster);
    }
""")
sub(S, "    for (k, h) in hands.iter_mut().enumerate() {\n        let got = h.act(\"activity:join\"", "    for (k, h) in hands.iter_mut().enumerate().take(rd_env(\"RD_JOIN\", 99) as usize) {\n        let got = h.act(\"activity:join\"")
sub(S, "    let mut row = Deck::of(\n", """    // Trial: one who has not joined has a body once it has walked somewhere.
    for (k, h) in hands.iter_mut().enumerate().skip(rd_env("RD_JOIN", 99) as usize) {
        h.walk_to(w.ground, v3((x - 11_500) * 1000, 0, (z - 5_000 + 1_200 * k as i64) * 1000));
        let got = socket_end(&mut h.s);
        println!("WALKED Soul {k}: {} {} {}", got.kind, got.reason, got.detail);
    }
    let mut row = Deck::of(
""")
sub(S, "    Floor {\n        build,\n        first,\n", """    row.own = match bodies {
        Some(b) => rd_sizes(&b.map(str::to_owned)),
        None => rd_sizes(&roster),
    };
    if !roster.is_empty() {
        row.more = row.bodies.iter().copied().zip(rd_more(&roster)).collect();
    }
    row.reach = row.own.iter().map(|s| s[2]).fold(row.reach, i64::max);
    Floor {
        build,
        first,
""")
open(S, 'a').write(open('trial/rd_rows.rs').read())
M = T + 'edit_served/member_storeys.rs'
sub(M, "        Some(&entries),\n    );\n    let content = J::Obj(seeded_entries(&w));\n    let structure", """        Some(&entries),
    );
    let roster = super::member_sheets::rd_roster();
    if !roster.is_empty() {
        super::member_sheets::rd_presets(&w, &roster);
    }
    let content = J::Obj(seeded_entries(&w));
    let structure""")
E = T + 'edit_served.rs'
sub(E, "    serve_by(this_build(), w, socket, store, args, envs)\n}", """    let first = std::env::var("RD_FIRST").ok().map(PathBuf::from);
    let first = first.filter(|_| !RD_NEW.load(std::sync::atomic::Ordering::Relaxed));
    let by = first.as_deref().unwrap_or(this_build());
    println!("SERVED by {}", if by == this_build() { "the build under test" } else { "the other build" });
    serve_by(by, w, socket, store, args, envs)
}

/// Trial: from now on the build under test serves, and not the one first given.
static RD_NEW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);""")
sub(E, "        if l.starts_with(\"worldd: no clear way\") {\n", "        if l.starts_with(\"RD \") || l.contains(\"panicked\") {\n            println!(\"{l}\");\n        }\n        if l.starts_with(\"worldd: no clear way\") {\n")
def turned():
    sub('v2/crates/worldd/src/engine/hand_up.rs', """        Ok(self
            .in_turn_above(tree, b, goes, above, &places)
            .unwrap_or(places))
""", """        let rd = self.in_turn_above(tree, b, goes, above, &places);
        if let Some(t) = &rd
            && *t != places
        {
            let who: Vec<_> = above.iter().map(|m| (m.counter(), c.build(*m).map(|b| b.height_mm))).collect();
            let mm = |s: &Stations| s.iter().map(|(on, p, _)| (on.counter(), p.x / 1000, p.z / 1000)).collect::<Vec<_>>();
            eprintln!("RD TURNED {who:?}: places {:?}, sent to {:?}", mm(&places), mm(t));
        }
        Ok(rd.unwrap_or(places))
""")
turned()
if len(sys.argv) > 1 and sys.argv[1] == 'old':
    sys.exit(0)
U = 'v2/crates/worldd/src/engine/hand_up.rs'
sub(U, "        let stands = make();\n        kept.none |= stands.is_none();\n", """        let rd = std::time::Instant::now();
        let stands = make();
        eprintln!("RD PLAN {} us slot {} alone {} {} {:?}", rd.elapsed().as_micros(), at.1, at.2, if stands.is_some() { "found" } else { "none" }, at.3);
        kept.none |= stands.is_none();
""")
P = 'v2/crates/worldd/src/steps.rs'
sub(P, "                    self.hand_up_plans.found_none();\n                    let mut next = work(&free);\n", "                    self.hand_up_plans.found_none();\n                    let rd = std::time::Instant::now();\n                    let mut next = work(&free);\n                    let rd_first = rd.elapsed().as_micros();\n")
sub(P, "                        let mut other = None;\n                        for order in hand_up::orders(&all) {\n", "                        let mut other = None;\n                        let mut rd_n = 0;\n                        for order in hand_up::orders(&all) {\n                            rd_n += 1;\n")
sub(P, "                            Some(other) => (next, free) = other,\n                            None if self", """                            Some(other) => {
                                (next, free) = other;
                                let who: Vec<_> = free.iter().map(|m| (m.body.counter(), hand_up::frame_of(c, m.body))).collect();
                                eprintln!("RD CHOSE at {now} order {rd_n}, takes {:?}, {who:?}", next.as_ref().map(|n| (n.0.map(|j| j.1), n.1.len())).ok());
                            }
                            None if self""")
sub(P, "                            None => self.hand_up_plans.no_other(plan, all, now),\n                        }\n", "                            None => self.hand_up_plans.no_other(plan, all, now),\n                        }\n                        eprintln!(\"RD ORDERS {} us, the first {rd_first} us, {rd_n} asked, waits {}\", rd.elapsed().as_micros(), self.hand_up_plans.waits());\n")
if NEW:
    W = 'v2/crates/worldd/src/engine/who_carries.rs'
    sub(W, "        let asm = self.asm.as_mut();\n        let asm = asm.ok_or_else", "        eprintln!(\"RD WENT at {now} place {} who {who:?} clears {clears} apart {apart} minutes {minutes}: {} {}\", place.1, reason.refusal.name, reason.refusal.detail);\n        let asm = self.asm.as_mut();\n        let asm = asm.ok_or_else")
sub('v2/crates/worldd/src/steps.rs', "        if self.working(c, crew, now) || self.raise_parked(crew) || self.kept.contains_key(&crew) {", "        if self.fetches.took(crew) {\n            eprintln!(\"RD TOOK working {} parked {} kept {} carry {}\", self.working(c, crew, now), self.raise_parked(crew), self.kept.contains_key(&crew), self.carries.contains_key(&crew));\n        }\n        if self.working(c, crew, now) || self.raise_parked(crew) || self.kept.contains_key(&crew) {")
sub('v2/crates/worldd/src/engine/lies_above.rs', "        // Over somebody, or where it would tip, it is carried aside and set down there.", "        eprintln!(\"RD LAYS {done:?}\");\n        // Over somebody, or where it would tip, it is carried aside and set down there.")

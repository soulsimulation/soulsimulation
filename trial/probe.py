def ed(p,reps):
    s=open(p).read()
    for a,b in reps:
        assert s.count(a)==1,(p,a[:80],s.count(a)); s=s.replace(a,b)
    open(p,'w').write(s)
C='v2/crates/sim/src/activity/carry/mod.rs'
ed(C,[
("""                if wanted.is_some_and(|wanted| !wanted(d)) {
                    continue;
                }
""","""                if wanted.is_some_and(|wanted| !wanted(d)) {
                    continue;
                }
                let say = |why: &str| {
                    if wanted.is_some() && d[1].abs() < 500_000 {
                        eprintln!("PROBE {d:?} {why}");
                    }
                };
"""),
("""                if shift.is_none() && !way(r, toward) {
                    continue;""","""                if shift.is_none() && !way(r, toward) {
                    if wanted.is_some() && d[1].abs() < 500_000 {
                        let k = (1..=(r + RING - 1) / RING).find(|k| {
                            let s = r.min(RING * k);
                            !free(&shifted([s * toward[0] / 1_000_000, s * toward[1] / 1_000_000]))
                        });
                        let s = r.min(RING * k.unwrap_or(1));
                        let q = shifted([s * toward[0] / 1_000_000, s * toward[1] / 1_000_000]);
                        let all: Vec<_> = fixed.near(bounds(&q)).into_iter()
                            .filter(|&k| fixed.heights[k][0] < band[1] && fixed.heights[k][1] > band[0] && overlap(&q, &fixed.quads[k]))
                            .map(|k| (fixed.quads[k], fixed.heights[k])).collect();
                        say(&format!("way stops at {s}: clear {} bodies {:?} first {first:?} band {band:?} boxes {all:?}", clear(&q), bodies(&q)));
                    }
                    continue;"""),
("                let below = resting(d)?;\n","                let below = match resting(d) { Ok(v) => v, Err(e) => { say(&format!(\"RESTING ERR {} {}\", e.name, e.detail)); return Err(e); } };\n"),
("""                    || (shift.is_some() && !way(r, toward))
                {
                    continue;""","""                    || (shift.is_some() && !way(r, toward))
                {
                    say(&format!("not borne or hit: top {top} at_top {} box {} hit {:?}", borne_at_top(fixed, top, contact),
                        self.box_borne(fixed, top, (Vec3::new(under.x + d[0], under.y, under.z + d[1]), turn)), fixed.hit_span(&target, [top, band[1]], &[])));
                    continue;"""),
("                    if clear && rests(d, &target, below) {\n","                    let ok = clear && rests(d, &target, below);\n                    say(&format!(\"strips {clear} ok {ok} below {below:?}\"));\n                    if ok {\n"),
])
E='v2/crates/worldd/src/engine.rs'
ed(E,[
("                let selected = held.filter(|h| {\n","                eprintln!(\"PROBE look {} freely {freely} why {why} shift {shift:?} up {} held {:?} start {start:?} here {here:?} near {near:?}\", show(load), up.is_some(), held.as_ref().map(|h| (h.phase.clone(), h.holds.iter().map(|x| show(x.body)).collect::<Vec<_>>())), near = up.map(|u| u.far));\n                let selected = held.filter(|h| {\n"),
("                if let Err(by) = free() {\n","                let went = free();\n                eprintln!(\"PROBE try {place:?} {:?}\", went.as_ref().map_err(|b| b.map(show)));\n                if let Err(by) = went {\n"),
("            match judged {\n                Err(_) if carry.bend","            eprintln!(\"PROBE judged {place:?} {}\", match &judged { Ok(Judged::Clear) => \"clear\".to_owned(), Ok(Judged::Pending) => \"pending\".to_owned(), Ok(Judged::Failed) => \"failed\".to_owned(), Ok(Judged::Refused(v)) => format!(\"refused {}\", v.len()), Err(_) => \"err\".to_owned() });\n            match judged {\n                Err(_) if carry.bend"),
])

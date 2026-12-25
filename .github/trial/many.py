# TRIAL: the count's test with only carriers, TRIAL_CARRY of them, 5 s of rest: no edit, then a chair every ten seconds.
import os
p='crates/worldd/tests/edit_served/busy_edits.rs'; s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a[:90]); s=s.replace(a,b)
r('const CARRY: usize = 30;','const CARRY: usize = %d;'%int(os.environ['TRIAL_CARRY']))
r('const GATES: usize = 10;','const GATES: usize = 0;')
r('const WALK: usize = 10;','const WALK: usize = 0;')
# A hundred who start in one crowd: in two legs, with patience for each (and for a pick-up that takes minutes).
r('                goes(&mut soul, w, [x, z + out]);\n','''                soul.s.set_read_timeout(Some(Duration::from_secs(300))).unwrap();
                goes(&mut soul, w, [(x - 50) / 2, (z + out - 50) / 2]);
                let there = goes(&mut soul, w, [x, z + out]);
                if there.kind != 1 {
                    println!("#10384 SETUP {k} at its place: {there:?}");
                    goes(&mut soul, w, [x, z + out]);
                }
''')
r('let within = began.elapsed() < Duration::from_secs(120);','let within = began.elapsed() < Duration::from_secs(400);')
i=s.index('        for (ms, pace) in [(5_000, "about 5 s of rest"), (0, "no rest")] {')
j=s.index('\n    });\n}\n',i)
s=s[:i]+'''        rest.store(5_000, Relaxed);
        std::thread::sleep(Duration::from_secs(20));
        println!("#10384 settling: {}", ticks(w));
        let some = &chairs[..1];
        for (edits, pace) in [(false, "no edit"), (true, "a chair every 10 s")] {
            let from = Instant::now();
            let (mut placed, mut undone, mut there) = (Told::default(), Told::default(), false);
            for k in 1..=12u64 {
                if edits {
                    there = if there {
                        !undone.until_done(&mut version, |on| asks(&|n| undo(n, on)))
                    } else {
                        placed.until_done(&mut version, |on| {
                            asks(&|n| edit_batch_intent(w, author, n, on, some.to_vec()))
                        })
                    };
                }
                let due = from + Duration::from_secs(10 * k);
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
            }
            phases.lock().unwrap().push((pace, from, Instant::now()));
            println!("#10384 {pace}: {}", ticks(w));
            if edits {
                println!("#10384 EDITS put down: {placed}");
                println!("#10384 EDITS taken away: {undone}");
            }
        }'''+s[j:]
r('    let deeds = std::sync::Mutex::new(Vec::new());\n','    let deeds = std::sync::Mutex::new(Vec::new());\n    let phases = std::sync::Mutex::new(Vec::new());\n    let phases = &phases;\n')
j=s.index('\n    });\n}\n',i)
s=s[:j]+'''
    });
    // Everybody has ended what they had begun: the longest waits are in it too.
    let deeds = deeds.lock().unwrap();
    for (pace, from, to) in phases.lock().unwrap().iter() {
        many(&deeds, pace, (*from, *to));
    }
}

fn many(deeds: &[Deed], pace: &str, (from, to): (Instant, Instant)) {
    for what in ["a stool picked up", "a stool set down", "a whole round"] {
        let of: Vec<&Deed> = deeds.iter().filter(|d| d.what == what).collect();
        let took = |a: Instant, b: Instant| {
            let its = of.iter().filter(|d| d.said == "done" && (a..b).contains(&d.at));
            let mut t: Vec<f64> = its.map(|d| d.took.as_secs_f64()).collect();
            t.sort_by(f64::total_cmp);
            t
        };
        let done = |a: Instant, b: Instant| {
            let its = of.iter().filter(|d| d.said == "done");
            its.filter(|d| (a..b).contains(&(d.at + d.took))).count()
        };
        let part = |t: &[f64], p: usize| t.get((t.len() * p / 100).min(t.len().saturating_sub(1))).copied().unwrap_or(-1.0);
        let all = took(from, to);
        let asked: Vec<_> = of.iter().filter(|d| (from..to).contains(&d.at)).collect();
        let not = asked.iter().filter(|d| d.said != "done").count();
        let again: usize = asked.iter().map(|d| d.no.len()).sum();
        let minutes = (to - from).as_secs_f64() / 60.0;
        println!(
            "#10384 MANY {CARRY} {pace}, {what}, {} asked, {not} not done, {again} asked again, {:.2} s median, {:.2} s 95 of 100, {:.2} s longest, {:.0} done a minute",
            asked.len(), part(&all, 50), part(&all, 95), part(&all, 100), done(from, to) as f64 / minutes
        );
        let mut each = String::new();
        let mut a = from;
        while a + Duration::from_secs(19) < to {
            let b = a + Duration::from_secs(20);
            let t = took(a, b);
            each += &format!(" {} {:.2}/{:.2};", done(a, b), part(&t, 50), part(&t, 100));
            a = b;
        }
        println!("#10384 MANY {CARRY} {pace}, {what}, each 20 s:{each}");
    }
}
'''+s[j+len('\n    });\n}\n'):]
open(p,'w').write(s)

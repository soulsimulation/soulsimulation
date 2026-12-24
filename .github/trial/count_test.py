# TRIAL: the count, with every asking again until the Soul has the thing or it lies where it should, and an edit a second.
p='crates/worldd/tests/edit_served/busy_edits.rs'
s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a[:90]); s=s.replace(a,b)
r('''    words: String,
    took: Duration,
}
''','''    words: String,
    took: Duration,
    /// What it was refused with before that.
    no: Vec<String>,
}
''')
r('''            words: got.detail.clone(),
            took,
''','''            words: got.detail.clone(),
            took,
            no: Vec::new(),
''')
r('''        all += &format!("\\n#10384     {what}: {said:?}; done after {after}");
''','''        let mut no: BTreeMap<&str, usize> = BTreeMap::new();
        for a in deeds.iter().filter(|a| (from..to).contains(&a.at) && a.what == what) {
            a.no.iter().for_each(|n| *no.entry(n).or_default() += 1);
        }
        all += &format!("\\n#10384     {what}: {said:?}; done after {after}; refused on the way {no:?}");
''')
r('''/// The yard served, with `souls` Souls in it and its creator.
''','''/// Asks until it is done, a minute at most; not again where asking helps nothing: there is nothing in the hand to set down,
/// or somebody stands where it would lie.
fn asks_on(mut ask: impl FnMut() -> Got) -> (Instant, Got, Vec<String>) {
    let (at, mut no) = (Instant::now(), Vec::new());
    loop {
        let got = ask();
        let ended = got.kind == 1 || got.reason == "not-held" || got.reason == "edit.would-bury";
        if ended || at.elapsed() > Duration::from_secs(60) {
            return (at, got, no);
        }
        no.push(got.reason);
    }
}

/// As [`carries`], each asked for until the Soul has the stool, or it lies where it should.
fn has(
    soul: &mut Hand,
    w: &Seeded,
    stool: Id,
    [x, z]: [i64; 2],
    on: bool,
) -> Vec<(&'static str, Instant, Duration, Got, Vec<String>)> {
    let named = Value::Array(vec![Value::Bytes(b"thing".to_vec()), stool.to_value()]);
    let named = BTreeMap::from([(1, Value::Array(vec![named]))]);
    let me = body_of(w, soul.soul);
    let (at, got, no) = asks_on(|| soul.act("eden:pick_up", me, named.clone()));
    let (up, began) = (got.kind == 1, at);
    let mut all = vec![("a stool picked up", at, at.elapsed(), got, no)];
    if up {
        let at = Instant::now();
        let got = goes(soul, w, [x + i64::from(on), z + 2 * z.signum()]);
        all.push(("walked between", at, at.elapsed(), got, Vec::new()));
        let here = BTreeMap::from([(1, Value::Text(Name::new("place:here").unwrap()))]);
        let (at, got, no) = asks_on(|| soul.act("hands:set-down", stool, here.clone()));
        let (took, whole) = (at.elapsed(), began.elapsed());
        if got.kind == 1 {
            let round = Got {
                kind: 1,
                reason: String::new(),
                detail: String::new(),
                stand: None,
                left: Vec::new(),
                version: 0,
                names: BTreeMap::new(),
                entries: Vec::new(),
            };
            all.push(("a whole round", began, whole, round, Vec::new()));
        }
        all.push(("a stool set down", at, took, got, no));
    }
    all
}

/// The yard served, with `souls` Souls in it and its creator.
''')
r('''                        for (what, at, took, got) in carries(&mut soul, w, stool, [x, z], there) {
                            says(what, at, took, &got);
                        }
''','''                        for (what, at, took, got, no) in has(&mut soul, w, stool, [x, z], there) {
                            let mut deed = Deed::new(what, at, took, &got);
                            deed.no = no;
                            deeds.lock().unwrap().push(deed);
                        }
''')
r('''    given_up: usize,
    took: Vec<Duration>,
}
''','''    given_up: usize,
    took: Vec<Duration>,
    whole: Vec<Duration>,
}
''')
r('''        for n in 1..=TRIES {
            let sent = Instant::now();
''','''        let began = Instant::now();
        for n in 1..=TRIES {
            let sent = Instant::now();
''')
r('''                self.tries.push(n);
''','''                self.tries.push(n);
                self.whole.push(began.elapsed());
''')
r('''        took.sort();
        write!(
            f,
''','''        took.sort();
        let mut whole = self.whole.clone();
        whole.sort();
        write!(
            f,
''')
r('''{:?} (median), {:?} \\
             (longest)",
''','''{:?} (median), {:?} \\
             (longest); done after {:?} (median), {:?} (longest)",
''')
r('''            took.get(took.len() / 2),
            took.last()
''','''            took.get(took.len() / 2),
            took.last(),
            whole.get(whole.len() / 2),
            whole.last()
''')
r('''                println!("#10384 {pace}, {many}: {}", ticks(w));
            }
''','''                println!("#10384 {pace}, {many}: {}", ticks(w));
            }
            let some = &chairs[..1];
            let (mut placed, mut undone) = (Told::default(), Told::default());
            let (from, mut there) = (Instant::now(), false);
            for k in 0..80 {
                if k >= 60 && !there {
                    break;
                }
                let due = from + Duration::from_secs(k);
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
                there = if there {
                    !undone.until_done(&mut version, |on| asks(&|n| undo(n, on)))
                } else {
                    placed.until_done(&mut version, |on| {
                        asks(&|n| edit_batch_intent(w, author, n, on, some.to_vec()))
                    })
                };
            }
            let to = Instant::now();
            println!("#10384 {pace}, one a second put down: {placed}");
            println!("#10384 {pace}, one a second taken away: {undone}");
            let said = told(&deeds.lock().unwrap(), (from, to));
            println!("#10384 {pace}, meanwhile, in {:?}:{said}", to - from);
            println!("#10384 {pace}, one a second: {}", ticks(w));
''')
open(p,'w').write(s)

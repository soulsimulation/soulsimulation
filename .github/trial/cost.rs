
/// TRIAL, never merged: what the note of what stood through what costs, on 4,900 things 1.5 m apart, a tenth of them in
/// their neighbour, beside what the rule on overlaps costs for as many placed.
#[test]
fn i10415_trial_what_the_note_costs() {
    let all: Vec<([i64; 2], i64)> = (0..70i64)
        .flat_map(|x| (0..70i64).map(move |z| ([x * 1_500 - if x % 10 == 1 { 1_100 } else { 0 }, z * 1_500], 300)))
        .collect();
    let w = world(&all);
    for n in [1usize, 100, 1_000, 4_000] {
        let gone: Vec<Effect> = w.boxes[..n].iter().map(|id| one(*id, Change::Remove { node: *id })).collect();
        let part = part_on(&w.live, gone).expect("a part");
        let t = std::time::Instant::now();
        let stood = safety::stood(w.live.tree(), w.ground, &part);
        println!("COST removed {n}: {:?}, {} bytes", t.elapsed(), stood.size());
        let to: Vec<(Id, [i64; 2])> = w.boxes[..n].iter().zip(&all).map(|(id, (at, _))| (*id, [at[0] - 200_000, at[1]])).collect();
        let part = part_on(&w.live, moves(&w, &to)).expect("a part");
        let t = std::time::Instant::now();
        let stood = safety::stood(w.live.tree(), w.ground, &part);
        let one = t.elapsed();
        let t = std::time::Instant::now();
        let found = safety::overlaps(w.live.tree(), w.live.header(), w.ground, &part).expect("read");
        println!("COST moved {n}: note {one:?}, {} bytes; the overlap rule {:?}, {} found", stood.size(), t.elapsed(), found.len());
    }
}

/// TRIAL, never merged: what the whole check of an undo costs at worst: thousands moved, among them a row of which each
/// goes to where the one before it stands, so every look finds the next; and twenty that have to look for a spot where
/// there is none.
#[test]
fn i10415_trial_what_the_check_costs_at_worst() {
    for n in [100usize, 1_000, 4_000] {
        for (what, exact) in [("a row", true), ("no spot", false)] {
            let mut all: Vec<([i64; 2], i64)> = (0..70i64)
                .flat_map(|x| (0..70i64).map(move |z| ([x * 1_500, z * 1_500], 300)))
                .collect();
            let first = all.len();
            for k in 0..20i64 {
                match exact {
                    true => all.push(([k * 2_000 - 100_000, -40_000], 300)),
                    false => all.extend([([k * 9_000 - 100_000, -40_000], 4_000), ([k * 9_000 - 100_000, -80_000], 300)]),
                }
            }
            let w = world(&all);
            let mut to: Vec<(Id, [i64; 2])> = (0..n).map(|k| (w.boxes[k], [all[k].0[0] - 200_000, all[k].0[1]])).collect();
            for k in 0..20usize {
                match exact {
                    true if k > 0 => to.push((w.boxes[first + k], all[first + k - 1].0)),
                    true => {}
                    false => to.push((w.boxes[first + 2 * k + 1], all[first + 2 * k].0)),
                }
            }
            let ids: Vec<Id> = if exact { w.boxes[first..].to_vec() } else { Vec::new() };
            let effects = moves(&w, &to);
            let t = std::time::Instant::now();
            let s = asked_of(&w, effects, &ids, &Stood::default());
            println!("COST settle {what} among {n}: {:?}, {} beside, {} stay, {} written", t.elapsed(), s.asides.len(), s.held.places.len(), s.effects.len());
        }
    }
}

/// TRIAL, never merged: the same where a search has much to test: things that go back into a field of others close by
/// each other, with no room for them within reach.
#[test]
fn i10415_trial_what_a_dense_place_costs() {
    let mut all: Vec<([i64; 2], i64)> = (0..70i64)
        .flat_map(|x| (0..70i64).map(move |z| ([x * 350, z * 350], 160)))
        .collect();
    all.extend((0..20i64).map(|k| ([k * 2_000, -40_000], 300)));
    let w = world(&all);
    let to: Vec<(Id, [i64; 2])> = (0..20usize).map(|k| (w.boxes[4_900 + k], [8_000 + 400 * k as i64, 12_000])).collect();
    let effects = moves(&w, &to);
    let t = std::time::Instant::now();
    let s = asked_of(&w, effects, &[], &Stood::default());
    println!("COST settle in a dense place: {:?}, {} beside, {} stay", t.elapsed(), s.asides.len(), s.held.places.len());
}

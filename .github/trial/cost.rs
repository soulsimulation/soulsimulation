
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

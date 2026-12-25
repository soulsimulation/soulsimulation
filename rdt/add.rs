
/// RdT2: fifty each way on the stair as a served world has them, the ladder keeping every walk; with one who stays on
/// the stair and without.
#[test]
fn rdt_hundred_with_the_ladder() {
    for (stay, ladder) in [(true, false), (true, true), (false, true)] {
        let next = std::sync::atomic::AtomicU64::new(1);
        let work = || {
            let mut out = Vec::new();
            loop {
                let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if seed > 100 {
                    return out;
                }
                let r = swap(seed, true, stay, ladder);
                out.push((seed, 100 - r.arrived, r.ticks));
            }
        };
        let mut all: Vec<_> = std::thread::scope(|s| {
            let h: Vec<_> = (0..4).map(|_| s.spawn(work)).collect();
            h.into_iter().flat_map(|t| t.join().unwrap()).collect()
        });
        all.sort();
        let jams: Vec<_> = all.iter().filter(|a| a.1 > 5).map(|a| (a.0, a.1)).collect();
        println!("RDT Q stays {stay} ladder {ladder}: lost {} of 10000; still walking at the end of 600 s in {} seeds; over 5 lost {jams:?}",
            all.iter().map(|a| a.1).sum::<usize>(), all.iter().filter(|a| a.2 >= 12_000).count());
    }
}

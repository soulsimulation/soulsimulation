//! #8776: a carrier whose place at the crew's goal is taken by a body standing there. Two carry the beam 6 m east by
//! the front's walk; a third Soul stands where the back carrier's place will be.

use super::*;

/// Each `souls:follow` order's end on `body`, by the log: its reason and the world time it ended.
fn follow_ends(dir: &Path, body: Id) -> Vec<(i64, String)> {
    use sim::host::restart::{ORDER, ORDER_ENDED};
    let mut mine = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for e in effects(dir) {
        for ev in e.events.iter().flatten() {
            match (ev.name.as_str(), ev.fields.get(&1), ev.fields.get(&2)) {
                (n, Some(i), Some(Value::Text(v)))
                    if n == ORDER && v.as_str() == "souls:follow" && e.envelope.node == body =>
                {
                    mine.insert(format!("{i:?}"));
                }
                (n, Some(i), Some(Value::Text(r)))
                    if n == ORDER_ENDED && mine.contains(&format!("{i:?}")) =>
                {
                    out.push((e.envelope.at, r.as_str().to_owned()));
                }
                _ => {}
            }
        }
    }
    out
}

fn gap(a: Vec3, b: Vec3) -> i64 {
    (i128::from(a.x - b.x).pow(2) + i128::from(a.z - b.z).pow(2)).isqrt() as i64
}

#[tokio::test(flavor = "multi_thread")]
async fn i8776_a_carrier_whose_place_is_taken_ends_its_follow_and_takes_the_place_when_free() {
    let d = scratch("c8776");
    let facts = world(&d);
    let socket = d.join("s");
    let (dir, souls, served) = seed_and_serve(&d, &facts, (44, -18), &socket, 3);
    served.line("listening ", 180);
    let im = import_eden::load(&facts).unwrap();
    let (ground, beam) = (im.nodes["ground"], im.nodes["yard-beam-4"]);
    let lineage = im.nodes["world"].scope();
    let (url, tokens) = gateway(&socket, &souls).await;
    let mut a = Soul::connect(&url, souls[0], lineage, &tokens[0]).await;
    let mut b = Soul::connect(&url, souls[1], lineage, &tokens[1]).await;
    let mut c = Soul::connect(&url, souls[2], lineage, &tokens[2]).await;
    let entry = construction("rack_beam.json");
    let load = Load::of(&entry).unwrap();
    let [back, front] = load.places();
    let carry = gather(&mut a, &mut b, &dir, ground, beam, &entry, beam_at(), true).await;
    a.act("carry:lift", carry, BTreeMap::from([(1, beam.to_value())]))
        .await
        .expect("lifted");
    let at = Vec3::new(beam_at().x + 6 * M, 0, beam_at().z);
    let taken = spot(at, back, true);
    c.act("eden:walk", ground, point(taken))
        .await
        .expect("the third Soul stands in the back carrier's place");
    let (fb, bb, cb) = (
        body_of(&dir, souls[0]),
        body_of(&dir, souls[1]),
        body_of(&dir, souls[2]),
    );
    let walked = tokio::time::timeout(
        Duration::from_secs(60),
        a.act("eden:walk", ground, point(spot(at, front, true))),
    )
    .await;
    println!("#8776: the front's walk: {walked:?}");
    // Twenty seconds of the world on: where the back carrier is, and its follow.
    for _ in 0..20 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let now = stood(&dir);
        println!(
            "#8776: back carrier {:.0} mm from its place, {:.0} mm from the third Soul; follow ends {:?}; open follows {}",
            gap(now[&bb], taken) as f64 / 1000.0,
            gap(now[&bb], now[&cb]) as f64 / 1000.0,
            follow_ends(&dir, bb),
            open_follows(&dir)
        );
    }
    let away = tokio::time::timeout(
        Duration::from_secs(30),
        c.act("eden:walk", ground, point(Vec3::new(at.x, 0, at.z - 4 * M))),
    )
    .await;
    println!("#8776: the third Soul asked to walk away: {away:?}");
    for _ in 0..10 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let now = stood(&dir);
        println!(
            "#8776: after: back carrier {:.0} mm from its place; front {:.0} mm from its place; follow ends {:?}",
            gap(now[&bb], taken) as f64 / 1000.0,
            gap(now[&fb], spot(at, front, true)) as f64 / 1000.0,
            follow_ends(&dir, bb)
        );
    }
    let set = a.act("carry:set-down", carry, BTreeMap::new()).await;
    println!("#8776: set down: {set:?}; broke {:?}", broke(&dir));
    drop(served);
    panic!("exploratory");
}

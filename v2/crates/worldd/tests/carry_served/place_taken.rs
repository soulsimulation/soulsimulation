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

/// #8776: two carry the beam 6 m east by the front's walk; a third Soul stands where the back carrier's place will be.
/// The back carrier cannot reach its place. Its follow ends by name (`souls:no-way`) a walk's stall watch after it stops
/// making way, within 10 s of the front's arrival, and it stands where it stopped: it does not creep on (on main it
/// crept and its follow never ended). The third Soul is never moved by it, and walks away when asked. Then, with no new
/// command, the back carrier takes its place; the crew held the beam all along, and sets it down.
#[tokio::test(flavor = "multi_thread")]
async fn i8776_a_carrier_whose_place_is_taken_ends_its_follow_and_takes_the_place_when_free() {
    taken_place("c8776", 0).await;
}

/// The same with the third Soul 450 mm to the side of the back carrier's place: near enough that the carrier, who
/// keeps two bodies' width from a stranger, cannot stand there. The place is free only once that Soul is further off.
#[tokio::test(flavor = "multi_thread")]
async fn i8776_a_body_beside_a_carriers_place_keeps_it_taken_until_it_goes() {
    taken_place("c8776b", 450_000).await;
}

/// The third Soul stands `beside` µm south of the back carrier's place.
async fn taken_place(tag: &str, beside: i64) {
    let d = scratch(tag);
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
    let stand = Vec3::new(taken.x, 0, taken.z - beside);
    c.act("eden:walk", ground, point(stand))
        .await
        .expect("the third Soul stands in the back carrier's place");
    let (fb, bb, cb) = (
        body_of(&dir, souls[0]),
        body_of(&dir, souls[1]),
        body_of(&dir, souls[2]),
    );
    let stood_at = stood(&dir)[&cb];
    // How the two carriers stand to each other with the beam lifted: a straight walk keeps it (moving-group rule 3).
    let lifted = stood(&dir);
    let kept = [lifted[&bb].x - lifted[&fb].x, lifted[&bb].z - lifted[&fb].z];
    a.act("eden:walk", ground, point(spot(at, front, true)))
        .await
        .expect("the front walks to its goal");
    let t0 = Instant::now();
    let ended = loop {
        let ends = follow_ends(&dir, bb);
        if let Some(e) = ends.first() {
            break e.clone();
        }
        let now = stood(&dir);
        if t0.elapsed() >= Duration::from_secs(10) {
            let track = track_of(&dir, bb);
            let last: Vec<_> = track[track.len().saturating_sub(12)..]
                .iter()
                .map(|p| (p.x / 1000, p.z / 1000))
                .collect();
            println!(
                "#8776: the back carrier's last rows (mm): {last:?}; its place {:?}",
                (taken.x / 1000, taken.z / 1000)
            );
        }
        assert!(
            t0.elapsed() < Duration::from_secs(10),
            "the back carrier's follow has not ended 10 s after the front arrived: {:.0} mm from its place, \
             {:.0} mm from the third Soul",
            gap(now[&bb], taken) as f64 / 1000.0,
            gap(now[&bb], now[&cb]) as f64 / 1000.0,
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    };
    println!(
        "#8776: the back carrier's follow ended {:?} at {} µs, {:.1} s after the front arrived",
        ended.1,
        ended.0,
        t0.elapsed().as_secs_f64()
    );
    assert_eq!(ended.1, skills::close::NO_WAY);
    // It stands where it stopped: no creep. Three seconds on, it has not moved, nor has the third Soul.
    let then = stood(&dir);
    tokio::time::sleep(Duration::from_secs(3)).await;
    let now = stood(&dir);
    println!(
        "#8776: standing: the back carrier {:.0} mm from its place, moved {} µm in 3 s; the third Soul moved {} µm \
         since it stood",
        gap(now[&bb], taken) as f64 / 1000.0,
        gap(now[&bb], then[&bb]),
        gap(now[&cb], stood_at)
    );
    assert!(gap(now[&bb], then[&bb]) < 2_000, "the back carrier stands");
    assert_eq!(now[&cb], stood_at, "nothing moved the third Soul");
    assert_eq!(
        follow_ends(&dir, bb).len(),
        1,
        "no new follow while its place is taken"
    );
    // The third Soul walks away when asked.
    tokio::time::timeout(
        Duration::from_secs(30),
        c.act("eden:walk", ground, point(Vec3::new(at.x, 0, at.z - 4 * M))),
    )
    .await
    .expect("the walk away ends")
    .expect("the third Soul walks away");
    // Its place free, the back carrier takes it with no new command.
    let f = stood(&dir)[&fb];
    let place = Vec3::new(f.x + kept[0], 0, f.z + kept[1]);
    let off = close_to(&dir, bb, place, 60_000, 10).await;
    println!(
        "#8776: the back carrier stands {} mm from its place after the third Soul left",
        off / 1000
    );
    assert!(off <= 60_000, "took its place: {off} µm off");
    a.act("carry:set-down", carry, BTreeMap::new())
        .await
        .expect("the carry still held: set down");
    for s in [&mut a, &mut b] {
        s.act("activity:leave", carry, BTreeMap::new())
            .await
            .expect("each carrier leaves");
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    drop(served);
    assert!(
        broke(&dir).is_empty(),
        "never broken off: {:?}",
        broke(&dir)
    );
    assert_eq!(open_follows(&dir), 0, "no follow left open");
}

/// #8776: a body in the way of the load, and of neither carrier. The front walks 0.2 m and turns the crew a quarter, so
/// the back carrier swings round it; a third Soul stands by the front, inside that turn, 0.9 m from the back carrier's
/// straight way. The beam comes to it, so the crew's step is refused and the back carrier stops part way round. Its
/// follow ends by name: `souls:no-way`, or `souls:follow-lost-place` when its place has swung too far ahead. When that
/// Soul has walked away the back carrier goes on to its place and the turn is finished, with no command from anyone.
#[tokio::test(flavor = "multi_thread")]
async fn i8776_a_body_in_the_loads_way_keeps_a_carrier_waiting_until_it_goes() {
    let d = scratch("c8776s");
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
    let carry = gather(&mut a, &mut b, &dir, ground, beam, &entry, beam_at(), true).await;
    a.act("carry:lift", carry, BTreeMap::from([(1, beam.to_value())]))
        .await
        .expect("lifted");
    let (fb, bb) = (body_of(&dir, souls[0]), body_of(&dir, souls[1]));
    // Clear of the beams lying beside it, so nothing but the third Soul is in the turn.
    let [_, front] = Load::of(&entry).unwrap().places();
    let away = Vec3::new(beam_at().x + 6 * M, 0, beam_at().z);
    a.act("eden:walk", ground, point(spot(away, front, true)))
        .await
        .expect("the front walks to the open ground");
    still(&dir, &[fb, bb]).await;
    let lifted = stood(&dir);
    let span = gap(lifted[&fb], lifted[&bb]);
    let goal = Vec3::new(lifted[&fb].x + M / 5, 0, lifted[&fb].z);
    let place = Vec3::new(goal.x - span, 0, goal.z);
    c.act(
        "eden:walk",
        ground,
        point(Vec3::new(goal.x - 670_000, 0, goal.z - 670_000)),
    )
    .await
    .expect("the third Soul stands inside the turn");
    let cb = body_of(&dir, souls[2]);
    let stood_at = stood(&dir)[&cb];
    let mut turned = point(goal);
    turned.insert(3, Value::Array(vec![int(M), int(0)]));
    a.act("eden:walk", ground, turned)
        .await
        .expect("the front walks to its goal");
    let t0 = Instant::now();
    let unreached = [skills::close::NO_WAY, skills::close::LOST_PLACE];
    while !follow_ends(&dir, bb)
        .iter()
        .any(|e| unreached.contains(&e.1.as_str()))
    {
        let now = stood(&dir);
        assert!(
            t0.elapsed() < Duration::from_secs(20),
            "the back carrier's follow has not ended by name: {:?}; it stands {} mm from its place, {} mm from the \
             third Soul",
            follow_ends(&dir, bb),
            gap(now[&bb], place) / 1000,
            gap(now[&bb], stood_at) / 1000
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let ends = follow_ends(&dir, bb).len();
    println!("#8776: the load's way: {:?}", follow_ends(&dir, bb));
    let then = stood(&dir);
    // Twice the triangle's area over its base: how far the third Soul is from the back carrier's straight way.
    let (p, q) = (then[&bb], place);
    let area = i128::from(q.x - p.x) * i128::from(stood_at.z - p.z)
        - i128::from(q.z - p.z) * i128::from(stood_at.x - p.x);
    let beside = (area.abs() / i128::from(gap(p, q).max(1))) as i64;
    println!(
        "#8776: the load's way: {:.1} s after the front arrived the back carrier stands {} mm from its place; the \
         third Soul is {} mm beside its straight way and {} mm from it",
        t0.elapsed().as_secs_f64(),
        gap(p, q) / 1000,
        beside / 1000,
        gap(p, stood_at) / 1000
    );
    assert!(gap(p, q) > 500_000, "stopped short of its place");
    assert!(
        beside > 650_000 && gap(p, stood_at) > 650_000,
        "the third Soul is in the load's way only"
    );
    tokio::time::sleep(Duration::from_secs(3)).await;
    let now = stood(&dir);
    assert!(gap(now[&bb], then[&bb]) < 2_000, "the back carrier stands");
    assert_eq!(now[&cb], stood_at, "nothing moved the third Soul");
    assert_eq!(follow_ends(&dir, bb).len(), ends, "no new follow meanwhile");
    c.act(
        "eden:walk",
        ground,
        point(Vec3::new(goal.x - 4 * M, 0, goal.z - 4 * M)),
    )
    .await
    .expect("the third Soul walks away");
    let f = stood(&dir)[&fb];
    let off = close_to(&dir, bb, Vec3::new(f.x - span, 0, f.z), 80_000, 15).await;
    println!(
        "#8776: the load's way: the back carrier stands {} mm from its place after the third Soul left",
        off / 1000
    );
    assert!(off <= 80_000, "took its place: {off} µm off");
    a.act("carry:set-down", carry, BTreeMap::new())
        .await
        .expect("the carry still held: set down");
    for s in [&mut a, &mut b] {
        s.act("activity:leave", carry, BTreeMap::new())
            .await
            .expect("each carrier leaves");
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    drop(served);
    assert!(
        broke(&dir).is_empty(),
        "never broken off: {:?}",
        broke(&dir)
    );
    assert_eq!(open_follows(&dir), 0, "no follow left open");
}

/// Two who hold the beam on open ground, and whoever else is there.
struct Open {
    dir: PathBuf,
    served: Served,
    souls: Vec<Soul>,
    ground: Id,
    carry: Id,
    /// The bodies: its front, its back, then the others.
    bodies: Vec<Id>,
}

/// `n` Souls, the first two with the beam lifted and carried clear of the others lying there.
async fn on_open_ground(tag: &str, n: u64) -> Open {
    let d = scratch(tag);
    let facts = world(&d);
    let socket = d.join("s");
    let (dir, ids, served) = seed_and_serve(&d, &facts, (44, -18), &socket, n);
    served.line("listening ", 180);
    let im = import_eden::load(&facts).unwrap();
    let (ground, beam) = (im.nodes["ground"], im.nodes["yard-beam-4"]);
    let lineage = im.nodes["world"].scope();
    let (url, tokens) = gateway(&socket, &ids).await;
    let mut souls = Vec::new();
    for (id, token) in ids.iter().zip(&tokens) {
        souls.push(Soul::connect(&url, *id, lineage, token).await);
    }
    let entry = construction("rack_beam.json");
    let [a, b, ..] = souls.as_mut_slice() else {
        unreachable!("two carry")
    };
    let carry = gather(a, b, &dir, ground, beam, &entry, beam_at(), true).await;
    a.act("carry:lift", carry, BTreeMap::from([(1, beam.to_value())]))
        .await
        .expect("lifted");
    let bodies: Vec<Id> = ids.iter().map(|s| body_of(&dir, *s)).collect();
    let [_, front] = Load::of(&entry).unwrap().places();
    let away = Vec3::new(beam_at().x + 6 * M, 0, beam_at().z);
    a.act("eden:walk", ground, point(spot(away, front, true)))
        .await
        .expect("the front walks to the open ground");
    still(&dir, &bodies[..2]).await;
    Open {
        dir,
        served,
        souls,
        ground,
        carry,
        bodies,
    }
}

impl Open {
    /// Where the front and the back stand.
    fn ends(&self) -> [Vec3; 2] {
        let at = stood(&self.dir);
        [at[&self.bodies[0]], at[&self.bodies[1]]]
    }

    /// Its front sets out `far` µm along x, to be headed along x there.
    async fn sets_out(&mut self, far: i64) {
        let [front, _] = self.ends();
        let mut turned = point(Vec3::new(front.x + far, 0, front.z));
        turned.insert(3, Value::Array(vec![int(M), int(0)]));
        self.souls[0].send("eden:walk", self.ground, turned).await;
    }

    /// Both stand. The load has turned from `first` about as far as the front has gone of its `far` µm, and no further.
    async fn turned_as_far_as_it_went(&self, first: [Vec3; 2], far: i64) {
        still(&self.dir, &self.bodies[..2]).await;
        let last = self.ends();
        let headed =
            |[f, b]: [Vec3; 2]| ((f.z - b.z) as f64).atan2((f.x - b.x) as f64).to_degrees();
        let by = |to: f64| ((to - headed(first) + 540.0).rem_euclid(360.0) - 180.0).abs();
        let share = gap(last[0], first[0]) as f64 / far as f64;
        let (whole, did) = (by(0.0), by(headed(last)));
        println!(
            "#11678: stopped after {share:.2} of its way, turned {did:.0} of {whole:.0} degrees"
        );
        assert!(
            whole > 60.0 && share < 0.8,
            "SETUP: a turn, and a stop on the way"
        );
        assert!(
            did < whole * share + 12.0,
            "turned {did} of {whole} degrees"
        );
    }

    /// The crew sets its load down and leaves; its carry never broke off.
    async fn sets_down(mut self) {
        self.souls[0]
            .act("carry:set-down", self.carry, BTreeMap::new())
            .await
            .expect("the carry still held: set down");
        for s in &mut self.souls[..2] {
            s.act("activity:leave", self.carry, BTreeMap::new())
                .await
                .expect("each carrier leaves");
        }
        drop(self.served);
        assert!(broke(&self.dir).is_empty(), "{:?}", broke(&self.dir));
    }
}

/// #11678: the front of a crew that turns as it walks is stopped by its own Soul part of the way there. The load stays headed
/// as it is then. Before, the back carrier went on round the front where that one stood, through the whole turn of the walk,
/// a way that nobody had looked at.
#[tokio::test(flavor = "multi_thread")]
async fn i11678_a_walk_stopped_on_its_way_turns_the_load_no_further() {
    let mut o = on_open_ground("c11678", 2).await;
    let (first, far) = (o.ends(), 4 * M);
    o.sets_out(far).await;
    let t0 = Instant::now();
    while gap(o.ends()[0], first[0]) < M / 2 {
        assert!(t0.elapsed() < Duration::from_secs(20), "the front walks");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let a = &mut o.souls[0];
    let walk = a.sequence;
    a.sequence += 1;
    let stop = Intent {
        actor: Actor::Soul(a.id),
        verb: Name::new("souls:cancel").unwrap(),
        target: None,
        parameters: BTreeMap::new(),
        sequence: a.sequence,
        basis: Version {
            lineage: a.lineage,
            zone: Id::new(a.lineage, 0).unwrap(),
            epoch: 1,
            sequence: 0,
        }
        .to_value(),
        expiry: answers::now() + 120_000_000,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: Some(walk),
        body: None,
        reflex: false,
    };
    put(&mut a.ws, encode(&stop.to_value()).unwrap()).await;
    a.answer().await.expect("its walk is stopped");
    o.turned_as_far_as_it_went(first, far).await;
    o.sets_down().await;
}

/// #11678: a third Soul stands where the back carrier comes by on such a walk. It stops there, and so the front does, part of
/// the way. When that Soul has gone, the back carrier takes its place as the load is headed then. Before, it was given the
/// place it would have had at the end of the walk, and went round the standing front to it.
#[tokio::test(flavor = "multi_thread")]
async fn i11678_a_back_held_up_on_the_way_takes_its_place_as_the_load_is_headed() {
    let mut o = on_open_ground("c11678b", 3).await;
    let (first, far) = (o.ends(), 4 * M);
    // Six tenths of the way on: the front so far along x, the load so far turned.
    let [front, back] = first;
    let span = gap(front, back);
    let h = [
        ((front.x - back.x) as f64) * 0.4 + span as f64 * 0.6,
        ((front.z - back.z) as f64) * 0.4,
    ];
    let long = h[0].hypot(h[1]);
    let on = |v: f64| (v * span as f64 / long) as i64;
    let taken = Vec3::new(front.x + far * 6 / 10 - on(h[0]), 0, front.z - on(h[1]));
    o.souls[2]
        .act("eden:walk", o.ground, point(taken))
        .await
        .expect("the third Soul stands where the back comes by");
    o.sets_out(far).await;
    let t0 = Instant::now();
    let unreached = [skills::close::NO_WAY, skills::close::LOST_PLACE];
    let ended = |ends: &[(i64, String)]| ends.iter().any(|e| unreached.contains(&e.1.as_str()));
    while !ended(&follow_ends(&o.dir, o.bodies[1])) {
        assert!(
            t0.elapsed() < Duration::from_secs(30),
            "the back carrier's follow has not ended by name: {:?}",
            follow_ends(&o.dir, o.bodies[1])
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    println!("#11678: {:?}", follow_ends(&o.dir, o.bodies[1]));
    still(&o.dir, &o.bodies[..2]).await;
    let away = point(Vec3::new(taken.x - 4 * M, 0, taken.z - 4 * M));
    o.souls[2]
        .act("eden:walk", o.ground, away)
        .await
        .expect("the third Soul walks away");
    tokio::time::sleep(Duration::from_secs(4)).await;
    o.turned_as_far_as_it_went(first, far).await;
    let at = o.ends();
    assert!(gap(at[0], at[1]) > span - 150_000, "it took its place");
    o.sets_down().await;
}

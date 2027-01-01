//! #11169: whoever rides in a boat gets out where there is ground beside it, not only where it was moored.

use super::*;

/// On the far bank, in line with the mooring; and how far from that bank the boat may lie at most, mm.
const BEYOND: [i64; 2] = [60_000, -100_000];
const BESIDE: i64 = 3_000;

impl Shore {
    /// The boat lies within a step of the bank at `x`, and nobody steers it.
    fn lies_by(&self, boat: Id, x: i64) -> [i64; 2] {
        let [at, _, z] = self.at(boat);
        assert!(
            (at - x).abs() < BESIDE,
            "it lies at {at}, the bank is at {x}"
        );
        let steer = self.field(boat, F_STEER);
        let steered = steer.as_ref().and_then(sim::courses::punts::Steer::read);
        assert!(steered.is_none(), "{steered:?}");
        [at, z]
    }

    /// Where `soul` stands, mm.
    fn stands_at(&self, soul: &Hand) -> [i64; 2] {
        let body = body_of(&self.w, soul.soul);
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        let p = t.node(t.handle(body).unwrap()).unwrap().place().unwrap();
        [p.position.x / 1_000, p.position.z / 1_000]
    }
}

/// Two row across. Both get out on the far bank; the boat stays there over a restart; one gets in again there and rows back
/// alone. Out on the water nobody gets out: the refusal says so and names a place to steer to, where one does.
#[test]
fn i11169_who_rows_across_gets_out_on_the_far_bank() {
    let y = seeded_for("far-shore", 2);
    let server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    let mut bo = Hand::new(&y.socket, &y.w, y.w.souls[1]);
    let boat = y.place(1, "eden:rowing_boat", MOORED);
    for (soul, form) in [(&mut ada, "eden:ride"), (&mut bo, "eden:board")] {
        let got = soul.act(form, boat, BTreeMap::new());
        assert_eq!(got.kind, 1, "{form}: {got:?}");
    }
    let got = steer(&mut ada, boat, BEYOND);
    assert_eq!(got.kind, 1, "off it goes: {got:?}");
    y.until(boat, [POND[1] - 2_000, MOORED[1]], true);
    pass(&y.w, Duration::from_secs(3));
    for soul in [&mut bo, &mut ada] {
        y.gets_off(soul, boat);
        pass(&y.w, Duration::from_secs(3));
        let [x, _] = y.stands_at(soul);
        assert!(x >= POND[1], "dry feet: {x}, the bank is at {}", POND[1]);
    }
    let left = y.lies_by(boat, POND[1]);

    // It stays where it was left, over a restart too, and is got into there.
    drop((ada, bo, server));
    let _server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    ada.sequence = 1_000;
    pass(&y.w, Duration::from_secs(2));
    assert_eq!(y.lies_by(boat, POND[1]), left);
    let got = ada.act("eden:ride", boat, BTreeMap::new());
    assert_eq!(got.kind, 1, "into it again: {got:?}");

    // Out on the water there is no ground beside it.
    let got = steer(&mut ada, boat, OUT);
    assert_eq!(got.kind, 1, "off it goes: {got:?}");
    y.until(boat, OUT, true);
    pass(&y.w, Duration::from_secs(3));
    ada.send_to("eden:rise", None, BTreeMap::new());
    let got = socket_end(&mut ada.s);
    assert_eq!(got.reason, "boarding-frame-away", "{got:?}");
    assert!(
        got.detail.contains("nobody can step ashore here"),
        "{got:?}"
    );
    let told = got.detail.split_once("steer it to (").expect("a place").1;
    let told: Vec<i64> = (told.split_once(')').unwrap().0.split(", "))
        .map(|v| (v.parse::<f64>().unwrap() * 1_000.0) as i64)
        .collect();
    let told = [told[0], told[1]];
    let got = steer(&mut ada, boat, told);
    assert_eq!(got.kind, 1, "where it was told: {got:?}");
    y.until(boat, told, true);
    pass(&y.w, Duration::from_secs(3));
    y.gets_off(&mut ada, boat);
}

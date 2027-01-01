//! #11342: an edit that leaves something nobody can get to any more goes through, and says so: what it shuts off, what it
//! changes nearest to it, and what to do next. A check of it says the same before anything is written. Until then neither
//! said a word, and the thing was found shut by whoever asked for it.
use super::k18d::place;
use super::undo_places::{Seats, pond};
use super::*;
use replica::world_model::show;

impl Seats {
    /// `ops` checked and then sent: both take them, in the same words, which are given with the new things' ids.
    pub(super) fn says(&self, what: &str, ops: &[Op]) -> (String, BTreeMap<u64, Id>) {
        let got = self.answers(what, ops, &[]);
        assert_eq!(got.kind, 1, "{what}: {got:?}");
        (got.detail, got.names)
    }

    /// What `ops` are answered, checked and sent alike, when those at `through` are said to be meant so.
    fn answers(&self, what: &str, ops: &[Op], through: &[u64]) -> Got {
        let through = through.iter().copied().collect();
        let send = |check: bool| {
            let mut link = connect_socket(&self.socket);
            let wait = Some(Duration::from_secs(60));
            link.set_read_timeout(wait).unwrap();
            let planned = served_copy(&self.w).0.version();
            let bytes =
                edit_batch_intent(&self.w, self.author.1, self.seq(), planned, ops.to_vec());
            let mut i = Intent::read(&bytes).unwrap();
            let meant = replica::edit::wire::with_through(i.parameters, &through);
            i.parameters = replica::edit::wire::with_check(meant, check);
            let bytes = encode(&i.to_value()).unwrap();
            let length = u32::try_from(bytes.len()).unwrap().to_be_bytes();
            link.write_all(&length).unwrap();
            link.write_all(&bytes).unwrap();
            socket_end(&mut link)
        };
        let checked = send(true);
        assert!(checked.names.is_empty(), "a check writes nothing");
        let sent = send(false);
        println!("#11342 {what}: {}", sent.detail);
        // A new thing the edit names by its id (#11181) has none yet in a check.
        let mut said = sent.detail.clone();
        for id in sent.names.values() {
            said = said.replace(&format!(" {},", show(*id)), ",");
        }
        let checked = (checked.kind, checked.reason, checked.detail);
        let told = (sent.kind, sent.reason.clone(), said);
        assert_eq!(checked, told, "{what}: the check says it too");
        sent
    }

    fn removes(&self, what: &str, node: Id) {
        let node = Ref::Node(node);
        let (said, _) = self.says(what, &[Op::Remove { node }]);
        assert_eq!(said, "", "{what}");
    }
}

/// The world of `text` with one more thing, `id`, of the shipped kind `eden:<kind>`, on the open ground.
fn with_thing(text: &str, id: &str, kind: &str, [x, z]: [i64; 2], solids: &str) -> String {
    let mut f = json::parse(text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    let hash = replica::encode::to_hex(&replica::ids::sha256(kind.as_bytes()));
    let kinds = format!(
        r#"{{"ref":"core-{kind}@1","hash":"{hash}","name":"eden:{kind}","form":"point","layer":"solid","door":false,
            "mesh":false,"slots":0}}"#
    );
    let thing = format!(
        r#"{{"id":"{id}","def":"core-{kind}@1","ref":"core-{kind}@1","parent":null,"pose":[{x},0,{z},0],
            "scale_ppm":1000000,"name":"{id}","entry":"eden:{kind}","solids":[{solids}]}}"#
    );
    for (key, more) in [("kinds", kinds), ("things", thing)] {
        let Some((_, json::Value::Arr(rows))) = top.iter_mut().find(|(k, _)| k == key) else {
            panic!("{key}")
        };
        rows.push(json::parse(&more).unwrap());
    }
    f.to_json()
}

/// The height of the building's upper floor, µm.
const UP: i64 = testworld::STOREY * 1_000;

fn on(node: Id) -> Support {
    Support::Surface {
        surface: node,
        height: 0,
    }
}

/// In the building's east room above, whose one door is to the corridor: a chalkboard, which its forms walk to, and a
/// chair far from the door, and the ladder to the roof. A wall set before that door, from inside, shuts off all of it.
#[test]
fn i11342_a_wall_before_a_door_says_what_is_behind_it() {
    let (text, chair) = seat_world();
    let text = with_thing(
        &text,
        "board",
        "chalkboard",
        [20_000, 25_000],
        "[0,0,310,300,0,0,863]",
    );
    let wall = "[0,0,900,100,0,0,2500]";
    let text = with_thing(&text, "wall", "white_screen", [-20_000, 25_000], wall);
    let s = Seats::of("i11342-door", &text, chair, clear_row(&text));
    let _served = s.serve();
    let up = s.im.nodes["building/floor-1"];
    let fields_of = |name: &str| {
        let h = s.im.tree.handle(s.im.nodes[name]).unwrap();
        let n = s.im.tree.node(h).unwrap();
        (n.kind().clone(), n.fields().clone())
    };
    let put = |name: u64, of: &str, [x, z]: [i64; 2]| {
        let (kind, fields) = fields_of(of);
        let at = Vec3::new(x * 1_000, UP, z * 1_000);
        place(name, kind, Ref::Node(up), at, on(up), fields)
    };
    let (said, things) = s.says(
        "a board and a chair in a room",
        &[
            put(1, "board", [6_500, 2_500]),
            put(2, chair, [6_500, 4_800]),
        ],
    );
    assert_eq!(said, "", "nothing is shut");
    let board = things[&1];
    // The door from the corridor stands at x 2.8 m, 0.55 m from the corridor's middle line.
    let (said, made) = s.says("a wall before the door", &[put(1, "wall", [2_800, 950])]);
    // The roof too: the one ladder up to it stands in that room.
    for part in [
        "it shuts off, open until now: a floor of the building ".to_owned(),
        ", the doorway of the room ".to_owned(),
        format!(", the chalkboard {} and 1 more", show(board)),
        "; nearest change: the new white screen at (2.80, 0.95) m; next: ".to_owned(),
    ] {
        assert!(said.contains(&part), "{part:?} in {said:?}");
    }
    // What is shut already is not said again, and what is opened is not shut.
    let node = Ref::Node(made[&1]);
    let at = Spot {
        slot: None,
        position: Vec3::new(2_800_000, UP, 1_000_000),
        orientation: Quat::IDENTITY,
        support: on(up),
    };
    let (said, _) = s.says("the wall a little farther in", &[Op::Move { node, at }]);
    assert_eq!(said, "", "it was shut before");
    s.removes("the wall taken away", made[&1]);
    let (said, made) = s.says("a wall beside the door", &[put(1, "wall", [4_900, 950])]);
    assert_eq!(said, "", "the way round it is open");
    s.removes("that wall taken away", made[&1]);
    // The board taken away is not shut off.
    s.removes("the board taken away", board);
}

/// A wall put right through a doorway and what is on both sides of it (#11654): refused, unless the creator says that it is
/// meant so. Then it stands there, the answer says that the doorway is shut, and with the wall where it says, nothing is.
/// Taken away and undone, it stands there again, through what it stood through.
#[test]
fn i11654_what_is_put_through_a_doorway_on_purpose_stands_and_says_where_the_way_stays_open() {
    let (text, chair) = seat_world();
    let wall = "[0,0,900,100,0,0,2500]";
    let text = with_thing(&text, "wall", "white_screen", [-20_000, 25_000], wall);
    let s = Seats::of("i11654-door", &text, chair, clear_row(&text));
    let _served = s.serve();
    let up = s.im.nodes["building/floor-1"];
    let h = s.im.tree.handle(s.im.nodes["wall"]).unwrap();
    let n = s.im.tree.node(h).unwrap();
    let (kind, fields) = (n.kind().clone(), n.fields().clone());
    let put = |[x, z]: [i64; 2]| {
        let at = Vec3::new(x * 1_000, UP, z * 1_000);
        let (kind, fields) = (kind.clone(), fields.clone());
        [place(1, kind, Ref::Node(up), at, on(up), fields)]
    };
    let there = put([2_800, 550]);
    let got = s.answers("through the doorway", &there, &[]);
    let refused = (got.kind, got.reason.as_str());
    assert_eq!(refused, (2, "edit.overlaps-thing"), "{got:?}");
    assert!(
        got.detail.contains("if meant so, say \"through\""),
        "{got:?}"
    );
    let got = s.answers("through the doorway, meant", &there, &[0]);
    assert_eq!(got.kind, 1, "{got:?}");
    assert!(got.detail.contains("the doorway of the room "), "{got:?}");
    // Taken away, and that undone.
    let made = got.names[&1];
    let stood = where_is(&s.w, made);
    s.removes("taken away", made);
    let back = s.asks(&Asked::Undo);
    assert_eq!((back.kind, back.left.len()), (1, 0), "{back:?}");
    assert_eq!(where_is(&s.w, made), stood, "as it stood");
    s.removes("and taken away again", made);
    // Where it says.
    let next = got.detail.split("; next: put it at (").nth(1);
    let spot = next.and_then(|n| n.strip_suffix(") m, or leave it"));
    let spot = spot.unwrap_or_else(|| panic!("a spot: {got:?}"));
    let mm = |v: &str| (v.parse::<f64>().expect("metres") * 1_000.0).round() as i64;
    let spot: Vec<i64> = spot.split(", ").map(mm).collect();
    assert_eq!(spot[1] * 1_000, UP, "on the same floor");
    let got = s.answers("where it says", &put([spot[0], spot[2]]), &[0]);
    assert_eq!(
        (got.kind, got.detail.as_str()),
        (1, ""),
        "{spot:?}: {got:?}"
    );
}

/// How late the judging is where edits go on, in ms: longer than asking once takes.
const SLOW: &str = "1500";

/// A world with a boat 3 m off the shore that nobody boards: others are pulled up on the shore just where one would
/// board it from, and the world has judged so.
struct ShutBoat {
    s: Seats,
    _served: Served,
    ada: Hand,
    /// Ada's body.
    a: Id,
    boat: Id,
    /// Those on the shore.
    made: BTreeMap<u64, Id>,
    /// While this file is there, nothing judged again off the clock comes back; with [`SLOW`] in it, only that late.
    /// The next edit's check waits behind it, so more than one edit needs [`SLOW`].
    held: PathBuf,
}

fn shut_boat(tag: &str) -> ShutBoat {
    let s = Seats::of(tag, &pond(), "moored", (0, 0));
    let held = s.socket.with_file_name("judging-held");
    let envs = [("WORLDD_TEST_JUDGING_HELD", held.to_str().unwrap())];
    let served = serve_env(&s.w, &s.socket, None, &envs);
    served.line("listening ", 120);
    let (mut ada, a) = s.soul(0);
    let boat = s.edit(&[s.chair([11, 0])])[&1];
    s.boards("off the shore", (&mut ada, a), boat);
    s.goes(&mut ada, [0, 0]);
    // Three along the shore and one behind them, on all the ground one could board it from.
    let ashore = [[7_600, 0], [7_600, -4_300], [7_600, 4_300], [6_750, 0]];
    let pulled_up: Vec<Op> = (1u64..)
        .zip(ashore)
        .map(|(n, [x, z])| {
            let mut one = s.chair([0, 0]);
            let Op::Place { name, at, .. } = &mut one else {
                panic!("a place")
            };
            *name = n;
            (at.position.x, at.position.z) = (x * 1_000, z * 1_000);
            one
        })
        .collect();
    let (said, made) = s.says("boats pulled up before it", &pulled_up);
    for part in [
        format!("the canoe {}", show(boat)),
        "; nearest change: the new canoe at (7.60, 0.00) m".to_owned(),
        "; next: ".to_owned(),
    ] {
        assert!(said.contains(&part), "{part:?} in {said:?}");
    }
    // Which places nobody can take is judged off the clock, a moment after the edit's answer: a ride asked for before
    // is walked to and ends with no way there.
    let asked = (0..40).map(|_| {
        let got = ada.act("eden:ride", boat, BTreeMap::new());
        assert_eq!(got.kind, 2, "nobody boards it: {got:?}");
        got
    });
    let mut asked = asked.skip_while(|got| {
        let early = [sim::slots::PLACE_JUDGING, "souls:no-way"].contains(&got.reason.as_str());
        early
            .then(|| pass(&s.w, Duration::from_millis(250)))
            .is_some()
    });
    let got = asked.next().expect("judged");
    assert_eq!(got.reason, sim::moves::NO_PLACE_TO_STAND, "{got:?}");
    ShutBoat {
        s,
        _served: served,
        ada,
        a,
        boat,
        made,
        held,
    }
}

impl ShutBoat {
    fn frees_the_shore(&self) {
        let free = self.made.values().map(|&id| Op::Remove {
            node: Ref::Node(id),
        });
        let (said, _) = (self.s).says("the shore is free again", &free.collect::<Vec<_>>());
        assert_eq!(said, "", "nothing is shut");
    }

    fn paints_another(&self) {
        let whole = Value::Text(Name::new(replica::tint::WHOLE).unwrap());
        let paint = Op::Set {
            node: Ref::Node(self.made[&1]),
            field: replica::tint::F_TINT,
            to: Value::Array(vec![Value::Array(vec![whole, Value::Uint(0xff_0000)])]),
        };
        self.s.edit(&[paint]);
    }

    /// Waits until what every edit before is judged again by is back: an edit's check comes after it, and one refused
    /// has nothing judged itself.
    fn all_is_judged(&self) {
        let got = (self.s).answers("one where the boat lies", &[self.s.chair([11, 0])], &[]);
        assert_eq!(got.kind, 2, "{got:?}");
    }

    /// Why a ride on the boat asked for now is refused, if it is.
    fn refused(&mut self) -> Option<String> {
        let got = self.ada.act("eden:ride", self.boat, BTreeMap::new());
        println!("#12300 asked for: {} {}", got.reason, got.detail);
        (got.kind != 1).then_some(got.reason)
    }

    /// She is told to ask again until it is judged, never refused on what was so before, and then boards.
    fn boards_once_judged(&mut self) {
        let judged = (0..40).any(|_| {
            let Some(why) = self.refused() else {
                return true;
            };
            assert_eq!(why, sim::slots::PLACE_JUDGING);
            pass(&self.s.w, Duration::from_millis(250));
            false
        });
        assert!(judged, "boarded once it is judged");
    }
}

/// Not only what stands in rooms: a boat lies 3 m off the shore, boarded from there. Others pulled up on the shore just
/// where one would board it leave no ground to.
#[test]
fn i11342_a_boat_on_the_landing_says_which_one_nobody_boards() {
    let mut shut = shut_boat("i11342-boat");
    shut.frees_the_shore();
    shut.boards_once_judged();
    shut.s.rises(&mut shut.ada);
    pass(&shut.s.w, Duration::from_secs(4));
    shut.s
        .boards("off the shore again", (&mut shut.ada, shut.a), shut.boat);
}

/// #12300: what an edit's own cut may let somebody board is not refused on its old listing while it is judged, whatever
/// was edited before it: here the edit before cut no ground.
#[test]
fn i12300_a_boat_whose_shore_was_just_freed_is_asked_for_again() {
    let mut shut = shut_boat("i12300-freed");
    shut.paints_another();
    shut.all_is_judged();
    std::fs::write(&shut.held, "").unwrap();
    shut.frees_the_shore();
    assert_eq!(shut.refused().as_deref(), Some(sim::slots::PLACE_JUDGING));
    std::fs::remove_file(&shut.held).unwrap();
    shut.boards_once_judged();
}

/// #12300: an edit that cut no ground, or cut it elsewhere, leaves the boat's answer as it is: nobody is told to ask
/// again for as long as somebody goes on editing there.
#[test]
fn i12300_edits_elsewhere_keep_nobody_from_a_boat_s_answer() {
    let mut shut = shut_boat("i12300-elsewhere");
    std::fs::write(&shut.held, SLOW).unwrap();
    shut.paints_another();
    let why = shut.refused();
    assert_eq!(
        why.as_deref(),
        Some(sim::moves::NO_PLACE_TO_STAND),
        "one is painted"
    );
    for z in [-24, -16] {
        shut.s.edit(&[shut.s.chair([-24, z])]);
        let why = shut.refused();
        assert_eq!(
            why.as_deref(),
            Some(sim::moves::NO_PLACE_TO_STAND),
            "one is put far away"
        );
    }
}

/// #12300: "ask again" ends with the judging of the edit that may have changed the boat's answer, not with that of the
/// edits after it. The next one, far away, is checked once that is back, and its own judging is still out as she asks.
#[test]
fn i12300_a_boat_has_its_answer_again_while_edits_go_on_elsewhere() {
    let mut shut = shut_boat("i12300-goes-on");
    shut.all_is_judged();
    std::fs::write(&shut.held, "").unwrap();
    shut.s.edit(&[shut.s.chair([5, 5])]);
    let why = shut.refused();
    assert_eq!(why.as_deref(), Some(sim::slots::PLACE_JUDGING), "beside it");
    std::fs::write(&shut.held, SLOW).unwrap();
    shut.s.edit(&[shut.s.chair([-24, -24])]);
    let why = shut.refused();
    assert_eq!(
        why.as_deref(),
        Some(sim::moves::NO_PLACE_TO_STAND),
        "far away"
    );
}

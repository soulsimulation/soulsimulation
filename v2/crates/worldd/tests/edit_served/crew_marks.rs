//! A crew's step at a private thing gets the same answer as one Soul's, before anything moves; what a crew itself holds
//! it can always set down, whoever's the place is.
use super::*;
use replica::who_may::{F_ACCESS, F_OWNER};

/// A world of `facts`, its creator's edits sent on the socket.
struct Marked {
    y: Yard,
    author: (Id, Actor),
    socket: PathBuf,
}

impl Marked {
    fn serve(d: &Path, facts: &str, souls: u64, slots: BTreeMap<String, u64>) -> Marked {
        let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
        let at = ((x - 4_000) / 1000, (z - 5_000) / 1000);
        let w = seed_entries(d, facts, souls, at, Some(&d.join("entries")));
        let author = creator(0xe3);
        static_creator(&w, author.0);
        let socket = d.join("s");
        let server = serve_clocked(&w, &socket);
        server.line("listening ", 120);
        let nodes = served_nodes(d, facts);
        let hands = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
        let y = Yard {
            w,
            _s: server,
            hands,
            slots,
            nodes,
            x,
            z,
        };
        Marked { y, author, socket }
    }

    /// The creator marks `node` as Soul `owner`'s, private (2) or public (1).
    fn mark(&self, node: Id, owner: usize, access: u64) {
        let marks = [
            (F_OWNER, self.y.w.souls[owner].to_value()),
            (F_ACCESS, Value::Uint(access)),
        ];
        let ops = marks.map(|(field, to)| Op::Set {
            node: Ref::Node(node),
            field,
            to,
        });
        super::super::member_wait::edit_more(&self.y.w, &self.socket, self.author, &ops);
    }

    /// Soul `who`'s step `verb` of crew `crew` is refused as Soul `owner`'s `thing`; with `held` the words say that it can
    /// be set down here, and the crew holds it still.
    fn refused(
        &mut self,
        (who, verb, crew): (usize, &str, Id),
        with: BTreeMap<u64, Value>,
        (thing, owner): (Id, usize),
        held: Option<Id>,
    ) {
        let got = self.y.act(who, verb, crew, with, verb);
        assert_eq!(
            (got.kind, got.reason.as_str()),
            (2, "object.private"),
            "{got:?}"
        );
        let show = replica::world_model::show;
        let next = match (held, verb) {
            (Some(_), _) => {
                "set your part down here (`carry:set-down`); its owner can join once it is down"
            }
            (None, "carry:lift" | "part:take") => {
                "its owner joins this crew, in the place of one of you if its grips are taken"
            }
            _ => "its owner joins this crew",
        };
        let says = format!(
            "who may: {}: it is Soul {}'s and private; next: {next}",
            show(thing),
            show(self.y.w.souls[owner])
        );
        assert_eq!(got.detail, says, "{verb}");
        if let Some(held) = held {
            assert_eq!(
                where_is(&self.y.w, held).0,
                Some(crew),
                "{verb}: held still"
            );
        }
    }
}

/// At a private site: a part, a goal and a put there are refused before anything moves, and the crew sets down what it
/// holds. A crew that stood there before the site was private takes its part out and sets it down. With the owner in the
/// crew each step goes, whoever of the crew asks it, and no longer once the owner has left.
#[test]
fn a_crews_step_at_a_private_thing_is_answered_as_one_souls_is() {
    let d = scratch("crew-marks");
    let (facts, slots) = deck_world(&d);
    let mut m = Marked::serve(&d, &facts, 6, slots);
    let [bay, one, two] = ["deck-bay", "deck-frame-1", "deck-frame-2"].map(|n| m.y.id(n));
    let ground = m.y.w.ground;
    m.y.walk(
        &[
            (1, (1_060, -1_448)),
            (2, (-1_060, -1_448)),
            (3, (1_060, 1_448)),
            (4, (-1_060, 1_448)),
        ],
        "beside the frames",
    );
    let first = m.y.crew(1, &[2]);
    m.y.ok(1, "part:take", first, Yard::part(one), "taken");
    let into = m.y.slot_in("upright_a", &[]);
    m.y.ok(
        1,
        "part:put",
        first,
        into,
        "in the site while it is anyone's",
    );
    m.mark(bay, 5, 2);
    m.mark(two, 5, 2);
    // The way out for who stands there already.
    m.y.ok(1, "part:unseat", first, Yard::part(one), "taken out");
    if where_is(&m.y.w, one).0 == Some(first) {
        m.y.ok(1, "carry:set-down", first, BTreeMap::new(), "set down");
    }
    assert_eq!(where_is(&m.y.w, one).0, Some(ground), "on the ground");
    // A part of the owner's, then one that is anyone's for the owner's site.
    let crew = m.y.crew(3, &[4]);
    m.refused((3, "part:take", crew), Yard::part(two), (two, 5), None);
    m.mark(two, 5, 1);
    m.y.ok(3, "part:take", crew, Yard::part(two), "taken");
    let into = m.y.slot_in("upright_b", &[]);
    for verb in ["carry:goal", "part:put"] {
        m.refused((3, verb, crew), into.clone(), (bay, 5), Some(two));
    }
    m.y.ok(3, "carry:set-down", crew, BTreeMap::new(), "set down");
    assert_eq!(where_is(&m.y.w, two).0, Some(ground), "on the ground");
    m.y.leave(4, crew);
    m.y.leave(3, crew);
    // The owner in the crew.
    m.y.walk(&[(4, (-4_000, 1_448))], "out of the way");
    m.y.walk(&[(5, (-1_060, 1_448))], "the owner beside the frame");
    let crew = m.y.crew(3, &[5]);
    m.y.ok(
        3,
        "part:take",
        crew,
        Yard::part(two),
        "taken with the owner",
    );
    m.y.ok(3, "part:put", crew, into, "put with the owner");
    assert_eq!(where_is(&m.y.w, two).0, Some(bay), "in the owner's site");
    m.y.leave(5, crew);
    let goal = m.y.slot_in("upright_a", &[]);
    m.refused((3, "carry:goal", crew), goal, (bay, 5), None);
}

/// A part of the owner's, taken by two while the owner is in their crew, apart from the part, and put into a site that is
/// anyone's: once the owner has left, the two take it out and set it down, and don't put it in again.
#[test]
fn a_part_whose_owner_has_left_the_crew_is_set_down_not_put_in() {
    let d = scratch("crew-left");
    let (facts, slots) = deck_world(&d);
    let mut m = Marked::serve(&d, &facts, 4, slots);
    let frame = m.y.id("deck-frame-1");
    m.y.walk(
        &[
            (1, (1_060, -1_448)),
            (2, (-1_060, -1_448)),
            (3, (0, -3_000)),
        ],
        "beside the frame",
    );
    m.mark(frame, 3, 2);
    let crew = m.y.crew(1, &[2]);
    m.refused(
        (1, "part:take", crew),
        Yard::part(frame),
        (frame, 3),
        None,
    );
    let stay = Value::Text(Name::new("mars:stay").unwrap());
    let stay = BTreeMap::from([(1, stay)]);
    m.y.ok(3, "activity:join", crew, stay, "the owner joins apart");
    m.y.ok(1, "part:take", crew, Yard::part(frame), "taken");
    let into = m.y.slot_in("upright_a", &[]);
    m.y.ok(1, "part:put", crew, into.clone(), "in the site");
    m.y.leave(3, crew);
    m.y.ok(1, "part:unseat", crew, Yard::part(frame), "taken out");
    m.refused((1, "part:put", crew), into, (frame, 3), Some(frame));
    m.y.ok(1, "carry:set-down", crew, BTreeMap::new(), "set down");
    assert_eq!(
        where_is(&m.y.w, frame).0,
        Some(m.y.w.ground),
        "on the ground"
    );
}

/// Crates on a pallet, which are part of nothing: private, they are not lifted by others; anyone's, they are, and are set
/// down where the crew stands though the ground has become somebody's alone.
#[test]
fn a_crew_sets_its_load_down_on_private_ground() {
    let d = scratch("crew-pallet");
    let facts = testworld::generate(1, 0).unwrap().text;
    let _ = super::super::shade::shade_world(&d, false);
    let mut m = Marked::serve(&d, &facts, 3, BTreeMap::new());
    let ((_, rules), x, z) = (served_copy(&m.y.w), m.y.x, m.y.z);
    let kind = "mars:pallet_crates";
    let op = on_ground(&m.y.w, &rules, kind, ((x - 4_000) * 1000, z * 1000));
    let load = super::super::member_bay::place(&m.y.w, &m.socket, m.author, &[op])[&1];
    let entry = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/kinds/construction/pallet_crates.json");
    let entry = json::parse(&std::fs::read_to_string(entry).unwrap()).unwrap();
    let [a, b] = sim::activity::carry::Load::of(&entry).unwrap().places();
    let ends = [a, b].map(|p| (-4_000, p / 1000));
    m.y.walk(&[(0, ends[0]), (1, ends[1])], "at the ends");
    let crew = m.y.crew(0, &[1]);
    m.mark(load, 2, 2);
    m.refused((0, "carry:lift", crew), Yard::part(load), (load, 2), None);
    m.mark(load, 2, 1);
    m.y.ok(0, "carry:lift", crew, Yard::part(load), "lifted");
    pass(&m.y.w, Duration::from_secs(2));
    assert_eq!(where_is(&m.y.w, load).0, Some(crew), "lifted");
    let ground = m.y.w.ground;
    m.mark(ground, 2, 2);
    // The words name what is marked, the ground, not the crew that stands on it. It may turn what it holds.
    m.refused(
        (0, "carry:lift", crew),
        Yard::part(load),
        (ground, 2),
        Some(load),
    );
    // (ten degrees from the way it is held, from its back to its front)
    let along = 984_808 * (ends[0].1 - ends[1].1).signum();
    let turn = Value::Array(vec![int(173_648), int(0), int(along)]);
    let turn = BTreeMap::from([(3, turn)]);
    m.y.ok(0, "carry:turn", crew, turn, "turned on private ground");
    pass(&m.y.w, Duration::from_secs(2));
    m.y.ok(0, "carry:set-down", crew, BTreeMap::new(), "set down");
    assert_eq!(where_is(&m.y.w, load).0, Some(ground), "on the ground");
    m.y.leave(0, crew);
    m.y.leave(1, crew);
}

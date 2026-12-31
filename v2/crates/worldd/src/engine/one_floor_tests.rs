use super::*;
use replica::effects::{Body, Change, ChangeRec, Envelope, Part, Rest};
use replica::schedule::course::{Course, Shape, Station};

/// #8784: a lift is made with every member on the front's floor, and never on a floor that keeps a course, or
/// stands on a node that does. Each refusal names what to do in at most [`WORDS_MOST`] bytes.
#[test]
fn a_lift_is_refused_with_members_on_several_floors_and_on_a_floor_that_moves() {
    const S: Micros = 1_000_000;
    let mut im = import_eden::load(seated_floor_tests::FACTS).unwrap();
    let (hall, low, high) = (
        im.nodes["e_hall"],
        im.nodes["e_hall/floor-0"],
        im.nodes["e_hall/floor-1"],
    );
    let crew = im.nodes["e_part"];
    assert!(one_floor(&im.tree, crew, high, Some(high)).is_ok());
    for members in [None, Some(low)] {
        let apart = one_floor(&im.tree, crew, high, members).unwrap_err();
        assert_eq!(apart.name, "carry-floors-apart");
        assert!(
            apart.detail.len() <= WORDS_MOST && apart.detail.contains("; next: walk each"),
            "{}",
            apart.detail
        );
    }
    // The building is given a course (a deck that sails): its floors move with it.
    let station = |x: i64| Station {
        at: Vec3::new(x, 0, 0),
        dwell: 10 * S,
    };
    let run = Course {
        stations: vec![station(0), station(5_000_000)],
        shape: Shape::ThereAndBack,
        speed: 1_000_000,
        t0: 0,
        within: 1_000 * S,
        going: Default::default(),
    };
    let header = Header::read(&im.log.0).expect("the import's header");
    let set = Effect {
        envelope: Envelope {
            sequence: im.tree.next(),
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: replica::world_model::Audience::Everyone,
            node: hall,
        },
        body: Body::Changes(vec![ChangeRec {
            change: Change::Set {
                node: hall,
                field: replica::schedule::F_COURSE,
                to: run.to_value(),
                by: None,
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    let part = Value::Map(BTreeMap::from([
        (1, Value::Bytes(header.hash().to_bytes())),
        (2, Value::Array(vec![set.to_value()])),
    ]));
    let part = Part::read(&replica::encode::encode(&part).unwrap()).unwrap();
    im.tree.apply(&header, &part).expect("the course is set");
    let moves = one_floor(&im.tree, crew, high, Some(high)).unwrap_err();
    assert_eq!(moves.name, "carry-floor-moves");
    assert!(
        moves.detail.len() <= WORDS_MOST
            && moves.detail.contains(&show(hall))
            && moves.detail.contains("; next: lift it where it is still"),
        "{}",
        moves.detail
    );
}

#[test]
fn words_are_cut_at_a_characters_edge() {
    assert_eq!(bounded("short".into()), "short");
    let long = bounded("é".repeat(200));
    assert!(long.len() <= WORDS_MOST && long.ends_with("..."), "{long}");
}

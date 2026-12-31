use super::*;
use replica::ids::Scope;

/// #9219: a crew whose held lift was ended and whose part cannot go down says on its build who stands where the part
/// would rest, not whose body held the lift; nothing while that landing is being judged; a crew not kept says
/// neither.
#[test]
fn a_crew_that_cannot_put_its_part_down_says_who_stands_where_it_would_rest() {
    let id = |n| Id::new(Scope([7; 16]), n).unwrap();
    let (parent, crew, under, holder) = (id(2), id(3), id(4), id(5));
    let tree = Tree::start(id(1), Name::new("souls:place").unwrap());
    let fixture = replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap();
    let rules = replica::tree::Rules {
        sizes: Default::default(),
        kinds: BTreeMap::new(),
        souls: BTreeSet::new(),
        audiences: BTreeMap::new(),
        plain: Default::default(),
        lends: Default::default(),
    };
    let header = replica::effects::Header::read(&fixture).unwrap();
    let mut e = Engine::new(header, rules, Vec::new(), Scope([8; 16]));
    e.lift_holds.insert(crew, (0, 1, Some(holder)));
    assert!(
        e.kept_lift(&tree, (parent, crew)).is_none(),
        "its lift waits"
    );
    e.kept.insert(crew, ("souls:lift-held", None));
    assert!(
        matches!(e.kept_lift(&tree, (parent, crew)), Some(None)),
        "its landing is judged"
    );
    e.waiting_said.insert(crew, BTreeSet::new());
    assert!(
        matches!(e.kept_lift(&tree,(parent,crew)),Some(Some(BuildWait::Refused(r,None))) if r.name=="member.lift-held")
    );
    e.waiting_said.insert(crew, BTreeSet::from([under]));
    let Some(Some(BuildWait::Refused(r, tested))) = e.kept_lift(&tree, (parent, crew)) else {
        panic!("it says so")
    };
    assert_eq!(tested, Some(sim::activity::Tested::Body(under)));
    assert_eq!(
        r.detail,
        "07:3 still holds 07:3: set down here, it would come to rest on 07:4 or shut 07:4 in. Next, 07:4 moves away."
    );
}

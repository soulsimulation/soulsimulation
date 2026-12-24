//! A build at a private site: the owner's being in it is their yes, for everybody in it, for as long as they are in it
//! and for the site alone. What a crew carries when it may not go on is set down, the build says why, and it goes on by
//! itself with what it still may do.
use super::member_part::{join, lifted, phase, prepared, until};
use super::*;
use replica::who_may::{F_ACCESS, F_OWNER};
use replica::world_model::show;
use worldd::assembly::in_slot;

/// What a build says at a site shut to it.
const SHUT: &str = "the site is private, and its owner is not in this build; next: its owner joins this build, or opens the site";

/// A bay whose next place is free for one part, which lies `dx` mm from it, and the creator's edits.
struct Site {
    y: Yard,
    site: Id,
    stock: Id,
    socket: PathBuf,
}

impl Site {
    /// With `workers` Souls and one more.
    fn new(tag: &str, dx: i64, workers: usize) -> Site {
        let (y, site, stock, _) = prepared(tag, "j1", dx, J1_Z, workers, None, false);
        let socket = y.w.dir.with_file_name("s");
        Site {
            y,
            site,
            stock,
            socket,
        }
    }

    fn mark(&self, node: Id, owner: Option<usize>, access: u64) {
        let owner = owner.map_or(Value::Uint(0), |i| self.y.w.souls[i].to_value());
        let ops = [(F_OWNER, owner), (F_ACCESS, Value::Uint(access))].map(|(field, to)| Op::Set {
            node: Ref::Node(node),
            field,
            to,
        });
        super::super::member_wait::edit_more(&self.y.w, &self.socket, creator(0xe3), &ops);
    }

    /// Another part like the one that lies there, at (dx, dz) mm from the bay.
    fn another(&self, dx: i64, dz: i64) -> Id {
        let like = |w: &Seeded| -> Vec<Id> {
            let (copy, _) = served_copy(w);
            let t = copy.tree();
            let on = t.children(t.handle(w.ground).unwrap()).unwrap();
            let parts = on.iter().filter_map(|h| t.node(*h));
            let parts = parts.filter(|n| n.kind().as_str().starts_with("mars:two_by_four@"));
            parts.map(|n| n.id()).collect()
        };
        let before = like(&self.y.w);
        let (_, rules) = served_copy(&self.y.w);
        let at = ((self.y.x + dx) * 1000, (self.y.z + dz) * 1000);
        let op = on_ground(&self.y.w, &rules, "mars:two_by_four", at);
        super::super::member_wait::edit_more(&self.y.w, &self.socket, creator(0xe3), &[op]);
        let mut now = like(&self.y.w);
        now.retain(|id| !before.contains(id));
        assert_eq!(now.len(), 1, "one more");
        now[0]
    }

    fn opened_by(&mut self, who: usize) -> Id {
        let kind = pinned_activity(&self.y.w, "mars:carry_activity");
        let got = self.y.hands[who].act("activity:propose", self.site, BTreeMap::from([(1, kind)]));
        assert_eq!(got.kind, 1, "{got:?}");
        created_by(&self.y.w, &got.entries, "mars:carry_activity@")
    }

    fn joins(&mut self, who: usize, build: Id) {
        self.y
            .ok(who, "activity:join", build, BTreeMap::new(), "joins");
    }

    /// Soul `who` may not join: the words name whose the site is and what lets them in.
    fn refused(&mut self, who: usize, build: Id, owner: Option<usize>) {
        let got = (self.y).act(who, "activity:join", build, BTreeMap::new(), "a join");
        let whose = owner.map_or("it is private".to_owned(), |i| {
            format!(
                "it is Soul {}'s and private; next: its owner joins this build first, or opens it",
                show(self.y.w.souls[i])
            )
        });
        assert_eq!(
            (got.kind, got.reason.as_str(), got.detail),
            (
                2,
                "object.private",
                format!("who may: {}: {whose}", show(self.site))
            )
        );
    }

    /// The last thing `build` said it waits for.
    fn waits(&self, build: Id) -> (String, String) {
        let text = |v: &Value| match v {
            Value::Bytes(b) => String::from_utf8(b.clone()).unwrap(),
            _ => panic!("{v:?}"),
        };
        let parts = logged(&self.y.w);
        let events = parts.iter().flat_map(|p| &p.effects);
        let events = events.flat_map(|e| e.events.iter().flatten());
        events
            .filter(|v| {
                v.name.as_str() == "souls:member-waiting" && v.fields[&1] == build.to_value()
            })
            .map(|v| (text(&v.fields[&2]), text(&v.fields[&3])))
            .last()
            .unwrap_or_default()
    }

    /// Who of the Souls carries the part, once it is lifted.
    fn carriers(&self) -> Vec<usize> {
        let w = &self.y.w;
        until(w, || phase(w, self.stock, "souls:lifted"));
        let crew = where_is(w, self.stock).0.unwrap();
        let (copy, _) = served_copy(w);
        let holds = worldd::engine::holds_on(copy.tree(), crew).expect("carried by a crew");
        let who = (0..w.souls.len()).filter(|i| holds.of(body_of(w, w.souls[*i])).is_some());
        who.collect()
    }

    fn lies(&self, part: Id) -> bool {
        where_is(&self.y.w, part).0 == Some(self.y.w.ground)
    }

    fn is_in(&self, part: Id) -> bool {
        in_slot(
            served_copy(&self.y.w).0.tree(),
            self.site,
            self.y.slots["j1"],
        ) == Some(part)
    }
}

/// The owner opens a build at their site. Others may join once the owner has, and the crew brings what is anybody's: not
/// the parts of its members that are private, the owner's among them. Once the owner has left nobody joins any more.
#[test]
fn others_join_a_build_at_a_private_site_while_its_owner_is_in_it() {
    let (owner, friend, late) = (0, 1, 2);
    let mut s = Site::new("site-yes", 4_700, 2);
    let theirs = [(owner, -3_000), (friend, -4_000)].map(|(whose, dz)| {
        let part = s.another(5_000, dz);
        s.mark(part, Some(whose), 2);
        part
    });
    let build = s.opened_by(owner);
    s.mark(s.site, None, 2);
    s.refused(owner, build, None);
    s.mark(s.site, Some(owner), 2);
    s.refused(friend, build, Some(owner));
    s.joins(owner, build);
    s.joins(friend, build);
    until(&s.y.w, || s.is_in(s.stock));
    pass(&s.y.w, Duration::from_secs(10));
    for part in theirs {
        assert!(s.lies(part) && lifted(&s.y.w, part) == 0, "left alone");
    }
    s.y.leave(owner, build);
    s.refused(late, build, Some(owner));
    until(&s.y.w, || s.waits(build).1 == SHUT);
    s.y.leave(friend, build);
}

/// An owner who offers a build at their own private site is in it: who was asked may accept.
#[test]
fn an_offer_of_a_private_sites_owner_is_accepted() {
    let mut s = Site::new("site-offer", 4_700, 2);
    s.mark(s.site, Some(0), 2);
    let asked = body_of(&s.y.w, s.y.w.souls[1]).to_value();
    let params = BTreeMap::from([
        (1, pinned_activity(&s.y.w, "mars:carry_activity")),
        (2, Value::Text(Name::new("mars:front").unwrap())),
        (3, Value::Array(vec![asked])),
    ]);
    let got = s.y.hands[0].act("activity:offer", s.site, params);
    assert_eq!(got.kind, 1, "{got:?}");
    let build = created_by(&s.y.w, &got.entries, "mars:carry_activity@");
    s.y.ok(1, "activity:accept", build, BTreeMap::new(), "accepts");
}

/// The site is made private while two carry a part to it. The build goes on while its owner is in it. The owner leaves:
/// the two set the part down, the build says why, nobody else joins and nothing is taken up. The owner is back: it goes
/// on, and the two who joined once were asked nothing.
#[test]
fn a_part_is_set_down_when_the_sites_owner_leaves_and_brought_when_they_are_back() {
    let mut s = Site::new("site-owner-leaves", 7_000, 3);
    let build = join(&mut s.y, s.site, &[0, 1, 2], 3);
    let hands = s.carriers();
    let owner = (0..3).find(|i| !hands.contains(i)).unwrap();
    assert_eq!(hands.len(), 2);
    let asked = |s: &Site| hands.iter().map(|&i| s.y.hands[i].sequence).collect::<Vec<_>>();
    let before = asked(&s);
    s.mark(s.site, Some(owner), 2);
    pass(&s.y.w, Duration::from_secs(1));
    assert!(!s.lies(s.stock), "the owner is in the build: carried on");
    assert!(!s.is_in(s.stock), "SETUP: still on its way");
    s.y.leave(owner, build);
    until(&s.y.w, || s.lies(s.stock));
    assert_eq!(
        s.waits(build),
        ("object.private".to_owned(), SHUT.to_owned())
    );
    s.refused(3, build, Some(owner));
    pass(&s.y.w, Duration::from_secs(15));
    assert!(s.lies(s.stock));
    assert_eq!(lifted(&s.y.w, s.stock), 1);
    assert_eq!(tree_members(&s.y.w, build), Some(2));
    assert_eq!(s.waits(build).1, SHUT);
    s.joins(owner, build);
    until(&s.y.w, || s.is_in(s.stock));
    assert_eq!(lifted(&s.y.w, s.stock), 2);
    assert_eq!(asked(&s), before);
}

/// The owner is one of the two who carry, and leaves: the part goes down first, and the other one waits.
#[test]
fn a_sites_owner_who_carries_may_leave_and_the_other_waits_for_them() {
    let mut s = Site::new("site-owner-carries", 7_000, 2);
    s.mark(s.site, Some(0), 2);
    let build = s.opened_by(0);
    s.joins(0, build);
    s.joins(1, build);
    assert_eq!(s.carriers(), [0, 1]);
    s.y.hands[0].send("activity:leave", build, BTreeMap::new());
    until(&s.y.w, || tree_members(&s.y.w, build) == Some(1));
    assert_eq!(socket_end(&mut s.y.hands[0].s).kind, 1);
    assert!(s.lies(s.stock));
    until(&s.y.w, || s.waits(build).1 == SHUT);
    pass(&s.y.w, Duration::from_secs(10));
    assert_eq!(lifted(&s.y.w, s.stock), 1);
    s.y.leave(1, build);
}

/// A part made private to somebody outside the build while it is carried is set down, and another like it is brought.
#[test]
fn a_part_made_private_on_its_way_is_set_down_and_another_like_it_is_brought() {
    let mut s = Site::new("site-part", 7_000, 2);
    let other = s.another(10_000, -3_000);
    let build = join(&mut s.y, s.site, &[0, 1], 2);
    s.carriers();
    s.mark(s.stock, Some(2), 2);
    until(&s.y.w, || s.lies(s.stock));
    until(&s.y.w, || s.is_in(other));
    assert!(s.lies(s.stock));
    assert_eq!(lifted(&s.y.w, s.stock), 1);
    let (on, words) = super::member_part::reason(&s.y.w, "object.private").unwrap();
    assert_eq!(on, build);
    unnamed(&s, &words);
}

/// With no other like it the build waits, and goes on by itself when the part is opened.
#[test]
fn a_part_made_private_on_its_way_is_brought_once_it_is_opened() {
    let mut s = Site::new("site-part-opened", 7_000, 2);
    let build = join(&mut s.y, s.site, &[0, 1], 2);
    s.carriers();
    s.mark(s.stock, Some(2), 2);
    until(&s.y.w, || s.lies(s.stock));
    pass(&s.y.w, Duration::from_secs(10));
    let (name, words) = s.waits(build);
    assert_eq!(name, "object.private");
    unnamed(&s, &words);
    assert_eq!(lifted(&s.y.w, s.stock), 1);
    s.mark(s.stock, Some(2), 1);
    until(&s.y.w, || s.is_in(s.stock));
    assert_eq!(lifted(&s.y.w, s.stock), 2);
}

/// The words say what is private and what comes next, and neither which part nor whose: everybody near may read them.
fn unnamed(s: &Site, words: &str) {
    assert!(
        words.starts_with("a part for place ") && words.contains("; next: its owner opens it"),
        "{words}"
    );
    for id in [s.stock, s.y.w.souls[2]] {
        assert!(!words.contains(&show(id)), "{words}");
    }
}

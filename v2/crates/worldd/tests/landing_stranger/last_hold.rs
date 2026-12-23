// #9360: the last carrier's hold ends once it is known where its load may land.

/// The crate is not across the pen's mouth at `mouth`: Soul 2 walks out and back in, and a start moves nobody.
fn way_stays_open(c: &mut Case, mouth: Vec3, inside: Vec3) {
    let (_, _, lies) = where_is(&c.w, c.nodes["crate"]);
    let off = distance(Vec3::new(lies.x, 0, lies.z), Vec3::new(mouth.x, 0, mouth.z));
    assert!(off > 400_000, "the crate rests in the mouth: {lies:?}");
    c.walk(2, Vec3::new(mouth.x - 2 * M, 0, mouth.z));
    c.walk(2, inside);
    let stood = c.at(2);
    restart_stranger(c);
    assert_eq!(c.at(2), stood, "a start moved the stranger");
}

/// Both carriers leave the world at the pen's mouth, the second while the first one's landing is being judged: the
/// crate is not let go across the only way out, but comes down beside it, and both leaves are answered.
#[test]
fn i9360_two_retirements_at_a_pen_mouth_leave_the_way_open() {
    for order in [[0, 1], [1, 0]] {
        let (mut c, _, at, inside) = pen("last-hold-pen");
        let mouth = Vec3::new(at.x + 4 * M, 0, at.z);
        both_retire(&mut c, order);
        comes_down(&c, "crate", 10);
        way_stays_open(&mut c, mouth, inside);
    }
}

/// Both carriers' clients are lost there: the same, and their bodies stay where they stood.
#[test]
fn i9360_two_lost_clients_at_a_pen_mouth_leave_the_way_open() {
    let (mut c, at, _) = pen_walls("last-hold-lost", &[]);
    restart_gone_soon(&mut c);
    let crew = c.crew("crate", at, &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    let stood = [c.at(0), c.at(1), c.at(2)];
    let mut socket = connect_socket(&c.socket);
    here(&c, &mut socket, true);
    here(&c, &mut socket, false);
    comes_down(&c, "crate", 15);
    all_let_go(&c, crew);
    assert_eq!([c.at(0), c.at(1), c.at(2)], stood, "nobody was moved");
    let (_, _, lies) = where_is(&c.w, c.nodes["crate"]);
    let off = distance(Vec3::new(lies.x, 0, lies.z), Vec3::new(at.x + 4 * M, 0, at.z));
    assert!(off > 400_000, "the crate rests in the mouth: {lies:?}");
}

/// Both carriers have asked to leave a crew whose load is over a standing Soul, with no clear ground near. A world killed
/// and started again still keeps both waiting. Once the Soul has walked off the load comes down, and each is answered.
#[test]
fn i9360_two_leaves_over_a_standing_soul_still_wait_after_a_restart() {
    let (mut c, crew, stood) = held_over_a_stranger("last-hold-restart", &[]);
    for hand in &mut c.hands[..2] {
        hand.send("activity:leave", crew, BTreeMap::new());
    }
    let end = Instant::now() + Duration::from_secs(20);
    let intents: Vec<Id> = loop {
        if let Some(rows) = kept_leaves(&logged(&c.w), crew).filter(|r| r.len() == 2) {
            let id = |ids: &Vec<Value>| replica::effects::read_id(&ids[0]).unwrap();
            break rows.iter().map(|(ids, _)| id(ids)).collect();
        }
        assert!(Instant::now() < end, "the leaves were never kept");
        std::thread::sleep(Duration::from_millis(100));
    };
    c.restart();
    std::thread::sleep(Duration::from_secs(4));
    let (parent, _, _) = where_is(&c.w, c.nodes["crate"]);
    assert_eq!(parent, Some(crew), "the load is held");
    assert!(!members_of(&c.w, crew).is_empty(), "the last one holds on");
    assert_eq!(c.at(2), stood, "the stranger was not moved");
    c.walk(2, Vec3::new(stood.x - 2 * M, 0, stood.z));
    all_let_go(&c, crew);
    comes_down(&c, "crate", 5);
    for intent in intents {
        assert_eq!(final_answers(&c.w, intent).len(), 1, "answered once");
    }
}

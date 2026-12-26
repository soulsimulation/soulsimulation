use super::super::Closed;
use super::*;

/// The library's entries, by kind.
fn library() -> Vec<(String, Json)> {
    let mut out = Vec::new();
    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds")];
    while let Some(folder) = folders.pop() {
        for file in std::fs::read_dir(folder).unwrap().flatten() {
            let path = file.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|x| x == "json") {
                let entry = json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
                if entry.get("format").and_then(Json::str) == Some("souls-entry/1") {
                    let kind = entry.get("kind").and_then(Json::str).unwrap().to_owned();
                    out.push((kind, entry));
                }
            }
        }
    }
    out
}

fn of(all: &[(String, Json)], kinds: &[&str]) -> Vec<(String, Json)> {
    let is = |(k, _): &&(String, Json)| kinds.contains(&k.as_str());
    let mut out: Vec<_> = all.iter().filter(is).cloned().collect();
    assert_eq!(out.len(), kinds.len(), "{kinds:?}");
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// What `closed` keeps from view, and from whom.
fn text(closed: &Closed) -> String {
    format!("{:?} {:?}", closed.kinds, closed.kept)
}

fn names(stand: &[(String, Json)]) -> Vec<&str> {
    stand.iter().map(|(k, _)| k.as_str()).collect()
}

/// A world's folder, and the kinds of it: some of the library, and four that no entry was ever written of.
struct World {
    dir: std::path::PathBuf,
    entries: Vec<(String, Json)>,
    kinds: Vec<(String, Option<String>)>,
    places: BTreeSet<String>,
}

const KINDS: [&str; 5] = [
    "eden:card_hand",
    "eden:chest",
    "eden:coffee_mug",
    "eden:cottage",
    "eden:fridge",
];

impl World {
    fn new(tag: &str) -> World {
        let dir = std::env::temp_dir().join(format!("shown-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let owned = |(k, o): (&str, &str)| (format!("{k}@1220ab"), Some(o.to_owned()));
        let mut kinds: Vec<_> = KINDS.iter().map(|k| owned((k, "thing"))).collect();
        kinds.extend(
            [
                ("eden:room", "place"),
                ("eden:garden_bed", "thing"),
                ("eden:easel", "thing"),
                ("eden:lecture_activity", "activity"),
            ]
            .map(owned),
        );
        let places = ["eden:room", "eden:cottage", "eden:garden_bed"];
        World {
            dir,
            entries: of(&library(), &KINDS),
            kinds,
            places: places.map(str::to_owned).into(),
        }
    }

    /// A start with every entry but those of `gone`.
    fn start(&self, gone: &[&str], lost: Lost) -> Vec<(String, Json)> {
        self.start_with(gone, lost, &[])
    }

    /// [`World::start`], the entries of the kinds of `stood` put back.
    fn start_with(
        &self,
        gone: &[&str],
        lost: Lost,
        stood: &[(String, Json)],
    ) -> Vec<(String, Json)> {
        let there = |(k, _): &&(String, Json)| !gone.contains(&k.as_str());
        let entries: Vec<_> = self.entries.iter().filter(there).cloned().collect();
        let read = Read {
            entries: &entries,
            kinds: &self.kinds,
            lost: &lost,
            stood,
            places: &self.places,
        };
        take(&self.dir, &read)
    }

    fn kept(&self) -> Rules {
        parse(&std::fs::read_to_string(self.dir.join(ENTRIES_SHOWN)).unwrap()).unwrap()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn files(names: &[&str]) -> Lost {
    Lost::Files(names.iter().map(|n| (*n).to_owned()).collect())
}

/// The rule kept of each of the library's entries says what the entry says.
#[test]
fn a_kept_rule_hides_what_its_entry_hides() {
    let all = library();
    let mut keeping = 0;
    for (kind, entry) in &all {
        let by_entry = Closed::with(&[(kind.clone(), entry.clone())], &[]);
        let by_rule = Closed::with(&[], &[(plain(kind).to_owned(), rule(entry))]);
        assert_eq!(text(&by_rule), text(&by_entry), "{kind}");
        let none = text(&by_entry) == text(&Closed::default());
        assert_eq!(rule(entry) == nothing(), none, "{kind}");
        keeping += usize::from(!none);
    }
    assert!(keeping > 8, "{keeping} of {}", all.len());
}

/// A start whose every file read goes by its entries alone, whichever kinds of the world have none, and so does the
/// next one.
#[test]
fn a_whole_set_is_all_a_start_goes_by() {
    let w = World::new("whole");
    for _ in 0..2 {
        let stand = w.start(&[], Lost::Nothing);
        assert!(stand.is_empty(), "{:?}", names(&stand));
    }
    let kept = w.kept();
    for k in [
        "eden:room",
        "eden:garden_bed",
        "eden:easel",
        "eden:coffee_mug",
    ] {
        assert_eq!(kept[k], nothing(), "{k}");
    }
    assert!(!kept.contains_key("eden:lecture_activity"));
}

/// With the rules kept, a world without some of its entries, or all, hides what it hid, start after start.
#[test]
fn what_was_hidden_stays_hidden() {
    let mut w = World::new("kept");
    w.start(&[], Lost::Nothing);
    let (before, whole) = (w.kept(), text(&Closed::with(&w.entries, &[])));
    let chest = ["eden:chest"];
    let cases = [
        (&chest[..], files(&["eden.chest.json"])),
        // The file is gone, and nothing else says so.
        (&chest[..], Lost::Nothing),
        (&chest[..], files(&["chest"])),
        (&KINDS[..], Lost::Set),
    ];
    for (gone, lost) in cases {
        for _ in 0..2 {
            let stand = w.start(gone, lost.clone());
            let there = |(k, _): &&(String, Json)| !gone.contains(&k.as_str());
            let entries: Vec<_> = w.entries.iter().filter(there).cloned().collect();
            let now = text(&Closed::with(&entries, &stand));
            assert_eq!(now, whole, "{gone:?}, {lost:?}");
            assert_eq!(w.kept(), before, "{gone:?}, {lost:?}");
        }
    }
    // An entry that is there again says what holds from then on.
    for (k, entry) in &mut w.entries {
        if k == "eden:chest" {
            *entry = Json::object([("kind", Json::s(k))]);
        }
    }
    assert!(w.start(&[], Lost::Nothing).is_empty());
    assert_eq!(w.kept()["eden:chest"], nothing());
}

/// With no rule kept: what was lost is its creator's to see, by the names of the files where they say it; what has a
/// floor or a room keeps what is in it in view.
#[test]
fn without_a_kept_rule_the_careful_one_stands_for_what_was_lost() {
    let hides = |stand: &[(String, Json)], k: &str| {
        let rule = stand.iter().find(|(s, _)| s == k).map(|(_, r)| r);
        rule.map(|r| (Closed::closes(r), replica::unnamed::kept_fields(r).len()))
    };
    let all = ENTRY_FIELDS.count();
    let (chest, lost) = (["eden:chest"], files(&["eden.chest.json"]));
    let w = World::new("one");
    // So until the entry is there.
    for lost in [lost.clone(), lost, Lost::Nothing] {
        let stand = w.start(&chest, lost);
        assert_eq!(names(&stand), chest);
        assert_eq!(hides(&stand, "eden:chest"), Some((true, all)));
        assert_eq!(w.kept()["eden:chest"], careful_rule(false));
    }
    assert!(w.start(&[], Lost::Nothing).is_empty());
    assert_eq!(w.kept()["eden:chest"], rule(&w.entries[1].1));

    let w = World::new("house");
    let stand = w.start(&["eden:cottage"], files(&["eden.cottage.json"]));
    assert_eq!(names(&stand), ["eden:cottage"]);
    assert_eq!(hides(&stand, "eden:cottage"), Some((false, all)));

    let mut things: Vec<&str> = KINDS.into();
    things.extend(["eden:easel", "eden:garden_bed"]);
    things.sort_unstable();
    let unnamed = files(&["eden.chest.json", "copy.json"]);
    for (tag, lost) in [("set", Lost::Set), ("name", unnamed)] {
        let w = World::new(tag);
        let stand = w.start(&KINDS, lost.clone());
        assert_eq!(names(&stand), things);
        // Kept for the kind a file is named after, and for no other.
        let kept: Vec<String> = w.kept().into_keys().collect();
        let named = lost != Lost::Set;
        assert_eq!(kept, chest.map(str::to_owned)[..usize::from(named)]);
        for k in &things {
            let holds = ["eden:cottage", "eden:garden_bed"].contains(k);
            assert_eq!(hides(&stand, k), Some((!holds, all)), "{k}");
        }
    }
}

/// #10234: an entry put back with an earlier text goes by the rule that stood for its kind as well, start after start: by
/// that for what both have and for a field only the later text had, by its own for what only it keeps.
#[test]
fn an_entry_put_back_goes_by_the_rule_that_stood() {
    let read = |text: &str| json::parse(text).unwrap();
    let later = read(
        r#"{"kind": "eden:chest", "closed": {"audience": {"rule": "owner"}, "fields": ["count"]}, "state": {
            "count": {"n": 28, "type": "int"}, "note": {"n": 29, "type": "text", "audience": {"rule": "creator"}},
            "turn": {"n": 30, "type": "int", "audience": {"rule": "owner"}},
            "worn": {"n": 31, "type": "int", "audience": {"rule": "everyone"}}}}"#,
    );
    let earlier = read(
        r#"{"kind": "eden:chest", "state": {"count": {"n": 28, "type": "int"}, "note": {"n": 29, "type": "text"},
            "worn": {"n": 31, "type": "int", "audience": {"rule": "creator"}}}}"#,
    );
    let mut w = World::new("back");
    let set = |w: &mut World, entry: &Json| {
        let chest = w.entries.iter_mut().find(|(k, _)| k == "eden:chest");
        chest.unwrap().1 = entry.clone();
    };
    set(&mut w, &later);
    w.start(&[], Lost::Nothing);
    let hides = |w: &World, stand: &[(String, Json)]| Closed::with(&w.entries, stand);
    let was = hides(&w, &[]);
    let rule = rules(&w.dir)["eden:chest"].clone();
    let stood = [("eden:chest".to_owned(), rule)];
    let mut entry = earlier.clone();
    under(&mut entry, &stood[0].1);
    set(&mut w, &entry);
    for _ in 0..2 {
        let stand = w.start_with(&[], Lost::Nothing, &stood);
        assert_eq!(names(&stand), ["eden:chest"]);
        let now = hides(&w, &stand);
        assert_eq!(now.names(), was.names());
        let fields = |c: &Closed| c.kept_of("eden:chest").cloned().unwrap();
        let (mut now, was) = (fields(&now), fields(&was));
        assert!(now.remove(&31).is_some(), "what only the entry keeps");
        assert_eq!(format!("{now:?}"), format!("{was:?}"));
        assert_eq!(was.len(), 3, "{was:?}");
        // The rule kept for the next start, if the entry is lost then.
        let alone = Closed::with(
            &[],
            &[("eden:chest".into(), w.kept()["eden:chest"].clone())],
        );
        assert_eq!(fields(&alone).len(), 4);
        assert!(!alone.is_empty());
    }
    // Under no rule that stood, the entry alone says it.
    set(&mut w, &earlier);
    w.start(&[], Lost::Nothing);
    let kept = replica::unnamed::kept_fields(&w.kept()["eden:chest"]);
    assert_eq!(kept, BTreeSet::from([31]));
}

/// A file of kept rules that does not read is as none, and is written anew.
#[test]
fn kept_rules_that_do_not_read_are_as_none() {
    let w = World::new("cut");
    w.start(&[], Lost::Nothing);
    let at = w.dir.join(ENTRIES_SHOWN);
    let whole = std::fs::read_to_string(&at).unwrap();
    for cut in ["", "{}", &whole[..whole.len() / 2]] {
        std::fs::write(&at, cut).unwrap();
        assert!(w.start(&[], Lost::Nothing).is_empty());
        assert_eq!(std::fs::read_to_string(&at).unwrap(), whole);
    }
}

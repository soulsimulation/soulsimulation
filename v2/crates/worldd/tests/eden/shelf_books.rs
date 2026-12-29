//! #11584: books in a world that keeps no stock file and no library of its own, as every world made from a template: the
//! committed pond village, served, with the bookshelf its cottage has from the start.
//!
//! `cargo test -p worldd --test eden shelf_books -- --nocapture`, from `v2/`; no generated facts file is needed.
use super::*;

/// The shelf in the pond village's first cottage, by its id in the facts.
const SHELF: &str = "e_a4029ff4";

/// The template's facts file, the shelf's node and the world's lineage.
fn village() -> (String, Id, Scope) {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let facts = format!("{root}/worlds/templates/pond-village/facts.json");
    let im = import_eden::load(&std::fs::read_to_string(&facts).unwrap()).expect("it loads");
    (facts, im.nodes[SHELF], im.nodes["world"].scope())
}

/// The fields of the book `soul` takes from `shelf`, having walked to it.
fn takes(soul: &mut Client, shelf: Id, dir: &Path) -> BTreeMap<u64, Value> {
    soul.0
        .set_read_timeout(Some(Duration::from_secs(600)))
        .unwrap();
    let before = books_made(dir).len();
    let walked = soul.act_within("eden:walk", Some(shelf), BTreeMap::new(), 300_000_000);
    let took = soul.act_within("eden:take", Some(shelf), BTreeMap::new(), 300_000_000);
    println!("walk {walked:?}; take {took:?}");
    took.expect("a book is taken");
    let mut made = books_made(dir);
    assert_eq!(made.len(), before + 1, "one book made");
    made.pop().unwrap().2
}

/// The title and first page of a book of `fields` as the world in `dir` serves their words, both of one library row.
fn read(fields: &BTreeMap<u64, Value>, dir: &Path) -> (String, String) {
    std::thread::sleep(worldd::SEAL_EVERY * 2);
    let words = served_words(dir);
    let of = |n: u64| {
        let r = replica::audience::reference(fields.get(&n)?)?;
        Some(String::from_utf8(words.get(&r)?.clone()).unwrap())
    };
    let (title, page) = (of(29).expect("a title"), of(30).expect("a first page"));
    let library = include_str!("../../../../../content/library/books.json");
    let rows = replica::rules::json::parse(library).unwrap();
    let rows = rows.get("books").and_then(|b| b.arr()).unwrap();
    assert!(
        rows.iter().any(|r| {
            r.get("title").and_then(|t| t.str()) == Some(title.as_str())
                && r.get("first_page").and_then(|t| t.str()) == Some(page.as_str())
        }),
        "\"{title}\" and its page are one row of the library"
    );
    println!("BOOK \"{title}\": {page}");
    (title, page)
}

/// Each count the world's log writes for `shelf` (field 28), in order.
fn counts(dir: &Path, shelf: Id) -> Vec<Value> {
    let bytes = std::fs::read(dir.join("log")).unwrap();
    let mut out = Vec::new();
    for r in sim::log::recover(&bytes).unwrap().records {
        if sim::recorder::is_input(&r) {
            continue;
        }
        for e in Part::read(&r).unwrap().effects {
            let Body::Changes(cs) = e.body else { continue };
            out.extend(cs.into_iter().filter_map(|c| match c.change {
                replica::effects::Change::Set {
                    node,
                    field: 28,
                    to,
                    ..
                } if node == shelf => Some(to),
                _ => None,
            }));
        }
    }
    out
}

/// The world in `dir`, served.
fn opens(dir: &Path) -> Served {
    let mut child = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .args(["serve", "--dir"])
        .arg(dir)
        .stdout(Stdio::piped())
        .spawn_world()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let served = Served(child);
    let mut line = String::new();
    while out.read_line(&mut line).unwrap() > 0 && !line.contains("listening ") {
        line.clear();
    }
    assert!(line.contains("listening "), "the world opens");
    std::thread::spawn(move || for _ in out.lines().map_while(Result::ok) {});
    served
}

/// The world a player's New world makes of the village: published as a template and forked for the creator `ab..:1`,
/// under the lineage `cd..`.
fn forked(facts: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("village-fork-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let worldd = env!("CARGO_BIN_EXE_worldd");
    let ran = |c: &mut Command| {
        let o = c.output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    };
    let (support, out, dir) = (d.join("support"), d.join("out"), d.join("w"));
    let kinds = format!("{}/../../../content/kinds", env!("CARGO_MANIFEST_DIR"));
    ran(Command::new(worldd)
        .args(["seed", "--facts", facts, "--entries", &kinds])
        .args(["--souls", "0", "--at", "0,0", "--dir"])
        .arg(&support));
    templates::publish_facts(
        &std::fs::read_to_string(facts).unwrap(),
        &out,
        "village",
        Some(&support),
        Scope([0x5a; 16]),
        vec![7; 32],
        1_795_000_000_000_000,
    )
    .expect("the template is published");
    let template = out.join("village");
    ran(Command::new(worldd)
        .args(["fork", "--from"])
        .arg(template.join("ckpt"))
        .arg("--template")
        .arg(&template)
        .arg("--to")
        .arg(&dir)
        .args(["--through", &format!("{}:1", "ab".repeat(16))])
        .args(["--scope", &"cd".repeat(16)]));
    dir
}

/// A book stack that the creator puts down at (`x`, 5) m on the open ground of the served fork in `dir`.
fn stack(dir: &Path, ground: Id, sequence: &mut u64, x: i64) -> Id {
    use replica::edit::{Op, Ref, Spot, wire};
    use replica::pose::{Quat, Support};
    let bytes = std::fs::read(dir.join("header")).unwrap();
    let header = replica::effects::Header::read(&bytes).unwrap();
    let kind = header
        .kinds
        .iter()
        .find(|k| replica::world_model::plain(k.as_str()) == "eden:book_stack")
        .expect("the template's kinds have the stack");
    let mut s = UnixStream::connect(dir.join("gateway.sock")).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    let mut planned = 0;
    for _ in 0..100 {
        *sequence += 1;
        let op = Op::Place {
            name: 1,
            kind: kind.clone(),
            parent: Ref::Node(ground),
            at: Spot {
                slot: None,
                position: Vec3::new(x * 1_000_000, 0, 5_000_000),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: ground,
                    height: 0,
                },
            },
            audience: replica::world_model::Audience::Everyone,
            fields: BTreeMap::new(),
        };
        let asked = Intent {
            actor: Actor::Creator(Id::new(Scope([0xab; 16]), 1).unwrap()),
            verb: name(wire::VERB),
            target: None,
            parameters: wire::parameters(&[op]),
            sequence: *sequence,
            basis: Version {
                lineage: header.lineage,
                zone: Id::new(header.lineage, 0).unwrap(),
                epoch: 1,
                sequence: planned,
            }
            .to_value(),
            expiry: answers::now() + 60_000_000,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        let bytes = encode(&asked.to_value()).unwrap();
        s.write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
            .unwrap();
        s.write_all(&bytes).unwrap();
        let mut len = [0u8; 4];
        s.read_exact(&mut len).expect("an answer");
        let mut frame = vec![0u8; u32::from_be_bytes(len) as usize];
        s.read_exact(&mut frame).unwrap();
        let Value::Map(m) = decode(&frame).unwrap().value else {
            panic!("a frame")
        };
        if let Some(Value::Array(version)) = m.get(&1)
            && let Some(Value::Uint(n)) = version.get(3)
        {
            planned = planned.max(*n);
        }
        let Some(Value::Map(a)) = m.get(&2) else {
            panic!("an answer")
        };
        match (a.get(&3), a.get(&4)) {
            (Some(Value::Uint(1)), _) => return newest_stack(dir),
            (_, Some(Value::Text(t))) if t.as_str() == "edit.stale" => {}
            other => panic!("the creator's edit: {other:?}"),
        }
    }
    panic!("the creator's edit stayed stale")
}

/// The book stack the log of the world in `dir` created last.
fn newest_stack(dir: &Path) -> Id {
    let bytes = std::fs::read(dir.join("log")).unwrap();
    let mut last = None;
    for r in sim::log::recover(&bytes).unwrap().records {
        if sim::recorder::is_input(&r) {
            continue;
        }
        for e in Part::read(&r).unwrap().effects {
            let Body::Changes(cs) = e.body else { continue };
            for c in cs {
                if let replica::effects::Change::Create { node, kind, .. } = c.change
                    && replica::world_model::plain(kind.as_str()) == "eden:book_stack"
                {
                    last = Some(node);
                }
            }
        }
    }
    last.expect("a stack was put down")
}

/// Neither file of a stock is in the world's folder: nothing was written into it.
fn keeps_none(dir: &Path) {
    assert!(!dir.join("stock.json").exists() && !dir.join("library").exists());
}

/// A Soul takes a book from a shelf that a fresh template world has from the start, and reads its title and first page.
/// Then two readers return in the wrong order: the first to take puts his back first, and the next reader gets that book,
/// not a second copy of the one still out (which the count alone would give).
#[test]
fn shelf_books_in_a_fresh_template_world_are_read_and_never_two_of_one() {
    let (facts, shelf, lineage) = village();
    let kinds = format!("{}/../../../content/kinds", env!("CARGO_MANIFEST_DIR"));
    let (served, mut a, dir, _) = serve_seeded(&facts, &kinds, &[], "0,0", "village", lineage);
    let first = takes(&mut a, shelf, &dir);
    let read_first = read(&first, &dir);
    let mut b = join(&dir, 2, lineage);
    let second = takes(&mut b, shelf, &dir);
    assert_ne!(read(&second, &dir), read_first, "two books");
    a.act_within("eden:put_back", Some(shelf), BTreeMap::new(), 300_000_000)
        .expect("put back while the later taker still reads");
    let mut c = join(&dir, 3, lineage);
    assert_eq!(
        takes(&mut c, shelf, &dir),
        first,
        "the book put back is the book taken"
    );
    keeps_none(&dir);
    drop(served);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A world from before a shelf's entry said where its books come from: its Souls took books without words. With the
/// release's entries its next book has them, and nothing that was there changes: the shelf's count goes on from where
/// it was, the same again at a second start, and with the older entries back the world still opens and gives books.
#[test]
fn shelf_books_reach_a_world_saved_before_and_change_nothing_in_it() {
    let (facts, shelf, lineage) = village();
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let new = std::fs::read_to_string(kinds.join("storage/bookshelf.json")).unwrap();
    let draw = ",\n      \"draw\": {\n        \"library\": \"books\"\n      }";
    assert_eq!(new.matches(draw).count(), 1, "the entry's one draw");
    let older = new.replace(draw, "");
    // Seeded and served by the older entry: content's kinds with the shelf's before.
    let from = std::env::temp_dir().join(format!("older-kinds-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&from);
    for family in std::fs::read_dir(&kinds).unwrap() {
        let family = family.unwrap().path();
        if !family.is_dir() {
            continue;
        }
        let to = from.join(family.file_name().unwrap());
        std::fs::create_dir_all(&to).unwrap();
        for f in std::fs::read_dir(&family).unwrap() {
            let f = f.unwrap().path();
            if f.extension().is_some_and(|x| x == "json") {
                std::fs::copy(&f, to.join(f.file_name().unwrap())).unwrap();
            }
        }
    }
    std::fs::write(from.join("storage/bookshelf.json"), &older).unwrap();
    let (served, mut a, dir, _) = serve_seeded(
        &facts,
        from.to_str().unwrap(),
        &[],
        "0,0",
        "village-before",
        lineage,
    );
    let _ = std::fs::remove_dir_all(&from);
    let blank = takes(&mut a, shelf, &dir);
    assert!(!blank.contains_key(&29) && !blank.contains_key(&30));
    // The world's own file of the shelf's entry, and the world served again with `text` in it, as a release puts it in.
    let kept = std::fs::read_dir(dir.join("entries"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| {
            let entry = replica::rules::json::parse(&std::fs::read_to_string(p).unwrap()).unwrap();
            entry.get("kind").and_then(replica::rules::json::Value::str) == Some("eden:bookshelf")
        })
        .expect("the world keeps the shelf's entry");
    let again = |served: Served, text: &str| {
        drop(served);
        std::fs::write(&kept, text).unwrap();
        opens(&dir)
    };
    let served = again(served, &new);
    let one = takes(&mut join(&dir, 2, lineage), shelf, &dir);
    let title = read(&one, &dir);
    let served = again(served, &new);
    let two = takes(&mut join(&dir, 3, lineage), shelf, &dir);
    assert_ne!(read(&two, &dir), title, "the first is still out");
    let served = again(served, &older);
    let last = takes(&mut join(&dir, 4, lineage), shelf, &dir);
    assert!(!last.contains_key(&29), "as before, and the world is whole");
    assert_eq!(
        counts(&dir, shelf),
        [39u64, 38, 37, 36].map(Value::Uint),
        "the count goes on through every start, and no start writes one"
    );
    keeps_none(&dir);
    drop(served);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A world that a player makes of the template (a fork, not the seeded world itself): the shelf it came with, and two
/// stacks its creator puts down while it runs, each give a titled book, no two the same; and after a restart the books
/// that are out read as before, and the next one is again another.
#[test]
fn shelf_books_in_a_players_own_world_and_from_stacks_put_down_live() {
    let (facts, shelf, _) = village();
    let text = std::fs::read_to_string(&facts).unwrap();
    let ground = import_eden::load(&text).unwrap().nodes["ground"];
    let (dir, lineage) = (forked(&facts), Scope([0xcd; 16]));
    let served = opens(&dir);
    let mut sequence = 0;
    let near = stack(&dir, ground, &mut sequence, 3);
    let far = stack(&dir, ground, &mut sequence, 6);
    assert_ne!(near, far);
    let mut out = Vec::new();
    for (n, from) in [(1, near), (2, near), (3, far), (4, shelf)] {
        let book = takes(&mut join(&dir, n, lineage), from, &dir);
        out.push((read(&book, &dir), book));
    }
    drop(served);
    let served = opens(&dir);
    for (words, book) in &out {
        assert_eq!(&read(book, &dir), words, "the same after a restart");
    }
    let book = takes(&mut join(&dir, 5, lineage), far, &dir);
    out.push((read(&book, &dir), book));
    let titles: std::collections::BTreeSet<_> = out.iter().map(|(words, _)| words).collect();
    assert_eq!(titles.len(), 5, "no two of one: {titles:?}");
    keeps_none(&dir);
    drop(served);
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

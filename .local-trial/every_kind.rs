
fn every_entry() -> Vec<(String, String, String, String)> {
    fn walk(d: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() { walk(&p, out) } else if p.extension().is_some_and(|x| x == "json") { out.push(p) }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let mut files = Vec::new();
    walk(&root, &mut files);
    files.sort();
    let kept = ["chest", "swap_shelf", "barrel", "hollow_stump", "wall_niche", "coffee_mug", "humanoid"];
    files.iter().filter_map(|p| {
        let text = std::fs::read_to_string(p).unwrap();
        let v = json::parse(&text).unwrap();
        let kind = v.get("kind")?.str()?.to_owned();
        let how = v.get("motion").and_then(|m| m.get("how")).and_then(json::Value::str).unwrap_or("").to_owned();
        let stem = p.file_stem().unwrap().to_str().unwrap().to_owned();
        let name = if kept.contains(&stem.as_str()) { stem } else { format!("{}_{stem}", p.parent().unwrap().file_name().unwrap().to_str().unwrap()) };
        Some((name, text, kind, how))
    }).collect()
}

async fn every_kind(part: usize) {
    let all = every_entry();
    let kinds: Vec<(&str, &str)> = all.iter().map(|(n, t, ..)| (n.as_str(), t.as_str())).collect();
    let hand: Vec<&(String, String, String, String)> = all.iter().filter(|e| e.3 == "one_hand" || e.3 == "two_hands").collect();
    println!("EVERY {} carried in the hand", hand.len());
    let mine: Vec<_> = hand.iter().enumerate().filter(|(n, _)| n % 4 == part).map(|(_, e)| *e).collect();
    let mut things: Vec<(&'static str, &str, At)> = Vec::new();
    for (n, e) in mine.iter().enumerate() {
        let n = n as i64;
        let name: &'static str = Box::leak(e.2.clone().into_boxed_str());
        things.push((name, e.2.as_str(), At::Ground(-34 - 4 * (n % 7), 24 + 4 * (n / 7))));
    }
    let names: Vec<&'static str> = things.iter().map(|t| t.0).collect();
    let mut r = room_of(&format!("every-kind-{part}"), &kinds, &things).await;
    for name in names {
        let mut said = Vec::new();
        for turn in 0..2 {
            let got = r.act(0, "eden:pick_up", "me", &[("thing", name)]);
            said.push(format!("up{turn}: {} {} {}", got.kind, got.reason, got.detail));
            if got.kind != 1 { break; }
            let word = Value::Text(Name::new("place:here").unwrap());
            let on = r.on(0, name);
            let got = r.hands[0].act("hands:set-down", on, BTreeMap::from([(1, word)]));
            said.push(format!("down{turn}: {} {} {}", got.kind, got.reason, got.detail));
        }
        println!("EVERY {name} | {}", said.join(" | "));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn every_kind_0() { every_kind(0).await }
#[tokio::test(flavor = "multi_thread")]
async fn every_kind_1() { every_kind(1).await }
#[tokio::test(flavor = "multi_thread")]
async fn every_kind_2() { every_kind(2).await }
#[tokio::test(flavor = "multi_thread")]
async fn every_kind_3() { every_kind(3).await }

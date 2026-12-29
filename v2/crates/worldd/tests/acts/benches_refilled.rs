//! Twenty-eight benches, fires and boxes do their work from a supply that acts use up. Before, nothing filled it again,
//! and the act was refused for good once it was gone (#9918). Each now has one act, for anybody, that puts out new
//! material when it is used up; the refusal at an empty one names it.
//!
//! `cargo test -p worldd --test acts benches_refilled -- --nocapture`.
use super::*;

/// Content's entry of `kind`, as it is written.
pub(super) fn text_of(kind: &str) -> &'static str {
    match kind {
        "eden:angling_pool" => include_str!("../../../../../content/kinds/field/angling_pool.json"),
        "eden:bookbinding_bench" => {
            include_str!("../../../../../content/kinds/bookbinding/bookbinding_bench.json")
        }
        "eden:bread_board" => include_str!("../../../../../content/kinds/food/bread_board.json"),
        "eden:camp_drill_press" => {
            include_str!("../../../../../content/kinds/panel_drilling/camp_drill_press.json")
        }
        "eden:camp_grill" => include_str!("../../../../../content/kinds/food/camp_grill.json"),
        "eden:candle_mold_bench" => {
            include_str!("../../../../../content/kinds/candles/candle_mold_bench.json")
        }
        "eden:cloth_dye_bench" => {
            include_str!("../../../../../content/kinds/fibre/cloth_dye_bench.json")
        }
        "eden:coffee_grinder" => {
            include_str!("../../../../../content/kinds/food/coffee_grinder.json")
        }
        "eden:cold_meal_bench" => {
            include_str!("../../../../../content/kinds/food/cold_meal_bench.json")
        }
        "eden:cutting_donor" => {
            include_str!("../../../../../content/kinds/garden/cutting_donor.json")
        }
        "eden:field_writing_desk" => {
            include_str!("../../../../../content/kinds/field_journal/field_writing_desk.json")
        }
        "eden:fire_laying_site" => {
            include_str!("../../../../../content/kinds/camp/fire_laying_site.json")
        }
        "eden:folding_desk" => {
            include_str!("../../../../../content/kinds/paper_folding/folding_desk.json")
        }
        "eden:honing_stone" => {
            include_str!("../../../../../content/kinds/knife_honing/honing_stone.json")
        }
        "eden:kindling_block" => {
            include_str!("../../../../../content/kinds/camp/kindling_block.json")
        }
        "eden:lantern_oil_station" => {
            include_str!("../../../../../content/kinds/lights/lantern_oil_station.json")
        }
        "eden:laundry_board" => {
            include_str!("../../../../../content/kinds/fibre/laundry_board.json")
        }
        "eden:leatherworking_bench" => {
            include_str!("../../../../../content/kinds/leatherwork/leatherworking_bench.json")
        }
        "eden:papermaking_station" => {
            include_str!("../../../../../content/kinds/papermaking/papermaking_station.json")
        }
        "eden:pavement_chalk" => {
            include_str!("../../../../../content/kinds/marks/pavement_chalk.json")
        }
        "eden:pottery_bench" => {
            include_str!("../../../../../content/kinds/marks/pottery_bench.json")
        }
        "eden:rabbit_feed" => include_str!("../../../../../content/kinds/garden/rabbit_feed.json"),
        "eden:table_loom" => include_str!("../../../../../content/kinds/fibre/table_loom.json"),
        "eden:tea_caddy" => include_str!("../../../../../content/kinds/food/tea_caddy.json"),
        "eden:trail_sign_site" => {
            include_str!("../../../../../content/kinds/field/trail_sign_site.json")
        }
        "eden:wash_station" => include_str!("../../../../../content/kinds/food/wash_station.json"),
        "eden:water_filter" => include_str!("../../../../../content/kinds/water/water_filter.json"),
        "eden:marshmallow_fire" => {
            include_str!("../../../../../content/kinds/food/marshmallow_fire.json")
        }
        "eden:clay_vase" => include_str!("../../../../../content/kinds/marks/clay_vase.json"),
        "eden:drilling_panel" => {
            include_str!("../../../../../content/kinds/panel_drilling/drilling_panel.json")
        }
        "eden:dyeable_cloth" => {
            include_str!("../../../../../content/kinds/fibre/dyeable_cloth.json")
        }
        "eden:camp_linen" => include_str!("../../../../../content/kinds/fibre/camp_linen.json"),
        "eden:journal_entry" => {
            include_str!("../../../../../content/kinds/field_journal/journal_entry.json")
        }
        _ => panic!("no entry of {kind}"),
    }
}

/// Each bench, the act that fills it, and an act of its own that is refused at an empty one, asked with no argument.
const BENCHES: [(&str, &str, Option<&str>); 28] = [
    ("eden:angling_pool", "dig_bait", None),
    (
        "eden:bookbinding_bench",
        "lay_out_materials",
        Some("collate_signatures"),
    ),
    ("eden:bread_board", "lay_out_dough", Some("prepare")),
    ("eden:camp_drill_press", "fit_new_cutter", None),
    ("eden:camp_grill", "lay_charcoal", Some("light")),
    ("eden:candle_mold_bench", "lay_out_wax", None),
    ("eden:cloth_dye_bench", "mix_new_dye", None),
    ("eden:coffee_grinder", "fill_beans", Some("grind")),
    ("eden:cold_meal_bench", "lay_out_fillings", None),
    ("eden:cutting_donor", "tend_herb", None),
    ("eden:field_writing_desk", "fill_inkwell", None),
    (
        "eden:fire_laying_site",
        "bring_stones_and_logs",
        Some("lay"),
    ),
    ("eden:folding_desk", "lay_out_paper", Some("fold_boat")),
    ("eden:honing_stone", "wet_stone", None),
    ("eden:kindling_block", "set_up_log", Some("prepare")),
    ("eden:lantern_oil_station", "fill_oil", None),
    ("eden:laundry_board", "lay_out_soap_and_water", None),
    (
        "eden:leatherworking_bench",
        "lay_out_leather",
        Some("cut_panels"),
    ),
    (
        "eden:papermaking_station",
        "bring_fibre_and_water",
        Some("form_sheet"),
    ),
    ("eden:pavement_chalk", "lay_out_chalk", Some("draw_red")),
    ("eden:pottery_bench", "lay_out_clay", Some("make_vase")),
    ("eden:rabbit_feed", "fill_feed", None),
    ("eden:table_loom", "lay_out_thread", Some("weave_stripes")),
    ("eden:tea_caddy", "fill_caddy", None),
    ("eden:trail_sign_site", "bring_timber", Some("assemble")),
    ("eden:wash_station", "change_water", None),
    ("eden:water_filter", "bring_cloudy_water", None),
    ("eden:marshmallow_fire", "lay_wood", Some("light")),
];

/// What `form` of `kind` sets, as `(field, the value it is set to, the other end of the field)`.
fn supply(kind: &str, form: &str) -> Vec<(u64, u64, u64)> {
    let entry = entry_of(kind);
    let whole = |v: Option<&Json>| match v {
        Some(Json::Int(n)) => u64::try_from(*n).unwrap(),
        other => panic!("{kind}: {other:?}"),
    };
    let effects = entry.get("forms").unwrap().get(form).unwrap();
    let effects = effects.get("effects").and_then(Json::arr).unwrap();
    effects
        .iter()
        .map(|e| {
            let field = e.get("field").and_then(Json::str).unwrap();
            let field = entry.get("state").unwrap().get(field).unwrap();
            let (to, most) = (whole(e.get("to")), whole(field.get("max")));
            assert_eq!(
                to,
                whole(field.get("default")),
                "{kind}: as a new one has it"
            );
            (whole(field.get("n")), to, if to == 0 { most } else { 0 })
        })
        .collect()
}

/// Three metres in front of the first walker: the largest of them is 5.8 m wide and 4 m deep.
fn bench_at(kind: &str) -> Vec3 {
    if kind == "eden:honing_stone" {
        return it_at();
    }
    Vec3::new(at1().x, 0, at1().z - 3_000_000)
}

fn used_up(kind: &'static str, form: &str) -> Thing {
    let fields = supply(kind, form)
        .into_iter()
        .map(|(n, _, spent)| (n, Value::Uint(spent)))
        .collect();
    (it(), kind, bench_at(kind), fields, None)
}

#[test]
fn every_bench_that_is_used_up_is_filled_again_by_hand() {
    let mut wrong = Vec::new();
    for (kind, form, own) in BENCHES {
        println!("{kind}, used up");
        let mut r = Round::new(vec![used_up(kind, form)]);
        if let Some(own) = own {
            r.act(it(), own, &[], 15);
            if !r.why.ends_with(&format!("; next: {form}")) {
                wrong.push(format!("{kind} {own}: {}", r.why));
            }
        }
        r.act(it(), form, &[], 15);
        for (n, full, _) in supply(kind, form) {
            if r.field(it(), n) != Some(Value::Uint(full)) {
                wrong.push(format!("{kind} field {n}: {:?}", r.field(it(), n)));
            }
        }
        // Filled, it is not filled again while there is enough.
        r.act(it(), form, &[], 15);
        let ends = r.ends();
        let [.., first, second] = &ends[..] else {
            unreachable!()
        };
        if *first != format!("{form}: yes") || second.ends_with(": yes") {
            wrong.push(format!("{kind}: {ends:?}"));
        }
        r.world.stop();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_vase_is_made_from_new_clay() {
    println!("a pottery bench with no clay");
    let mut r = Round::new(vec![used_up("eden:pottery_bench", "lay_out_clay")]);
    r.act(it(), "make_vase", &[], 20);
    let way = r.way();
    r.act(it(), &way, &[], 15).act(it(), "make_vase", &[], 20);
    assert_eq!(
        r.ends(),
        [
            "make_vase: field_differs",
            "lay_out_clay: yes",
            "make_vase: yes"
        ]
    );
    assert_eq!(r.field(it(), 28), Some(Value::Uint(2)));
    r.world.stop();
}

/// Four benches have no act but the new one: an act of the thing worked on uses them up.
#[test]
fn a_bench_used_up_by_another_things_act_is_named_in_its_refusal() {
    let words = Value::Map([(worldd::words::WORDS, Value::Bytes(b"A dry day".to_vec()))].into());
    let mut wrong = Vec::new();
    for (bench, form, thing, act, runs) in [
        (
            "eden:camp_drill_press",
            "fit_new_cutter",
            "eden:drilling_panel",
            "bore_cell_1",
            true,
        ),
        (
            "eden:cloth_dye_bench",
            "mix_new_dye",
            "eden:dyeable_cloth",
            "dye_indigo_solid",
            true,
        ),
        (
            "eden:laundry_board",
            "lay_out_soap_and_water",
            "eden:camp_linen",
            "wash",
            true,
        ),
        // A journal's entry lies in the journal, not in the desk's own place: here only its refusal.
        (
            "eden:field_writing_desk",
            "fill_inkwell",
            "eden:journal_entry",
            "write",
            false,
        ),
    ] {
        println!("{bench}, used up, and {thing} on it");
        let mut r = Round::new(vec![
            used_up(bench, form),
            (beside(), thing, Vec3::ZERO, BTreeMap::new(), Some(1)),
        ]);
        let args = [("words", words.clone())];
        let args = if act == "write" { &args[..] } else { &[] };
        r.act(beside(), act, args, 20);
        let (_, next) = r.why.rsplit_once("; next: ").unwrap_or_default();
        if !next.starts_with(form) {
            wrong.push(format!("{thing} {act}: {}", r.why));
        }
        r.act(it(), form, &[], 15);
        if runs {
            r.act(beside(), act, args, 20);
        }
        let ends = r.ends();
        if ends[1..].iter().any(|e| !e.ends_with(": yes")) {
            wrong.push(format!("{bench}: {ends:?}"));
        }
        r.world.stop();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

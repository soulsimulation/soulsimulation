#[test]
fn a2_v1_timber_shade_with_normal_plan_after_four_joins() {
    super::member_bay::build(
        "a2",
        "carpentry/shade_site",
        "43b55aaebfc99e8dc79407c4f5484a9936ee996a748279f82377b4871fdb877f",
        5,
        6,
    );
}

/// #9202: both loose rails lie west of the site, so the east rail's place, the farther one, is filled before the west
/// rail's, which the plan lists first. The shade is finished all the same.
#[test]
fn a_shade_with_its_rails_to_the_west_fills_the_east_rails_place_first() {
    super::member_bay::build(
        "a2-rails-west",
        "carpentry/shade_site",
        "43b55aaebfc99e8dc79407c4f5484a9936ee996a748279f82377b4871fdb877f",
        5,
        6,
    );
}

/// #8717, the same on an assembly that is not a rack: the cloth of a timber shade, laid by four over its two rails. The
/// thing that cannot be carried away is a post through the cloth's place, so no way in is clear of it; all else is as in
/// [`super::member_wait::a_build_stopped_for_good_sets_its_part_down_and_goes_on_when_the_thing_is_gone`].
#[test]
fn a_shade_stopped_for_good_sets_its_cloth_down_and_goes_on_when_the_thing_is_gone() {
    let clear = super::member_wait::waits("shade-wait-clear", None);
    super::member_wait::waits(
        "shade-wait-fixed",
        Some((super::member_wait::Blocker::Fixed, clear)),
    );
}

/// #8717: a rail of the timber shade whose put is let begin and turned back each time
/// ([`super::member_wait::turned_back`]).
#[test]
fn a_rail_turned_back_each_time_is_set_down_and_its_place_tried_again_a_minute_later() {
    super::member_wait::turned_back(
        "shade-turned-back",
        "carpentry/shade_site.json",
        "43b55aaebfc99e8dc79407c4f5484a9936ee996a748279f82377b4871fdb877f",
        "timber_rail",
        ["rail_l", "rail_r"],
    );
}

/// #9185, on an assembly that is not a rack: a Soul stands at one end of a loose rail. The parts lie close together,
/// and a carrier of one bent must stand there too: while the Soul stays the other bent goes up and four places wait, as
/// the rails rest on both bents and the cloth on both rails. Once it leaves, the shade is finished.
#[test]
fn a_shade_waits_for_a_bystander_among_its_loose_parts_and_finishes_when_it_leaves() {
    let shade = (
        "carpentry/shade_site.json",
        "43b55aaebfc99e8dc79407c4f5484a9936ee996a748279f82377b4871fdb877f",
    );
    super::member_wait::station_kept("shade-station-goes", shade, "rail_l", true, 0);
    super::member_wait::station_kept("shade-station-stays", shade, "rail_l", false, 4);
}

use super::*;

#[test]
fn visibility_requires_all_three_inputs() {
    for bits in 0..8 {
        let mut visibility = Visibility::new(bits & 1 != 0);
        visibility.update(bits & 2 != 0, bits & 4 != 0);
        assert_eq!(visibility.enabled(), bits == 7);
    }
}

// Replay cropped and full captures in the same order as the player changes panels.
// Each repeat below represents a separate capture, not another loop tick.
#[test]
fn real_panel_sequence_revokes_then_reconfirms_equipment() {
    use crate::{character_class::ClassFrame, paragon::Frame, scene};
    let mut tracker = scene::SceneTracker::default();
    for (file, confirmed) in [
        ("controller-inventory.jpg", WorkMode::Equipment),
        ("controller-stash.jpg", WorkMode::Equipment),
        ("blacksmith-compare.jpg", WorkMode::Equipment),
        ("warehouse-town.png", WorkMode::Idle),
    ] {
        let mut img = image::open(std::path::Path::new("../../test/fixtures").join(file))
            .unwrap()
            .into_rgba8();
        for pixel in img.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        let frame = Frame {
            pixels: img.as_raw(),
            width: img.width() as usize,
            height: img.height() as usize,
        };
        for expected in [WorkMode::Idle, confirmed] {
            let class = ClassFrame::new(frame.pixels, frame.width, frame.height).unwrap();
            tracker.observe_frame(scene::classify(&frame, class), Some(class));
            assert_eq!(
                WorkMode::select(tracker.actionable(), true, false),
                expected,
                "{file}"
            );
        }
    }
}

#[test]
fn legal_empty_variant_suspends_guidance_without_erasing_the_choice() {
    let build: crate::BuildData = serde_json::from_value(serde_json::json!({
        "bd":"fixture", "title":"visibility", "class":"Spiritborn",
        "variants":[{"name":"A","totalPoints":0,"nodes":[]},
        {"name":"B","totalPoints":0,"nodes":[],"gearAffixes":[
            {"slot":"护符","name":"测试","labels":[],"unresolved":0}]}]
    }))
    .unwrap();
    let build = build
        .with_item_power()
        .with_class_hints()
        .with_skill_plans();
    let targets = [0, 1].map(|i| {
        build.validate_selection(i).unwrap();
        Plans::new(&build, i).has_targets
    });
    assert_eq!(targets, [false, true]);
    let mut v = Visibility::new(true);
    for idx in [1, 0, 1] {
        v.update(true, targets[idx]);
        assert_eq!(v.enabled(), idx == 1);
    }
    v.toggle();
    for idx in [0, 1, 0] {
        v.update(true, targets[idx]);
        assert!(!v.enabled());
    }
    v.toggle(); // F9 while there is no guidance
    assert!(v.requested() && !v.enabled());
    v.update(false, targets[1]); // invalid replacement
    assert!(!v.enabled());
    v.update(true, targets[1]);
    assert!(v.enabled());
    v.request(false); // explicit desktop selection wins
    assert!(!v.enabled());
}

use super::*;

fn layout(width: f32, scale: f32) -> TitlebarLayout {
    TitlebarLayout::new(
        width,
        32.0 * scale,
        8.0 * scale,
        scale,
        [72.0, 64.0, 96.0, 56.0, 32.0, 64.0, 72.0, 56.0].map(|width| width * scale),
        0.0,
        0.0,
    )
}

#[test]
fn titlebar_geometry_keeps_icon_menus_and_controls_separate_at_common_scales() {
    for (width, scale) in [(1280.0, 1.0), (1920.0, 1.5), (900.0, 1.25)] {
        let layout = layout(width, scale);
        assert!(layout.icon.x + layout.icon.width <= layout.menus[0].x);
        for pair in layout.menus.windows(2) {
            assert!(pair[0].x + pair[0].width <= pair[1].x);
        }
        let last = layout.menus.last().unwrap();
        assert!(last.x + last.width <= layout.command_center.back.x);
        assert!(
            layout.command_center.back.x + layout.command_center.back.width
                <= layout.command_center.forward.x
        );
        assert!(
            layout.command_center.forward.x + layout.command_center.forward.width
                <= layout.command_center.field.x
        );
        if width >= 1280.0 {
            assert_eq!(
                layout.command_center.field.x + layout.command_center.field.width * 0.5,
                width * 0.5
            );
        }
        assert!(
            layout.command_center.field.x + layout.command_center.field.width
                <= layout.controls.minimize.x
        );
        assert!(
            layout.controls.minimize.x + layout.controls.minimize.width
                <= layout.controls.maximize.x
        );
        assert!(
            layout.controls.maximize.x + layout.controls.maximize.width <= layout.controls.close.x
        );
        assert!(layout.controls.close.x + layout.controls.close.width <= width);
    }
}

#[test]
fn narrow_windows_keep_the_search_field_clear_of_the_layout_controls_and_the_menus() {
    for width in [420.0, 520.0, 600.0, 700.0, 800.0, 900.0, 1000.0] {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let layout = layout(width, scale);
            let center = &layout.command_center;
            let controls_left = layout.layout_controls[0].1 .0;
            let case = format!("{width} at {scale}");
            let room_for_more = (MENU_START_X + 38.0 + 5.0) * scale + 4.0 * 8.0 * scale;
            if controls_left >= room_for_more {
                assert!(!layout.menus.is_empty(), "{case}: no menu is reachable");
            }
            let Some(last) = layout.menus.last() else {
                assert_eq!(
                    center.field.width, 0.0,
                    "{case}: the field shows without menus"
                );
                continue;
            };
            if center.field.width > 0.0 {
                assert!(
                    center.field.width >= COMMAND_CENTER_MIN_WIDTH * scale.min(1.0),
                    "{case}: the field is too narrow to use"
                );
                assert!(
                    center.field.x + center.field.width <= controls_left,
                    "{case}: the field covers the layout controls"
                );
                assert!(
                    center.back.x + center.back.width <= center.forward.x,
                    "{case}"
                );
                assert!(
                    center.forward.x + center.forward.width <= center.field.x,
                    "{case}"
                );
                assert!(
                    last.x + last.width <= center.back.x,
                    "{case}: a menu is under ←"
                );
            } else {
                assert_eq!(center.back.width, 0.0, "{case}: ← shows without the field");
                assert_eq!(
                    center.forward.width, 0.0,
                    "{case}: → shows without the field"
                );
                assert!(last.x + last.width <= controls_left, "{case}");
            }
        }
    }
}

#[test]
fn review_return_fits_between_layout_controls_and_mode_button() {
    for (width, scale) in [(640.0, 1.0), (900.0, 1.5), (1400.0, 1.0)] {
        let layout = TitlebarLayout::new(
            width,
            32.0 * scale,
            8.0 * scale,
            scale,
            [72.0 * scale; 8],
            0.0,
            145.0 * scale,
        );
        let back = layout.return_button.unwrap();
        let (_, (last_x, _, last_w, _)) = layout.layout_controls[3];
        assert!(last_x + last_w < back.x);
        assert!(back.x + back.width < layout.mode_button.x);
        assert!(
            layout.command_center.field.x + layout.command_center.field.width
                <= layout.layout_controls[0].1 .0
        );
    }
}

#[test]
fn menu_bar_contains_all_eight_top_level_menus_and_height_tracks_font_scale() {
    assert_eq!(WorkbenchMenu::ALL.len(), 8);
    let temp = crate::test_support::TempDir::new();
    let mut app = App::new_with_options(temp.path().to_path_buf(), None, true);
    app.sidebar_scale_factor = 2.0;
    assert_eq!(app.full_titlebar_height(), app.font_size * 4.2);
}

#[test]
fn titlebar_update_button_appears_only_when_update_exists_and_stays_left_of_layout_controls() {
    let dir = crate::test_support::TempDir::new();
    let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
    let idle = app.titlebar_layout_with_height(1280.0, 8.0, app.full_titlebar_height());
    assert!(idle.update_button.is_none());

    app.updates.status = crate::app::updates::state::UpdateStatus::Available(
        crate::app::updates::state::ReleaseInfo {
            tag_name: "v0.2.0".into(),
            version: "0.2.0".into(),
            prerelease: false,
            notes: String::new(),
            html_url: "https://github.com/BadTonho/Graphite/releases/tag/v0.2.0".into(),
            asset: None,
        },
    );
    let with_update = app.titlebar_layout_with_height(1280.0, 8.0, app.full_titlebar_height());
    let btn = with_update.update_button.expect("update button visible");
    assert!(btn.x + btn.width <= with_update.layout_controls[0].1 .0);
    assert!(with_update.command_center.field.x + with_update.command_center.field.width <= btn.x);
}

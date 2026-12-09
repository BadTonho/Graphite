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
        assert_eq!(
            layout.command_center.field.x + layout.command_center.field.width * 0.5,
            width * 0.5
        );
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

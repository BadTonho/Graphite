use super::*;

/// A rectangle as `(x, y, width, height)`.
type RectTuple = (f32, f32, f32, f32);

const MENU_START_X: f32 = 38.0;
const MENU_HORIZONTAL_PADDING: f32 = 8.0;
const TITLEBAR_ICON_LEFT: f32 = 9.0;
const TITLEBAR_ICON_SIZE: f32 = 20.0;
const TITLEBAR_CONTROL_WIDTH: f32 = 46.0;
const COMMAND_CENTER_WIDTH: f32 = 420.0;
const COMMAND_CENTER_MIN_WIDTH: f32 = 64.0;
const COMMAND_CENTER_BUTTON_WIDTH: f32 = 32.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WorkbenchMenu {
    File,
    Edit,
    Selection,
    View,
    Go,
    Run,
    Terminal,
    Help,
    More,
}

impl WorkbenchMenu {
    pub(crate) const ALL: [Self; 8] = [
        Self::File,
        Self::Edit,
        Self::Selection,
        Self::View,
        Self::Go,
        Self::Run,
        Self::Terminal,
        Self::Help,
    ];

    pub(crate) fn label_key(self) -> &'static str {
        match self {
            Self::File => "menubar.file",
            Self::Edit => "menubar.edit",
            Self::Selection => "menubar.selection",
            Self::View => "menubar.view",
            Self::Go => "menubar.go",
            Self::Run => "menubar.run",
            Self::Terminal => "menubar.terminal",
            Self::Help => "menubar.help",
            Self::More => "menubar.more",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct MenuItemRect {
    menu: WorkbenchMenu,
    x: f32,
    width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct TitlebarControlRects {
    minimize: MenuItemRectLike,
    maximize: MenuItemRectLike,
    close: MenuItemRectLike,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct CommandCenterRects {
    back: MenuItemRectLike,
    forward: MenuItemRectLike,
    field: MenuItemRectLike,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MenuItemRectLike {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TitlebarLayout {
    icon: MenuItemRectLike,
    controls: TitlebarControlRects,
    pub(crate) layout_controls: [(
        super::titlebar_layout_controls::LayoutControl,
        super::titlebar_layout_controls::Rect,
    ); 4],
    pub(crate) update_button: Option<MenuItemRectLike>,
    mode_button: MenuItemRectLike,
    return_button: Option<MenuItemRectLike>,
    command_center: CommandCenterRects,
    menus: Vec<MenuItemRect>,
    overflowed: Vec<WorkbenchMenu>,
    height: f32,
}

impl TitlebarLayout {
    fn new(
        width: f32,
        height: f32,
        char_width: f32,
        scale: f32,
        localized_widths: [f32; 8],
        update_button_width: f32,
        return_button_width: f32,
    ) -> Self {
        let scale = scale.max(0.5);
        let control_width = TITLEBAR_CONTROL_WIDTH * scale;
        let icon = MenuItemRectLike {
            x: TITLEBAR_ICON_LEFT * scale,
            y: (height - TITLEBAR_ICON_SIZE * scale) * 0.5,
            width: TITLEBAR_ICON_SIZE * scale,
            height: TITLEBAR_ICON_SIZE * scale,
        };
        let controls = TitlebarControlRects {
            minimize: MenuItemRectLike {
                x: width - control_width * 3.0,
                y: 0.0,
                width: control_width,
                height,
            },
            maximize: MenuItemRectLike {
                x: width - control_width * 2.0,
                y: 0.0,
                width: control_width,
                height,
            },
            close: MenuItemRectLike {
                x: width - control_width,
                y: 0.0,
                width: control_width,
                height,
            },
        };
        let gap = 4.0 * scale;
        let button_right = (controls.minimize.x - gap).max(0.0);
        let button_width = (6.0 * char_width + 16.0 * scale).min(button_right);
        let mode_button = MenuItemRectLike {
            x: button_right - button_width,
            y: 0.0,
            width: button_width,
            height,
        };
        let return_right = (mode_button.x - gap).max(0.0);
        let return_width = return_button_width.min(return_right);
        let return_button = (return_width > 0.0).then_some(MenuItemRectLike {
            x: return_right - return_width,
            y: 0.0,
            width: return_width,
            height,
        });
        let layout_controls = super::titlebar_layout_controls::layout_control_rects(
            return_button.map_or(mode_button.x, |button| button.x) - gap,
            height,
            scale,
        );
        let update_button = if update_button_width > 0.0 {
            let btn_h = (22.0 * scale).min(height);
            let btn_x = (layout_controls[0].1 .0 - update_button_width - 6.0 * scale).max(0.0);
            Some(MenuItemRectLike {
                x: btn_x,
                y: (height - btn_h) * 0.5,
                width: update_button_width,
                height: btn_h,
            })
        } else {
            None
        };
        let right = update_button.map_or(layout_controls[0].1 .0, |btn| btn.x) - 5.0 * scale;
        let overflow_width =
            (4.0 * char_width + MENU_HORIZONTAL_PADDING * 2.0 * scale).max(38.0 * scale);
        let full_button_width = COMMAND_CENTER_BUTTON_WIDTH * scale;
        // The field never reaches into the room kept for the "More" menu and the two
        // navigation buttons, nor past the controls on its right.
        let field_left = (MENU_START_X * scale + overflow_width + 5.0 * scale)
            .max(icon.x + icon.width + 10.0 * scale)
            + full_button_width * 2.0;
        let field_right = right - 4.0 * scale;
        let preferred_field_width = (COMMAND_CENTER_WIDTH * scale).min(width * 0.4);
        let minimum_field_width = COMMAND_CENTER_MIN_WIDTH * scale.min(1.0);
        let center_x = width * 0.5;
        let centered_width = preferred_field_width
            .max(minimum_field_width)
            .min(((field_right - center_x) * 2.0).max(0.0))
            .min(((center_x - field_left) * 2.0).max(0.0));
        let (field_x, field_width) = if centered_width >= minimum_field_width {
            (center_x - centered_width * 0.5, centered_width)
        } else {
            let room = (field_right - field_left).max(0.0);
            let slid_width = preferred_field_width.max(minimum_field_width).min(room);
            if slid_width >= minimum_field_width {
                (field_right - slid_width, slid_width)
            } else {
                (field_left.min(field_right.max(0.0)), 0.0)
            }
        };
        let field = MenuItemRectLike {
            x: field_x,
            y: (height - 26.0 * scale) * 0.5,
            width: field_width,
            height: (26.0 * scale).min(height),
        };
        let button_width = if field_width > 0.0 {
            full_button_width
        } else {
            0.0
        };
        let button_height = field.height;
        let command_center = CommandCenterRects {
            back: MenuItemRectLike {
                x: field.x - button_width * 2.0,
                y: field.y,
                width: button_width,
                height: button_height,
            },
            forward: MenuItemRectLike {
                x: field.x - button_width,
                y: field.y,
                width: button_width,
                height: button_height,
            },
            field,
        };
        let mut menu_rects = Vec::new();
        let widths = localized_widths.to_vec();
        let available = (command_center.back.x - 5.0 * scale - MENU_START_X * scale).max(0.0);
        let total: f32 = widths.iter().sum();
        let visible_count = if total <= available {
            WorkbenchMenu::ALL.len()
        } else {
            let mut count = WorkbenchMenu::ALL.len().saturating_sub(1);
            while count > 0 && widths[..count].iter().sum::<f32>() + overflow_width > available {
                count -= 1;
            }
            count
        };
        let mut x = MENU_START_X * scale;
        for (index, menu) in WorkbenchMenu::ALL
            .iter()
            .copied()
            .take(visible_count)
            .enumerate()
        {
            let rect = MenuItemRect {
                menu,
                x,
                width: widths[index],
            };
            x += rect.width;
            menu_rects.push(rect);
        }
        let overflowed = WorkbenchMenu::ALL[visible_count..].to_vec();
        if !overflowed.is_empty() {
            let menu_right = command_center.back.x - 5.0 * scale;
            let more = MenuItemRect {
                menu: WorkbenchMenu::More,
                x,
                width: overflow_width.min((menu_right - x).max(0.0)),
            };
            if more.width > 0.0 {
                menu_rects.push(more);
            }
        }
        Self {
            icon,
            controls,
            layout_controls,
            update_button,
            mode_button,
            return_button,
            command_center,
            menus: menu_rects,
            overflowed,
            height,
        }
    }
}

mod geometry;
mod input;
mod update_button;
pub(crate) use geometry::{ChromeRect, TitlebarGeometry};
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TitlebarUpdateAction {
    Download,
    Restart,
    None,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TitlebarUpdateButton {
    pub label: String,
    pub tooltip: String,
    pub bg_hex: u32,
    pub hover_hex: u32,
    pub action: TitlebarUpdateAction,
}

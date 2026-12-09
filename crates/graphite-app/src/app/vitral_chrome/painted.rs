//! A workbench view Graphite draws into a draw list, shown with native elements: its rectangles
//! on canvases, its text, icons and pictures as elements, and its marked controls as elements
//! that take the keyboard focus and are announced by assistive technology. The pointer, the
//! wheel and the keys reach Graphite as they would over the embedded viewport, so the view
//! keeps every behavior it has there.

use super::icons;
use crate::app::vitral_host::{
    pointer_moved, pointer_pressed, pointer_released, update_cursor, vitral_key_event_to_app,
    vitral_modifiers_to_winit, wheel_scrolled,
};
use crate::app::window::paint::{DrawOp, PaintRegion, PaintedView, RegionRole};
use std::cell::RefCell;
use std::rc::Rc;
use vitral::core::{Bitmap, Border, Color, Point, Rect};
use vitral::layout::{Align, Inset, Justify, Length};
use vitral::prelude::{
    bitmap, canvas, container, dynamic, row, signal, text, Element, FocusHandle, GpuSurfaceHandle,
    MouseButton, Painter, Signal, Size,
};
use vitral::view::{CursorIcon, Interaction, Key, NamedKey, Propagation, Role, Semantics};

fn color(rgba: [f32; 4]) -> Color {
    Color::rgba(rgba[0], rgba[1], rgba[2], rgba[3])
}

/// Places `element` at `(x, y)`, relative to its parent.
fn at(x: f32, y: f32, element: Element) -> Element {
    element.absolute(Inset {
        top: Some(y),
        left: Some(x),
        right: None,
        bottom: None,
    })
}

/// `element`, placed relative to the list, shown only inside `clip`, in physical pixels.
fn clipped(element: Element, [left, top, right, bottom]: [f32; 4], scale: f32) -> Element {
    // The element keeps its place: a layer moves it back by the frame's own corner.
    let inner = at(-left / scale, -top / scale, container(element));
    at(
        left / scale,
        top / scale,
        container(inner)
            .width(Length::Px(((right - left) / scale).max(0.0)))
            .height(Length::Px(((bottom - top) / scale).max(0.0)))
            .clip(),
    )
}

/// One canvas for a run of rectangles, in the list's physical pixels.
fn rectangles(rects: Vec<(Rect, Color)>, scale: f32) -> Element {
    canvas(move |painter: &mut Painter, _: Size| {
        painter.save();
        painter.scale(1.0 / scale, 1.0 / scale);
        for (rect, paint) in &rects {
            painter.fill_rect(*rect, *paint);
        }
        painter.restore();
    })
    .absolute(Inset {
        top: Some(0.0),
        left: Some(0.0),
        right: Some(0.0),
        bottom: Some(0.0),
    })
    .pointer_transparent()
}

fn picture(image: &graphite_render::Image) -> Option<Element> {
    Bitmap::from_rgba8(image.width, image.height, image.rgba.to_vec())
        .ok()
        .map(bitmap)
}

/// The drawing of `view`, in drawing order.
fn drawing(view: &PaintedView) -> Vec<Element> {
    let scale = view.scale.max(0.5);
    let line = view.list.line_height / scale;
    let mut layers = Vec::new();
    let mut run: Vec<(Rect, Color)> = Vec::new();
    let mut clip: Option<[f32; 4]> = None;
    for op in &view.list.ops {
        if let DrawOp::Clip(next) = op {
            // Rectangles are already cut to it.
            clip = *next;
            continue;
        }
        if let DrawOp::Rect {
            x,
            y,
            width,
            height,
            color: paint,
        } = op
        {
            run.push((Rect::new(*x, *y, *width, *height), color(*paint)));
            continue;
        }
        if !run.is_empty() {
            layers.push(rectangles(std::mem::take(&mut run), scale));
        }
        let element = match op {
            DrawOp::Text {
                text: content,
                x,
                y,
                color: paint,
            } => at(
                x / scale,
                y / scale,
                row(text(content.clone()).color(color(*paint)))
                    .align_items(Align::Center)
                    .height(Length::Px(line)),
            ),
            DrawOp::Icon {
                glyph,
                x,
                y,
                size,
                color: paint,
            } => {
                let size = size / scale;
                at(
                    x / scale,
                    y / scale,
                    row(icons::glyph(*glyph, size, color(*paint)))
                        .align_items(Align::Center)
                        .justify(Justify::Center)
                        .width(Length::Px(size))
                        .height(Length::Px(size)),
                )
            }
            DrawOp::Mask {
                image,
                x,
                y,
                size,
                color: paint,
            } => match picture(image) {
                Some(mask) => at(
                    x / scale,
                    y / scale,
                    mask.tint(color(*paint))
                        .width(Length::Px(size / scale))
                        .height(Length::Px(size / scale)),
                ),
                None => continue,
            },
            DrawOp::Image {
                image,
                x,
                y,
                width,
                height,
            } => match picture(image) {
                Some(image) => at(
                    x / scale,
                    y / scale,
                    image
                        .width(Length::Px(width / scale))
                        .height(Length::Px(height / scale)),
                ),
                None => continue,
            },
            DrawOp::Rect { .. } | DrawOp::Clip(_) => continue,
        };
        let element = match clip {
            Some(clip) => clipped(element, clip, scale),
            None => element,
        };
        layers.push(element.pointer_transparent());
    }
    if !run.is_empty() {
        layers.push(rectangles(run, scale));
    }
    layers
}

/// What happens to a view: the pointer and keys reach Graphite at a point of the workbench.
#[derive(Clone)]
pub(crate) struct PaintedHandlers {
    pub app: Rc<RefCell<crate::App>>,
    pub chrome: super::ChromeState,
    pub surface: GpuSurfaceHandle,
}

impl PaintedHandlers {
    fn with_app(&self, action: impl FnOnce(&mut crate::App)) {
        super::run_app_action(&self.app, &self.chrome, self.surface, action);
    }

    /// Hands `event` to Graphite, as the workbench does with keys it is sent.
    fn key(&self, event: &vitral::view::KeyEvent) {
        self.with_app(|app| {
            app.modifiers = vitral_modifiers_to_winit(event.modifiers);
            app.refresh_command_context();
            app.handle_app_key_press(&vitral_key_event_to_app(event));
        });
    }

    /// A click of `button` at the physical point `at` of the workbench.
    fn click(&self, at: (f32, f32), button: MouseButton) {
        self.with_app(|app| {
            pointer_pressed(app, at, Some(button));
            pointer_released(app, at, Some(button));
        });
    }
}

fn region_element(region: &PaintRegion, view: &PaintedView, handlers: &PaintedHandlers) -> Element {
    let scale = view.scale.max(0.5);
    let center = view.workbench_point(
        (region.x + region.width * 0.5) / scale,
        (region.y + region.height * 0.5) / scale,
    );
    let semantics = match region.role {
        RegionRole::Button => Semantics::new(Role::Button),
        RegionRole::Row { selected } => Semantics::new(Role::TreeItem).selected(selected),
        RegionRole::Heading { expanded } => Semantics::new(Role::TreeItem).expanded(expanded),
        RegionRole::Tab { selected } => Semantics::new(Role::Tab).selected(selected),
    };
    let interaction = Interaction::new();
    let handlers = handlers.clone();
    at(
        region.x / scale,
        region.y / scale,
        container(vitral::view::empty()),
    )
    .width(Length::Px(region.width / scale))
    .height(Length::Px(region.height / scale))
    .focus(FocusHandle::new())
    .interaction(interaction)
    .semantics(semantics.label(region.label.clone()))
    .border(move || {
        if interaction.is_focus_visible() {
            Border::new(1.0, super::look::palette::accent())
        } else {
            Border::new(1.0, Color::TRANSPARENT)
        }
    })
    // Presses go to the view, which hands them to Graphite where they are.
    .pointer_transparent()
    .on_key_down(move |event| match &event.key {
        Key::Named(NamedKey::Enter | NamedKey::Space) if !event.modifiers.shift => {
            handlers.click(center, MouseButton::Left);
            Propagation::Stop
        }
        Key::Named(NamedKey::ContextMenu) => {
            handlers.click(center, MouseButton::Right);
            Propagation::Stop
        }
        Key::Named(NamedKey::F(10)) if event.modifiers.shift => {
            handlers.click(center, MouseButton::Right);
            Propagation::Stop
        }
        Key::Named(NamedKey::Tab) => Propagation::Continue,
        // Other keys reach Graphite, as over the view itself.
        _ => {
            handlers.key(event);
            Propagation::Stop
        }
    })
}

/// The view of `view` over the workbench, while it holds one. `overlays` go over its drawing,
/// such as text fields that replace what Graphite draws there.
pub(crate) fn build_painted_view(
    view: Signal<Option<PaintedView>>,
    handlers: PaintedHandlers,
    label: String,
    focus: FocusHandle,
    overlays: Element,
) -> Element {
    let rect = move || {
        view.with(|view| view.as_ref().map(|view| view.rect))
            .unwrap_or_default()
    };
    let contents = {
        let handlers = handlers.clone();
        dynamic(move || match view.get() {
            Some(view) => {
                let mut layers = drawing(&view);
                layers.extend(
                    view.list
                        .regions
                        .iter()
                        .map(|region| region_element(region, &view, &handlers)),
                );
                container(layers)
                    .width(Length::Percent(1.0))
                    .height(Length::Percent(1.0))
            }
            None => vitral::view::empty(),
        })
        .width(Length::Percent(1.0))
        .height(Length::Percent(1.0))
    };
    let cursor = signal(CursorIcon::Default);
    // The physical point of the workbench under the pointer.
    let point = move |local: Point| {
        view.with(|view| {
            view.as_ref()
                .map(|view| view.workbench_point(local.x, local.y))
        })
    };
    let surface = handlers.surface;
    let (move_handlers, down_handlers, up_handlers) =
        (handlers.clone(), handlers.clone(), handlers.clone());
    let (wheel_handlers, key_handlers) = (handlers.clone(), handlers);

    container((contents, overlays))
        .absolute(move || {
            let rect = rect();
            Inset {
                top: Some(rect.y),
                left: Some(rect.x),
                right: None,
                bottom: None,
            }
        })
        .width(move || Length::Px(rect().width))
        .height(move || Length::Px(rect().height))
        .hidden(move || view.with(Option::is_none))
        .clip()
        .focus(focus)
        .semantics(Semantics::new(Role::Group).label(label))
        .cursor(move || cursor.get())
        .on_pointer_move(move |event| {
            let Some(at) = point(event.local) else {
                return;
            };
            move_handlers.with_app(|app| {
                update_cursor(cursor, pointer_moved(app, at, surface));
            });
        })
        .on_pointer_down(move |event| {
            let Some(at) = point(event.local) else {
                return;
            };
            down_handlers.with_app(|app| pointer_pressed(app, at, event.button));
        })
        .on_pointer_up(move |event| {
            let Some(at) = point(event.local) else {
                return;
            };
            up_handlers.with_app(|app| {
                update_cursor(cursor, pointer_released(app, at, event.button));
            });
        })
        .on_wheel(move |event| {
            if let Some(at) = point(event.local) {
                wheel_handlers.with_app(|app| wheel_scrolled(app, at, event));
            }
            Propagation::Stop
        })
        .on_key_down(move |event| {
            // Keys typed in a field over the view stay with the field.
            if !focus.is_focused() || matches!(event.key, Key::Named(NamedKey::Tab)) {
                return Propagation::Continue;
            }
            key_handlers.key(event);
            Propagation::Stop
        })
}

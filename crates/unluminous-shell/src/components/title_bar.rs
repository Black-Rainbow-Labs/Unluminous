//! The bar along the top of the window.
//!
//! Unluminous draws its own, because the window has no operating system title bar: the rounded corners and the
//! translucent background need the decorations turned off.
//!
//! It holds four things, and where each of them goes depends on the platform, because the menus and the
//! window buttons swap sides.
//!
//! On macOS the menus belong in the bar along the top of the screen, so this bar holds no menus and the
//! three window buttons sit at the left, where macOS puts them. Everywhere else the menus are drawn here,
//! starting with `Unluminous` at the very left, and the window buttons move to the right hand end, where
//! Windows puts them. Either way `Unluminous` is the first thing in the top bar, which is what
//! `tasks/improvements.md` asks for.
//!
//! **The project's name comes after the menus**, which is what `task-1658` asks for — after `Git`, the
//! last of them, and on macOS after the window buttons and the Unluminous mark, where there are no menus here
//! to follow (`task-2258`). Since `task-2322` it is the first of the window's **project tabs**, a pill a project
//! with the one showing raised and a `+` after the last, drawn by `components::project_tabs`. The branch widget
//! that followed the project's chip was taken out to make room for them: the status bar names the branch.
//!
//! **The open file's name is not here at all.** It used to be centred, with its folder after it and an
//! amber dot for unsaved changes, and all three are now somewhere better: the file's name is on its tab,
//! the dot is on the tab as well, and the folder was the project, which is what the bar now says once
//! rather than repeating on every file.
//!
//! **The run widget sits at the right hand end**, in front of the window buttons, and the **text
//! tools** sit in front of *it* — `task-1693`. That order is the other way round from the one
//! `task-1683` shipped, and the reason is that only one of the two changes width: the tools are
//! nothing at all for a `.rs` file and five buttons for a `.md` one, so measuring the run widget
//! back from them slid the play button along the bar every time the tab changed. Whichever of the
//! two moves has to be the one whose width moves. The bar draws neither — `components::text_tools`
//! and
//! `components::run_widget` do — but it decides where both go, through [`tools_rect`] and
//! [`run_rect`], so that nothing it draws itself and nothing that is dragged to move the window
//! ever runs underneath one. **Neither ever changes the bar's height**, which is the whole reason
//! the tools were moved here in the first place.

use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};

use crate::components::controls::WithHint as _;
use crate::components::menu_bar;
use crate::menu::Menu;
use crate::theme::{color, size};

/// How wide each of the three window buttons is on Windows: the whole height of the bar and 46 points
/// across, which is what Windows itself draws and what the Editing code design draws (`task-2241`).
const WINDOWS_BUTTON: f32 = 46.0;
/// The traffic lights on macOS: twelve points across, eight apart, after six points of room.
const LIGHT: f32 = 12.0;
const LIGHT_GAP: f32 = 8.0;
/// Between the window buttons and whatever is beside them.
const BUTTON_MARGIN: f32 = 10.0;
/// The square the mark is centred in on macOS, the size of the Windows menu's round pill.
const MARK_PILL: f32 = 30.0;

/// Where this window's menus are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuPlacement {
    /// Drawn in the title bar, which is what Windows does.
    InWindow,
    /// In the bar along the top of the screen, which is what macOS does.
    Native,
}

impl MenuPlacement {
    /// What this platform does. macOS has a menu bar of its own; nothing else does.
    pub fn for_this_platform() -> Self {
        if cfg!(target_os = "macos") {
            MenuPlacement::Native
        } else {
            MenuPlacement::InWindow
        }
    }
}

/// What the user asked the window to do.
#[derive(Debug, PartialEq)]
pub struct TitleBarOutcome<A> {
    pub close: bool,
    pub minimise: bool,
    /// Fill the desktop the window is already on. A double click on the bar, and the maximise button
    /// everywhere except macOS.
    pub toggle_maximise: bool,
    /// Go full screen, which on macOS means a space of its own. The green light there, because that is
    /// what the green light does on that platform; a double click still only maximises.
    pub toggle_fullscreen: bool,
    /// Something chosen from a menu in the bar.
    pub action: Option<A>,
    /// What the project tabs reported: a tab pressed or right clicked, or the plus pressed. `task-2322`.
    ///
    /// The branch widget that used to sit here is gone: the status bar names the branch, and `task-2322` asks
    /// for the room to go to the tabs.
    pub tabs: crate::components::project_tabs::StripOutcome,
    /// The empty part of the bar was right clicked, which opens the gallery of shortcuts. `task-2404`.
    pub gallery: Option<Pos2>,
    /// True on the frame the bar asked the operating system to move the window, so the window can
    /// check a moment later that `winit` was not left stuck. See `services::windows_resize`.
    pub dragged: bool,
}

impl<A> Default for TitleBarOutcome<A> {
    fn default() -> Self {
        Self {
            close: false,
            minimise: false,
            toggle_maximise: false,
            toggle_fullscreen: false,
            action: None,
            tabs: Default::default(),
            gallery: None,
            dragged: false,
        }
    }
}

// The three window buttons, left to right, with the rectangle each one takes.
///
/// On Windows each is a strip the whole height of the bar at its right hand end, in the order Windows puts
/// them; on macOS they are the three lights at its left, in the order macOS puts them.
fn window_buttons(area: Rect, placement: MenuPlacement) -> [(Rect, &'static str); 3] {
    match placement {
        MenuPlacement::InWindow => {
            let strip = |index: f32| {
                Rect::from_min_max(
                    Pos2::new(area.right() - WINDOWS_BUTTON * (3.0 - index), area.top()),
                    Pos2::new(area.right() - WINDOWS_BUTTON * (2.0 - index), area.bottom()),
                )
            };
            [(strip(0.0), "Minimize"), (strip(1.0), "Maximize"), (strip(2.0), "Close")]
        }
        MenuPlacement::Native => {
            let light = |index: f32| {
                Rect::from_center_size(
                    Pos2::new(
                        area.left() + 18.0 + LIGHT / 2.0 + index * (LIGHT + LIGHT_GAP),
                        area.center().y,
                    ),
                    Vec2::splat(LIGHT + 4.0),
                )
            };
            [(light(0.0), "Close"), (light(1.0), "Minimize"), (light(2.0), "Maximize")]
        }
    }
}

/// The rectangle the text tools are drawn into, `width` points wide.
///
/// They finish in front of the run widget, which is at the right hand end of the bar. A width of
/// nothing gives an empty rectangle there, which is what a file with no tools gets.
pub fn tools_rect(area: Rect, placement: MenuPlacement, width: f32, run_width: f32) -> Rect {
    tools_rect_with(
        area,
        placement,
        RightEnd { tools: width, run: run_width, pinned: 0.0, left: None },
    )
}

/// How wide each of the three things at the right hand end of the bar is: the text tools, the run widget, and
/// the shortcuts pinned to the top bar, which sit nearest the window buttons. `task-2404`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RightEnd {
    pub tools: f32,
    pub run: f32,
    pub pinned: f32,
    /// Where the leftmost of them starts, when the window laid them out in an order of its own with
    /// [`lay_out_right_end`]. `task-2405`.
    pub left: Option<f32>,
}

/// Rectangles for things `widths` wide, left to right, ending against the window buttons, with `gaps[i]` between
/// thing `i` and the one after it. The window lays the top bar's shortcuts out with this in the order
/// `title_bar.order` gives (`task-2405`).
/// @param area - the title bar
/// @param placement - where the menus and the window buttons are
/// @param widths - how wide each thing is, left to right
/// @param gaps - the room after each thing but the last
pub fn lay_out_right_end(
    area: Rect,
    placement: MenuPlacement,
    widths: &[f32],
    gaps: &[f32],
) -> Vec<Rect> {
    let mut right = right_end(area, placement);
    let mut rects: Vec<Rect> = Vec::with_capacity(widths.len());
    for (index, width) in widths.iter().enumerate().rev() {
        rects.push(Rect::from_min_max(
            Pos2::new(right - width, area.top()),
            Pos2::new(right, area.bottom()),
        ));
        right -= width
            + index.checked_sub(1).and_then(|before| gaps.get(before)).copied().unwrap_or(0.0);
    }
    rects.reverse();
    rects
}

/// Between the pinned shortcuts and the run widget in front of them.
const PINNED_GAP: f32 = 10.0;

/// The rectangle the shortcuts pinned to the top bar are drawn into, `width` points wide, against the window
/// buttons. **Nearest the buttons**, because it is the one group whose width never changes with the tab or with
/// a run starting, so nothing in front of it moves it. `task-2404`.
pub fn pinned_rect(area: Rect, placement: MenuPlacement, width: f32) -> Rect {
    let right = right_end(area, placement);
    Rect::from_min_max(Pos2::new(right - width, area.top()), Pos2::new(right, area.bottom()))
}

/// Where the right hand end of the bar's own controls stops: before the window buttons on Windows, and before
/// the edge on macOS.
fn right_end(area: Rect, placement: MenuPlacement) -> f32 {
    match placement {
        MenuPlacement::InWindow => area.right() - WINDOWS_BUTTON * 3.0 - BUTTON_MARGIN,
        MenuPlacement::Native => area.right() - BUTTON_MARGIN - 8.0,
    }
}

/// The text tools' rectangle when the pinned shortcuts take room at the right hand end as well.
pub fn tools_rect_with(area: Rect, placement: MenuPlacement, end: RightEnd) -> Rect {
    let width = end.tools;
    let run_width = end.run;
    // In front of the run widget, which takes the right hand end. `task-1693`: the tools are as wide
    // as the open file needs — nothing at all for a `.rs` file, five buttons for a `.md` one — so
    // measuring the run widget back from *them* slid it along the bar every time the tab changed.
    // Whichever of the two moves has to be the one whose width moves, and that is the tools.
    let run = run_rect_with(area, placement, end);
    let right = if run_width > 0.0 { run.left() - 6.0 } else { run.right() };
    Rect::from_min_max(Pos2::new(right - width, area.top()), Pos2::new(right, area.bottom()))
}

/// The rectangle the run widget is drawn into, `run_width` points wide.
///
/// The right hand end of the bar, clear of the window buttons, so the bar reads project, tools, run,
/// buttons. The play and the bug are then in the same place whatever file is open — `task-1693`.
pub fn run_rect(area: Rect, placement: MenuPlacement, run_width: f32) -> Rect {
    run_rect_with(area, placement, RightEnd { tools: 0.0, run: run_width, pinned: 0.0, left: None })
}

/// The run widget's rectangle, in front of the pinned shortcuts when there are any.
pub fn run_rect_with(area: Rect, placement: MenuPlacement, end: RightEnd) -> Rect {
    let run_width = end.run;
    let pinned = pinned_rect(area, placement, end.pinned);
    let right = if end.pinned > 0.0 { pinned.left() - PINNED_GAP } else { pinned.right() };
    Rect::from_min_max(Pos2::new(right - run_width, area.top()), Pos2::new(right, area.bottom()))
}

/// Draw the title bar into `area`.
///
/// `tabs` is the name of each project tab and `showing` the one that is drawn (`task-2322`); `tools_width` and
/// `run_width` are how much room to leave clear at the right for the text tools and the run widget, which the
/// window draws over the top afterwards.
#[allow(clippy::too_many_arguments)]
pub fn show<A: Clone + PartialEq>(
    ui: &mut egui::Ui,
    area: Rect,
    tabs: &[String],
    showing: usize,
    opacity: f32,
    placement: MenuPlacement,
    menus: &[Menu<A>],
    end: RightEnd,
) -> TitleBarOutcome<A> {
    let (tools_width, run_width) = (end.tools, end.run);
    let mut outcome = TitleBarOutcome::default();
    let painter = ui.painter_at(area);
    // The top two corners are rounded to match the window; the bottom two are square because the tabs
    // sit directly underneath.
    painter.rect_filled(
        area,
        CornerRadius { nw: size::WINDOW_CORNER, ne: size::WINDOW_CORNER, sw: 0, se: 0 },
        crate::theme::pane_ground(color::title_bar(), opacity),
    );
    // The groove under the bar: a dark line and a lit one under it. Under glass the bar is a panel of its
    // own and the gap below it is the separation (`task-2281`).
    if !crate::theme::is_glass() {
        crate::components::chrome_kit::groove(
            &painter,
            Pos2::new(area.left(), area.bottom() - 2.0),
            Pos2::new(area.right(), area.bottom() - 2.0),
        );
    }

    let buttons = window_buttons(area, placement);
    match placement {
        MenuPlacement::InWindow => windows_buttons(ui, &buttons, &mut outcome),
        MenuPlacement::Native => traffic_lights(ui, &buttons, &mut outcome),
    }

    // The menus, when they are drawn here, then the project's chip after them.
    let (mut name_from, drag_to) = match placement {
        MenuPlacement::InWindow => {
            let (action, right) = menu_bar::show(ui, area, menus);
            outcome.action = action;
            (right + 10.0, buttons[0].0.left() - BUTTON_MARGIN)
        }
        MenuPlacement::Native => {
            let (action, right) = mac_mark(ui, area, buttons[2].0.right() + 10.0, menus);
            outcome.action = action;
            (right + 8.0, area.right())
        }
    };

    // Whichever of the run widget and the tools is furthest left is where the chip has to stop.
    let tools = tools_rect_with(area, placement, end);
    let run = run_rect_with(area, placement, end);
    let pinned = pinned_rect(area, placement, end.pinned);
    let claimed = if end.left.is_some() {
        end.left
    } else if tools_width > 0.0 {
        Some(tools.left())
    } else if run_width > 0.0 {
        Some(run.left())
    } else if end.pinned > 0.0 {
        Some(pinned.left())
    } else {
        None
    };
    let name_to = match claimed {
        Some(left) => left - 12.0,
        None => drag_to,
    };
    // The project tabs and the plus, where the project's chip and the branch widget used to be. `task-2322`.
    if !tabs.is_empty() {
        outcome.tabs = crate::components::project_tabs::show_the_strip(
            ui, area, tabs, showing, name_from, name_to,
        );
        name_from = name_from.max(outcome.tabs.right);
    }

    // Dragging anywhere else on the bar moves the window, which is what a title bar is for. It stops
    // short of whichever control reaches furthest left, so pressing the text options or the play button
    // never begins a drag of the window behind it.
    let drag_to = drag_to.min(claimed.map(|left| left - 4.0).unwrap_or(drag_to));
    let drag_from = name_from + 8.0;
    if drag_to > drag_from {
        let drag_area =
            Rect::from_min_max(Pos2::new(drag_from, area.top()), Pos2::new(drag_to, area.bottom()));
        // Clicks and drags, and no keyboard focus, for the reason given on the window buttons: a double
        // click here resizes the window, and `Enter` on a focused widget counts as a click.
        let drag = ui.interact(drag_area, ui.id().with("title-drag"), Sense::CLICK | Sense::DRAG);
        // Named, because every control in Unluminous has a plain name. `StartDrag` hands the drag to the
        // operating system's own modal loop, so no synthetic event can drive it; a test asks that the
        // control is there and is the size it should be.
        drag.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Other, true, "Move window")
        });
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            outcome.dragged = true;
        }
        if drag.double_clicked() {
            outcome.toggle_maximise = true;
        }
        // A right click on the room that moves the window opens the gallery of shortcuts for the top bar.
        // `task-2404`.
        if drag.secondary_clicked() {
            outcome.gallery = drag.interact_pointer_pos().or_else(|| drag.hover_pos());
        }
        // **A modal takes every press under it, the title bar's included**, so with Settings open the
        // window could not be moved at all (`task-2247`). The press is read from the frame's input
        // instead, and only where the dialog itself is not: a modal near the top of a small window can
        // reach up over the bar, and a press on the dialog is the dialog's.
        if !drag.drag_started() && pressed_past_a_modal(ui.ctx(), drag_area) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            outcome.dragged = true;
        }
    }

    outcome
}

/// The Unluminous mark at the left of the bar on macOS, just after the traffic lights (`task-2258`).
///
/// It is the application's own menu, as it is on Windows (`task-2282`): pressing it drops the `Unluminous`
/// list down, beside the same menu in the bar along the top of the screen. It is the same size as the
/// Windows one, and it answers what was chosen and where it ended. A list of menus with no `Unluminous`
/// in it, which nothing builds, leaves the mark alone and inert.
///
/// @param ui - the title bar
/// @param area - the bar
/// @param left - where the mark starts
/// @param menus - the window's menus, of which the `Unluminous` one is used
fn mac_mark<A: Clone + PartialEq>(
    ui: &mut egui::Ui,
    area: Rect,
    left: f32,
    menus: &[Menu<A>],
) -> (Option<A>, f32) {
    let rect = Rect::from_min_size(
        Pos2::new(left, area.center().y - MARK_PILL / 2.0),
        Vec2::splat(MARK_PILL),
    );
    let Some(menu) = menus.iter().find(|menu| menu.name == crate::product::current().name) else {
        let response = ui.interact(rect, ui.id().with("unluminous-mark"), Sense::hover());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Other, true, crate::product::current().name)
        });
        crate::components::logo::paint(ui, rect, menu_bar::MARK);
        return (None, rect.right());
    };
    (menu_bar::application_menu(ui, rect, menu), rect.right())
}

/// Whether the primary button went down inside `area` on this frame while a modal is open, somewhere the
/// modal's own dialog is not.
fn pressed_past_a_modal(ctx: &egui::Context, area: Rect) -> bool {
    let Some(modal) = crate::components::modal::the_open_one(ctx) else {
        return false;
    };
    let Some(at) = ctx.input(|input| {
        input.pointer.primary_pressed().then(|| input.pointer.press_origin()).flatten()
    }) else {
        return false;
    };
    // The dialog's own rectangle, not the layer under the pointer: egui's `Modal` covers the whole window
    // with its backdrop in the modal's own layer, so asking which layer is under the pointer answered "the
    // modal" everywhere and the window could not be moved at all (`task-2255`).
    let over_the_dialog =
        crate::components::modal::drawn_by_id(ctx, modal).is_some_and(|dialog| dialog.contains(at));
    area.contains(at) && !over_the_dialog
}

// The three window buttons Windows draws: flat strips the height of the bar with a thin mark in each, a wash
/// under the pointer and the close button's red under the pointer on the last.
fn windows_buttons<A>(
    ui: &mut egui::Ui,
    buttons: &[(Rect, &'static str); 3],
    outcome: &mut TitleBarOutcome<A>,
) {
    let ink = crate::theme::rux_theme().ink;
    for (rect, label) in buttons {
        // `Sense::CLICK` and not `Sense::click()`: the same clicks, but the button cannot take keyboard
        // focus. A focused button is pressed by `Space` and by `Enter`, and these three close, minimise
        // and resize the window. See `app::hold_the_keyboard`.
        let response = ui
            .interact(*rect, ui.id().with(("window-button", *label)), Sense::CLICK)
            .with_hint(*label);
        let painter = ui.painter();
        let close = *label == "Close";
        // The wash stops above the groove under the bar, which is the bar's bottom three points; drawn the
        // button's whole height it covered the groove and hung below the line (`task-2397`).
        let washed = Rect::from_min_max(rect.min, Pos2::new(rect.max.x, rect.max.y - 3.0));
        let tint = match (response.hovered(), close) {
            (true, true) => {
                // The window's own top right corner is round, so the red is too.
                painter.rect_filled(
                    washed,
                    CornerRadius { ne: size::WINDOW_CORNER, ..CornerRadius::ZERO },
                    color::close(),
                );
                color::on_accent()
            }
            (true, false) => {
                painter.rect_filled(washed, 0.0, color::hover_wash().gamma_multiply(0.08));
                ink.i900
            }
            _ => ink.i500,
        };
        let centre = rect.center();
        let stroke = Stroke::new(1.0, tint);
        match *label {
            "Minimize" => {
                painter.line_segment(
                    [centre + Vec2::new(-4.5, 0.0), centre + Vec2::new(4.5, 0.0)],
                    stroke,
                );
            }
            "Maximize" => {
                painter.rect_stroke(
                    Rect::from_center_size(centre, Vec2::splat(9.0)),
                    1.5,
                    stroke,
                    egui::StrokeKind::Middle,
                );
            }
            _ => {
                painter.line_segment(
                    [centre + Vec2::new(-4.2, -4.2), centre + Vec2::new(4.2, 4.2)],
                    stroke,
                );
                painter.line_segment(
                    [centre + Vec2::new(4.2, -4.2), centre + Vec2::new(-4.2, 4.2)],
                    stroke,
                );
            }
        }
        // The accessible name is the plain word, so a test can ask for the Close button by name.
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), *label)
        });
        if response.clicked() {
            match *label {
                "Close" => outcome.close = true,
                "Minimize" => outcome.minimise = true,
                _ => outcome.toggle_maximise = true,
            }
        }
    }
}

/// The three lights macOS draws at the left of a window: red, amber and green, always in colour, with the
/// mark each one stands for appearing under the pointer.
fn traffic_lights<A>(
    ui: &mut egui::Ui,
    buttons: &[(Rect, &'static str); 3],
    outcome: &mut TitleBarOutcome<A>,
) {
    let group = buttons[0].0.union(buttons[2].0).expand(4.0);
    let lit = ui.rect_contains_pointer(group);
    for (rect, label) in buttons {
        let response = ui
            .interact(*rect, ui.id().with(("window-button", *label)), Sense::CLICK)
            .with_hint(*label);
        let fill = match *label {
            "Close" => color::close(),
            "Minimize" => color::minimise(),
            _ => color::maximise(),
        };
        let painter = ui.painter();
        let centre = rect.center();
        painter.circle_filled(centre, LIGHT / 2.0, fill);
        // any ground: the hairline round a light and the mark in it are drawn on the light itself
        painter.circle_stroke(centre, LIGHT / 2.0, Stroke::new(0.5, Color32::from_black_alpha(64)));
        if lit {
            // any ground: the mark is drawn on the light, which is the same colour in every theme
            let stroke = Stroke::new(1.1, Color32::from_black_alpha(150));
            match *label {
                "Close" => {
                    painter.line_segment(
                        [centre + Vec2::new(-2.6, -2.6), centre + Vec2::new(2.6, 2.6)],
                        stroke,
                    );
                    painter.line_segment(
                        [centre + Vec2::new(2.6, -2.6), centre + Vec2::new(-2.6, 2.6)],
                        stroke,
                    );
                }
                "Minimize" => {
                    painter.line_segment(
                        [centre + Vec2::new(-3.0, 0.0), centre + Vec2::new(3.0, 0.0)],
                        stroke,
                    );
                }
                _ => {
                    painter.line_segment(
                        [centre + Vec2::new(-3.0, 0.0), centre + Vec2::new(3.0, 0.0)],
                        stroke,
                    );
                    painter.line_segment(
                        [centre + Vec2::new(0.0, -3.0), centre + Vec2::new(0.0, 3.0)],
                        stroke,
                    );
                }
            }
        }
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), *label)
        });
        if response.clicked() {
            match *label {
                "Close" => outcome.close = true,
                "Minimize" => outcome.minimise = true,
                // The green light takes the window full screen on macOS, where full screen is a space of
                // its own.
                _ => outcome.toggle_fullscreen = true,
            }
        }
    }
}

/// The line under a bar and above the status bar, and the line between the explorer and the editor.
pub fn divider(painter: &egui::Painter, from: Pos2, to: Pos2) {
    painter.line_segment([from, to], Stroke::new(1.0, color::divider()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar() -> Rect {
        Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(1180.0, size::TITLE_BAR))
    }

    #[test]
    fn the_tools_stop_before_the_run_widget_and_the_run_widget_before_the_buttons() {
        let area = bar();
        let tools = tools_rect(area, MenuPlacement::InWindow, 124.0, 120.0);
        let run = run_rect(area, MenuPlacement::InWindow, 120.0);
        let nearest_button = window_buttons(area, MenuPlacement::InWindow)[0].0.left();
        assert!(tools.right() < run.left(), "the tools finish before the run widget starts");
        assert!(
            run.right() < nearest_button,
            "the run widget finishes at {} and the first button starts at {nearest_button}",
            run.right()
        );
        assert_eq!(tools.width(), 124.0);
        assert_eq!(run.width(), 120.0);
    }

    #[test]
    fn the_windows_buttons_are_three_strips_at_the_right_hand_end_the_height_of_the_bar() {
        let area = bar();
        let buttons = window_buttons(area, MenuPlacement::InWindow);
        assert_eq!(buttons.map(|(_, name)| name), ["Minimize", "Maximize", "Close"]);
        assert_eq!(buttons[2].0.right(), area.right());
        for (rect, _) in buttons {
            assert_eq!(rect.width(), WINDOWS_BUTTON);
            assert_eq!(rect.height(), area.height());
        }
    }

    #[test]
    fn the_run_widget_goes_against_the_right_edge_when_the_buttons_are_at_the_left() {
        let area = bar();
        let run = run_rect(area, MenuPlacement::Native, 120.0);
        assert!(run.right() > area.right() - 30.0, "near the right hand edge");
        let lights = window_buttons(area, MenuPlacement::Native);
        assert_eq!(lights.map(|(_, name)| name), ["Close", "Minimize", "Maximize"]);
        assert!(run.left() > lights[2].0.right(), "clear of the lights");
    }

    #[test]
    fn a_file_with_no_tools_leaves_an_empty_rectangle_rather_than_a_gap() {
        let tools = tools_rect(bar(), MenuPlacement::InWindow, 0.0, 120.0);
        assert_eq!(tools.width(), 0.0);
    }

    /// `task-1693`: the run widget is where it is whatever the open file is. The tools are the half that
    /// changes width, so they are the half that moves.
    #[test]
    fn the_run_widget_does_not_move_when_the_open_file_changes() {
        let area = bar();
        let with_tools = run_rect(area, MenuPlacement::InWindow, 120.0);
        let longer = run_rect(area, MenuPlacement::InWindow, 200.0);
        assert_eq!(longer.right(), with_tools.right());
    }

    /// `task-2404`: the shortcuts pinned to the top bar sit against the window buttons, and the run widget and the
    /// tools move in front of them rather than under them.
    #[test]
    fn pinned_shortcuts_sit_against_the_buttons_with_the_run_widget_in_front_of_them() {
        let area = bar();
        let end = RightEnd { tools: 124.0, run: 120.0, pinned: 70.0, left: None };
        let pinned = pinned_rect(area, MenuPlacement::InWindow, 70.0);
        let run = run_rect_with(area, MenuPlacement::InWindow, end);
        let tools = tools_rect_with(area, MenuPlacement::InWindow, end);
        assert_eq!(pinned.right(), run_rect(area, MenuPlacement::InWindow, 0.0).right());
        assert!(run.right() < pinned.left(), "the run widget finishes before the pinned group");
        assert!(tools.right() < run.left());
        assert_eq!(run.width(), 120.0);
    }

    #[test]
    fn with_no_run_widget_the_tools_take_the_room_it_would_have_had() {
        let area = bar();
        let tools = tools_rect(area, MenuPlacement::InWindow, 124.0, 0.0);
        assert_eq!(tools.right(), run_rect(area, MenuPlacement::InWindow, 0.0).right());
    }
}

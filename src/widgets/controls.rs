//! Main-window controls: accent buttons, icon-only toolbar buttons, the search
//! field and the account chip.

use super::{draw_icon, styled_icon, Icon};
use crate::theme::{self, Palette};
use eframe::egui::{self, Color32, FontId, Rect, Response, RichText, Rounding, Sense, Stroke};

/// Id of the instance search field, so `Ctrl+F` can focus it.
pub fn search_id() -> egui::Id {
    egui::Id::new("instance-search")
}

/// Filled button in the accent colour: the one primary action on screen.
pub fn accent_button(ui: &mut egui::Ui, p: &Palette, label: &str, width: f32, height: f32, font: f32) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(font), p.ink);
    let width = width.max(galley.size().x + 30.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let fill = if response.is_pointer_button_down_on() {
        theme::blend(p.accent, Color32::BLACK, 0.14)
    } else if response.hovered() || response.has_focus() {
        theme::blend(p.accent, Color32::WHITE, 0.14)
    } else {
        p.accent
    };
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(9.0), fill);
    let pos = egui::pos2(rect.center().x - galley.size().x / 2.0, rect.center().y - galley.size().y / 2.0);
    painter.galley(pos, galley, p.ink);
    response
}

/// Compact square toolbar button holding only an icon, with a tooltip label.
pub fn icon_button(ui: &mut egui::Ui, p: &Palette, icon: Icon, tooltip: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(34.0, 32.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip));
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tooltip);
    let hot = response.hovered() || response.has_focus();
    let painter = ui.painter();
    if hot {
        painter.rect_filled(rect, Rounding::same(8.0), p.hover);
    }
    let edge = if hot { p.accent } else { theme::outline(p) };
    painter.rect_stroke(rect.shrink(0.5), Rounding::same(8.0), Stroke::new(1.0_f32, edge));
    let icon_rect = Rect::from_center_size(rect.center(), egui::vec2(16.0, 16.0));
    styled_icon(painter, icon_rect, icon, p.accent, false, p);
    response
}

/// Toolbar bell with a red unread badge, like OneClient's notification bell.
pub fn bell_button(ui: &mut egui::Ui, p: &Palette, unread: usize) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(34.0, 32.0), Sense::click());
    let tip = if unread > 0 { format!("Notifications ({unread} unread)") } else { "Notifications".to_owned() };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &tip));
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip);
    let hot = response.hovered() || response.has_focus();
    let painter = ui.painter();
    if hot {
        painter.rect_filled(rect, Rounding::same(8.0), p.hover);
    }
    let edge = if hot { p.accent } else { theme::outline(p) };
    painter.rect_stroke(rect.shrink(0.5), Rounding::same(8.0), Stroke::new(1.0_f32, edge));
    let icon_rect = Rect::from_center_size(rect.center(), egui::vec2(16.0, 16.0));
    styled_icon(painter, icon_rect, Icon::Bell, p.accent, false, p);
    if unread > 0 {
        let label = if unread > 9 { "9+".to_owned() } else { unread.to_string() };
        let ink = theme::readable_on(p.danger);
        let galley = painter.layout_no_wrap(label, FontId::proportional(10.0), ink);
        let width = (galley.size().x + 8.0).max(16.0);
        let pill = Rect::from_min_size(egui::pos2(rect.max.x - width - 1.0, rect.min.y + 2.0), egui::vec2(width, 16.0));
        painter.rect_filled(pill, Rounding::same(8.0), p.danger);
        painter.rect_stroke(pill, Rounding::same(8.0), Stroke::new(1.5_f32, p.background));
        let pos = egui::pos2(pill.center().x - galley.size().x / 2.0, pill.center().y - galley.size().y / 2.0);
        painter.galley(pos, galley, ink);
    }
    response
}

/// Rounded account chip: avatar and username, or a prompt to add an account.
pub fn account_chip(ui: &mut egui::Ui, p: &Palette, name: Option<&str>) -> Response {
    let label = name.unwrap_or("Add account");
    let color = if name.is_some() { p.text } else { p.accent };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(13.0), color);
    let width = galley.size().x + 46.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 32.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let tip = if name.is_some() { "Accounts" } else { "Add an account to start playing" };
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip);
    let hot = response.hovered() || response.has_focus();
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(16.0), if hot { p.hover } else { p.field });
    let edge = if hot { p.accent } else { theme::outline(p) };
    painter.rect_stroke(rect.shrink(0.5), Rounding::same(16.0), Stroke::new(1.0_f32, edge));
    let icon = Rect::from_min_size(egui::pos2(rect.min.x + 8.0, rect.center().y - 9.0), egui::vec2(18.0, 18.0));
    styled_icon(painter, icon, Icon::Head, p.accent, false, p);
    painter.galley(egui::pos2(icon.max.x + 7.0, rect.center().y - galley.size().y / 2.0), galley, color);
    response
}

/// Outlined search field with a magnifier icon and a hint. `Ctrl+F` focuses it.
pub fn search_box(ui: &mut egui::Ui, p: &Palette, text: &mut String, width: f32) -> Response {
    let id = search_id();
    let focused = ui.memory(|m| m.has_focus(id));
    let stroke = Stroke::new(1.0_f32, if focused { p.accent } else { theme::outline(p) });
    let frame = egui::Frame::none()
        .fill(p.field)
        .rounding(Rounding::same(8.0))
        .stroke(stroke)
        .inner_margin(egui::Margin::symmetric(10.0, 6.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (rect, _) = ui.allocate_exact_size(egui::vec2(15.0, 16.0), Sense::hover());
                draw_icon(ui.painter(), rect, Icon::Search, if focused { p.text } else { p.muted });
                ui.add(
                    egui::TextEdit::singleline(text)
                        .id(id)
                        .frame(false)
                        .hint_text(RichText::new("Search instances…").color(p.muted))
                        .desired_width(width),
                )
            })
            .inner
        });
    frame.inner.on_hover_text("Search by name, version or loader (Ctrl+F)")
}

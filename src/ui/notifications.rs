//! Notification bell, center panel and toast stack, modelled on OneClient.

use super::*;
use crate::notifications::{toast_left, ActionKind, Entry, Level};
use eframe::egui::{self, Align2, Color32, FontId, Margin, Rect, Response, Rounding, Sense, Stroke};

const PANEL_WIDTH: f32 = 368.0;
const TOAST_WIDTH: f32 = 300.0;

fn level_icon(level: Level) -> Icon {
    match level {
        Level::Info => Icon::Info,
        Level::Success => Icon::Success,
        Level::Warning | Level::Error => Icon::Alert,
    }
}

fn level_color(level: Level, p: &Palette) -> Color32 {
    match level {
        Level::Info => p.text,
        Level::Success => p.accent,
        Level::Warning => p.warn,
        Level::Error => p.danger,
    }
}

fn hairline(ui: &mut egui::Ui, p: &Palette) {
    ui.add_space(4.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, p.border);
    ui.add_space(4.0);
}

impl App {
    /// Toolbar bell: opens the notification center below the toolbar.
    pub(crate) fn notification_button(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let unread = self.notifications.unread_count();
        let response = widgets::bell_button(ui, p, unread);
        if response.clicked() {
            self.notifications.toggle_center();
        }
        if self.notifications.center_open() {
            self.notification_center(ui.ctx(), response.rect, p);
        }
    }

    fn notification_center(&mut self, ctx: &egui::Context, anchor: Rect, p: &Palette) {
        let entries = self.notifications.inbox();
        let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        let screen = ctx.screen_rect();
        let pos = egui::pos2(screen.right() - 16.0, anchor.max.y + 10.0);
        let list_height = (screen.bottom() - pos.y - 128.0).clamp(80.0, 360.0);
        let mut mark_read = None;
        let mut dismiss = None;
        let mut run: Option<(u64, ActionKind)> = None;
        let mut clear = false;
        let has_entries = !entries.is_empty();

        let area = egui::Area::new(egui::Id::new("notification-center"))
            .order(egui::Order::Foreground)
            .pivot(Align2::RIGHT_TOP)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(p.background)
                    .stroke(Stroke::new(1.0_f32, theme::outline(p)))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::same(12.0))
                    .show(ui, |ui| {
                        ui.set_width(PANEL_WIDTH - 24.0);
                        ui.label(RichText::new("Notifications").strong().size(18.0));
                        hairline(ui, p);
                        if entries.is_empty() {
                            ui.add_space(42.0);
                            ui.vertical_centered(|ui| {
                                let (icon, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), Sense::hover());
                                widgets::draw_icon(ui.painter(), icon, Icon::Bell, p.muted);
                                ui.add_space(8.0);
                                ui.label(RichText::new("You're all caught up.").color(p.muted).size(13.0));
                            });
                            ui.add_space(42.0);
                        } else {
                            egui::ScrollArea::vertical().max_height(list_height).auto_shrink([false, true]).show(ui, |ui| {
                                for (i, entry) in entries.iter().enumerate() {
                                    if i > 0 {
                                        hairline(ui, p);
                                    }
                                    let result = notification_row(ui, p, entry, now_ms);
                                    if result.hovered {
                                        mark_read = Some(entry.id);
                                    }
                                    if result.clicked {
                                        dismiss = Some(entry.id);
                                    }
                                    if result.dismiss_clicked {
                                        dismiss = Some(entry.id);
                                    }
                                    if let Some(kind) = result.action {
                                        run = Some((entry.id, kind));
                                    }
                                }
                            });
                        }
                        hairline(ui, p);
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            let clicked = ghost_button(ui, p, Icon::Trash, "Clear all", has_entries);
                            if clicked {
                                clear = true;
                            }
                        });
                    });
            });

        let rect = area.response.rect;
        let escaped = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let clicked_out = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|at| !rect.contains(at) && !anchor.contains(at))
        });
        let mut changed = false;
        if clear {
            self.notifications.clear_all();
            changed = true;
        }
        if let Some(id) = mark_read {
            self.notifications.mark_read(id);
            changed = true;
        }
        if let Some(id) = dismiss {
            self.notifications.dismiss(id);
            changed = true;
        }
        if let Some((id, kind)) = run {
            self.notifications.mark_read(id);
            self.notifications.close_center();
            match kind {
                ActionKind::ShowUpdate => self.updates.prompt = true,
                ActionKind::OpenConsole => self.show_console("log"),
                ActionKind::OpenSettingsAccounts => self.open_settings(Section::Accounts),
            }
            changed = true;
        }
        if escaped || clicked_out {
            self.notifications.close_center();
            changed = true;
        }
        if changed {
            ctx.request_repaint();
        }
    }

    /// Bottom-right stack of short-lived toasts; hovering pauses their timers.
    pub(crate) fn toast_stack(&mut self, ctx: &egui::Context, p: &Palette) {
        let now = std::time::Instant::now();
        self.notifications.tick(now);
        let toasts = self.notifications.toasts();
        if toasts.is_empty() {
            self.notifications.set_paused(false);
            return;
        }
        let screen = ctx.screen_rect();
        let pos = egui::pos2(screen.right() - 16.0, screen.bottom() - 40.0);
        let mut hovered_any = false;
        let mut open_center = false;
        let mut dismiss = None;
        let mut mark_read = None;
        egui::Area::new(egui::Id::new("toasts"))
            .order(egui::Order::Foreground)
            .pivot(Align2::RIGHT_BOTTOM)
            .fixed_pos(pos)
            .interactable(true)
            .show(ctx, |ui| {
                ui.with_layout(egui::Layout::top_down(egui::Align::RIGHT), |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    for entry in &toasts {
                        let (hovered, clicked) = toast_card(ui, p, entry, now);
                        hovered_any |= hovered;
                        if clicked {
                            if entry.toast_only {
                                dismiss = Some(entry.id);
                            } else {
                                open_center = true;
                                mark_read = Some(entry.id);
                            }
                        }
                    }
                });
            });
        self.notifications.set_paused(hovered_any);
        if let Some(id) = dismiss {
            self.notifications.dismiss(id);
        }
        if let Some(id) = mark_read {
            self.notifications.mark_read(id);
        }
        if open_center {
            self.notifications.open_center();
        }
        if hovered_any {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

struct RowResult {
    hovered: bool,
    clicked: bool,
    dismiss_clicked: bool,
    action: Option<ActionKind>,
}

fn notification_row(ui: &mut egui::Ui, p: &Palette, entry: &Entry, now_ms: u64) -> RowResult {
    let has_actions = !entry.actions.is_empty();
    let bg_index = ui.painter().add(egui::Shape::Noop);
    let mut dismiss_clicked = false;
    let mut action = None;
    let color = level_color(entry.level, p);

    let frame = egui::Frame::none().inner_margin(Margin::same(8.0)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), Sense::hover());
            widgets::draw_icon(ui.painter(), Rect::from_center_size(icon_rect.center(), egui::vec2(22.0, 22.0)), level_icon(entry.level), color);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let width = ui.available_width();
                notification_title(ui, entry, width, now_ms, color, p);
                ui.add(egui::Label::new(RichText::new(&entry.body).size(12.0).color(p.muted)).wrap());
                if has_actions {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if small_button(ui, p, "Dismiss", false).clicked() {
                            dismiss_clicked = true;
                        }
                        for (i, item) in entry.actions.iter().enumerate() {
                            if small_button(ui, p, &item.label, i == 0).clicked() {
                                action = Some(item.kind);
                            }
                        }
                    });
                }
            });
        });
    });
    let rect = frame.response.rect;
    let (hovered, clicked) = if has_actions {
        (ui.rect_contains_pointer(rect), false)
    } else {
        let response = ui.interact(rect, ui.make_persistent_id(("notification-row", entry.id)), Sense::click());
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        (response.hovered(), response.clicked())
    };
    if hovered {
        ui.painter().set(bg_index, egui::Shape::rect_filled(rect, Rounding::same(8.0), p.hover));
    } else {
        ui.painter().set(bg_index, egui::Shape::Noop);
    }
    RowResult { hovered, clicked, dismiss_clicked, action }
}

/// Title on the left, relative time and unread dot on the right.
fn notification_title(ui: &mut egui::Ui, entry: &Entry, width: f32, now_ms: u64, color: Color32, p: &Palette) {
    let title = ui.painter().layout_no_wrap(entry.title.clone(), FontId::proportional(14.0), color);
    let time = ui.painter().layout_no_wrap(widgets::ago(entry.created_ms, now_ms), FontId::proportional(10.5), p.muted);
    let dot = if entry.read { 0.0 } else { 12.0 };
    let (header, _) = ui.allocate_exact_size(egui::vec2(width, 19.0), Sense::hover());
    let limit = (header.width() - time.size().x - dot - 8.0).max(24.0);
    let clip = Rect::from_min_max(header.min, egui::pos2(header.min.x + limit, header.max.y)).intersect(ui.clip_rect());
    let painter = ui.painter();
    let clipped = painter.with_clip_rect(clip);
    clipped.galley(egui::pos2(header.min.x, header.center().y - title.size().y / 2.0), title, color);
    let time_x = header.max.x - time.size().x - dot;
    painter.galley(egui::pos2(time_x, header.center().y - time.size().y / 2.0), time, p.muted);
    if !entry.read {
        painter.circle_filled(egui::pos2(header.max.x - 3.0, header.center().y), 3.0, p.accent);
    }
}

fn small_button(ui: &mut egui::Ui, p: &Palette, label: &str, primary: bool) -> Response {
    let text = if primary {
        RichText::new(label).color(p.ink).strong().size(12.0)
    } else {
        RichText::new(label).color(p.text).size(12.0)
    };
    let mut button = egui::Button::new(text).min_size(egui::vec2(0.0, 26.0));
    if primary {
        button = button.fill(p.accent);
    }
    ui.add(button)
}

fn ghost_button(ui: &mut egui::Ui, p: &Palette, icon: Icon, label: &str, enabled: bool) -> bool {
    let color = if enabled { p.text } else { p.muted };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(12.5), color);
    let width = galley.size().x + 34.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 28.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hot = enabled && (response.hovered() || response.has_focus());
    let painter = ui.painter();
    if hot {
        painter.rect_filled(rect, Rounding::same(7.0), p.hover);
    }
    let icon_rect = Rect::from_center_size(egui::pos2(rect.min.x + 14.0, rect.center().y), egui::vec2(14.0, 14.0));
    widgets::draw_icon(painter, icon_rect, icon, if hot { p.text } else { color });
    painter.galley(egui::pos2(rect.min.x + 26.0, rect.center().y - galley.size().y / 2.0), galley, color);
    enabled && response.clicked()
}

fn toast_card(ui: &mut egui::Ui, p: &Palette, entry: &Entry, now: std::time::Instant) -> (bool, bool) {
    let frame = egui::Frame::none()
        .fill(p.field)
        .stroke(Stroke::new(1.0_f32, theme::outline(p)))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::same(12.0))
        .show(ui, |ui| {
            ui.set_width(TOAST_WIDTH - 24.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), Sense::hover());
                widgets::draw_icon(ui.painter(), icon_rect.shrink(2.0), level_icon(entry.level), level_color(entry.level, p));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let width = ui.available_width();
                    let title = ui.painter().layout_no_wrap(entry.title.clone(), FontId::proportional(13.0), p.text);
                    let (row, _) = ui.allocate_exact_size(egui::vec2(width, 18.0), Sense::hover());
                    let clipped = ui.painter().with_clip_rect(row.intersect(ui.clip_rect()));
                    let y = row.center().y - title.size().y / 2.0;
                    clipped.galley(egui::pos2(row.min.x, y), title, p.text);
                    ui.add(egui::Label::new(RichText::new(&entry.body).size(11.5).color(p.muted)).wrap());
                });
            });
            ui.add_space(8.0);
            let width = ui.available_width();
            let (track, _) = ui.allocate_exact_size(egui::vec2(width, 2.0), Sense::hover());
            ui.painter().rect_filled(track, Rounding::same(1.0), theme::blend(p.field, p.text, 0.12));
            let left = toast_left(entry, now);
            if left > 0.0 {
                let filled = Rect::from_min_size(track.min, egui::vec2(track.width() * left, track.height()));
                ui.painter().rect_filled(filled, Rounding::same(1.0), level_color(entry.level, p));
            }
        });
    let rect = frame.response.rect;
    let response = ui.interact(rect, ui.make_persistent_id(("toast", entry.id)), Sense::click());
    (response.hovered(), response.clicked())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notifications::{Level, Notifications};
    use eframe::egui::{RawInput, Pos2};
    use std::time::Instant;

    fn test_palette() -> Palette {
        Palette {
            background: Color32::BLACK,
            panel: Color32::BLACK,
            field: Color32::from_gray(18),
            hover: Color32::from_gray(30),
            text: Color32::WHITE,
            muted: Color32::from_gray(160),
            border: Color32::from_gray(60),
            accent: Color32::from_rgb(0x7f, 0xc2, 0x42),
            ink: Color32::BLACK,
            danger: Color32::from_rgb(0xff, 0x5c, 0x5c),
            warn: Color32::from_rgb(0xff, 0x94, 0x38),
        }
    }

    /// Hovering a toast must be detected so the stack can pause its timer.
    #[test]
    fn toast_card_reports_hover() {
        let mut n = Notifications::default();
        n.toast(Level::Success, "Account added", "Ready to play");
        let entry = n.toasts()[0].clone();
        let p = test_palette();
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let now = Instant::now();
        let pass = |pointer: Pos2| -> bool {
            let mut raw = RawInput::default();
            raw.screen_rect = Some(screen);
            raw.events.push(egui::Event::PointerMoved(pointer));
            let mut hovered = false;
            let _ = ctx.run(raw, |ctx| {
                egui::Area::new(egui::Id::new("toasts"))
                    .order(egui::Order::Foreground)
                    .pivot(Align2::RIGHT_BOTTOM)
                    .fixed_pos(egui::pos2(784.0, 560.0))
                    .interactable(true)
                    .show(ctx, |ui| {
                        hovered = toast_card(ui, &p, &entry, now).0;
                    });
            });
            hovered
        };
        // The first two passes settle the anchored Area and register the card;
        // the next one resolves hover against the stored widget rectangles.
        pass(egui::pos2(700.0, 530.0));
        pass(egui::pos2(700.0, 530.0));
        assert!(pass(egui::pos2(700.0, 530.0)));
        assert!(!pass(egui::pos2(100.0, 100.0)));
    }
}

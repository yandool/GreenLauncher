//! One card of the instance grid: icon and name, version and loader badges, a
//! status line, and a quick launch button that shows up on hover.

use super::{ago, short_time, Face};
use crate::theme::{self, Palette};
use eframe::egui::{self, text::LayoutJob, Color32, FontId, Rect, Response, Rounding, Sense, Stroke};

/// What a card shows and how it should look right now.
pub struct CardInfo<'a> {
    pub name: &'a str,
    pub version: &'a str,
    pub loader: &'a str,
    pub last_played: u64,
    pub playtime: u64,
    pub now: u64,
    pub icon_side: f32,
    pub selected: bool,
    pub running: bool,
    pub starting: bool,
    pub show_playtime: bool,
}

pub struct CardResponse {
    pub response: Response,
    /// True when the quick launch button was pressed rather than the card itself.
    pub launch: bool,
}

pub fn card(ui: &mut egui::Ui, p: &Palette, info: &CardInfo, face: &Face) -> CardResponse {
    let side = info.icon_side;
    let size = egui::vec2(side + 184.0, side.max(64.0) + 26.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, info.selected, info.name));
    if !ui.is_rect_visible(rect) {
        return CardResponse { response, launch: false };
    }
    let painter = ui.painter().clone();
    let hot = response.hovered() || response.has_focus();
    let fill = if response.is_pointer_button_down_on() {
        theme::blend(p.field, p.accent, 0.18)
    } else if info.selected {
        theme::blend(p.field, p.accent, 0.13)
    } else if hot {
        theme::blend(p.field, p.text, 0.06)
    } else {
        p.field
    };
    painter.rect_filled(rect, Rounding::same(11.0), fill);
    let edge = if info.selected {
        Stroke::new(2.0_f32, p.accent)
    } else if hot {
        Stroke::new(1.0_f32, theme::blend(p.border, p.accent, 0.55))
    } else {
        Stroke::new(1.0_f32, p.border)
    };
    painter.rect_stroke(rect.shrink(1.0), Rounding::same(10.0), edge);

    let icon = Rect::from_min_size(egui::pos2(rect.min.x + 14.0, rect.center().y - side / 2.0), egui::vec2(side, side));
    face.paint(&painter, icon);
    if info.running {
        let dot = icon.right_bottom() - egui::vec2(1.0, 1.0);
        painter.circle_filled(dot, 6.0, p.accent);
        painter.circle_stroke(dot, 6.0, Stroke::new(2.0_f32, fill));
    }

    let left = icon.max.x + 12.0;
    let text_width = (rect.max.x - 14.0 - left).max(40.0);
    let mut job = LayoutJob::simple_singleline(info.name.to_owned(), FontId::proportional(15.0), p.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width(text_width);
    let name = ui.fonts(|f| f.layout_job(job));
    let name_h = name.size().y;
    painter.galley(egui::pos2(left, rect.min.y + 13.0), name, p.text);

    // Version and loader badges on the line below the name.
    let badge_y = rect.min.y + 13.0 + name_h + 6.0;
    let loader = ui.fonts(|f| f.layout_no_wrap(info.loader.to_owned(), FontId::proportional(10.5), p.accent));
    let loader_w = loader.size().x + 14.0;
    let max_version = (text_width - loader_w - 5.0).max(30.0);
    let mut vjob = LayoutJob::simple_singleline(info.version.to_owned(), FontId::proportional(10.5), p.muted);
    vjob.wrap = egui::text::TextWrapping::truncate_at_width((max_version - 14.0).max(10.0));
    let version = ui.fonts(|f| f.layout_job(vjob));
    let vrect = Rect::from_min_size(egui::pos2(left, badge_y), egui::vec2(version.size().x + 14.0, 19.0));
    painter.rect_filled(vrect, Rounding::same(9.5), theme::blend(fill, p.text, 0.10));
    let vpos = egui::pos2(vrect.center().x - version.size().x / 2.0, vrect.center().y - version.size().y / 2.0);
    painter.galley(vpos, version, p.muted);
    let lrect = Rect::from_min_size(egui::pos2(vrect.max.x + 5.0, badge_y), egui::vec2(loader_w, 19.0));
    painter.rect_filled(lrect, Rounding::same(9.5), theme::blend(fill, p.accent, 0.18));
    let lpos = egui::pos2(lrect.center().x - loader.size().x / 2.0, lrect.center().y - loader.size().y / 2.0);
    painter.galley(lpos, loader, p.accent);

    // Status line at the bottom.
    let status = if info.starting {
        "Starting…".to_owned()
    } else if info.running {
        "Running".to_owned()
    } else if info.last_played > 0 {
        format!("Last played {}", ago(info.last_played, info.now))
    } else {
        "Never played".to_owned()
    };
    let status_color = if info.running || info.starting { p.accent } else { p.muted };
    let meta_y = rect.max.y - 12.0 - 14.0;
    if info.running && !info.starting {
        painter.circle_filled(egui::pos2(left + 3.0, meta_y + 7.5), 3.0, p.accent);
        painter.text(egui::pos2(left + 12.0, meta_y), egui::Align2::LEFT_TOP, &status, FontId::proportional(11.5), status_color);
    } else {
        painter.text(egui::pos2(left, meta_y), egui::Align2::LEFT_TOP, &status, FontId::proportional(11.5), status_color);
    }

    // Quick launch button, only while the card is under the pointer or focused.
    let mut launch = false;
    let mut over_play = false;
    if hot && !info.running && !info.starting {
        let center = egui::pos2(rect.max.x - 24.0, rect.min.y + 24.0);
        let button = Rect::from_center_size(center, egui::vec2(26.0, 26.0));
        let play = ui.interact(button, response.id.with("launch"), Sense::click());
        let play = play.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Launch");
        over_play = play.hovered();
        let lit = play.hovered() || play.is_pointer_button_down_on();
        painter.circle_filled(center, 13.0, if lit { theme::blend(p.accent, Color32::WHITE, 0.16) } else { p.accent });
        let at = |x: f32, y: f32| center + egui::vec2(x, y);
        painter.add(egui::Shape::convex_polygon(vec![at(-3.5, -5.5), at(-3.5, 5.5), at(5.5, 0.0)], p.ink, Stroke::NONE));
        launch = play.clicked();
    }
    if !over_play {
        let mut tip = format!("{}\nMinecraft {} • {}", info.name, info.version, info.loader);
        tip.push('\n');
        tip.push_str(&status);
        if info.show_playtime {
            tip.push_str(&format!("\nPlayed {}", short_time(info.playtime)));
        }
        let response = response.on_hover_text(tip);
        return CardResponse { response, launch };
    }
    CardResponse { response, launch }
}

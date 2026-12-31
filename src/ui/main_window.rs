use super::*;

const SIDE_WIDTH: f32 = 232.0;

impl App {
    /// Actions shared by the sidebar and the context menu.
    pub(crate) fn instance_actions(&mut self, ui: &mut egui::Ui, inst: &Instance) {
        if ui.button("Edit").clicked() {
            self.open_edit(inst.id.clone());
            ui.close_menu();
        }
        if ui.button("Rename").clicked() {
            self.rename_draft = Some((inst.id.clone(), inst.name.clone()));
            ui.close_menu();
        }
        if ui.button("Change icon").clicked() {
            self.icon_picker = Some(inst.id.clone());
            ui.close_menu();
        }
        if ui.button("Change group").clicked() {
            self.group_draft = Some((inst.id.clone(), inst.group.clone()));
            ui.close_menu();
        }
        if ui.button("Open folder").clicked() {
            if let Err(e) = open_folder(inst.minecraft_dir()) {
                self.alert = Some(format!("Could not open folder: {e}"));
            }
            ui.close_menu();
        }
        if ui.button("Create shortcut").clicked() {
            self.alert = Some(match launch::create_shortcut(inst) {
                Ok(()) => "Shortcut created on the desktop.".into(),
                Err(e) => format!("Shortcut failed: {e}"),
            });
            ui.close_menu();
        }
        if ui.button("Delete").clicked() {
            self.confirm_delete = Some(inst.id.clone());
            ui.close_menu();
        }
    }

    /// The secondary actions tucked behind the side panel's More menu.
    fn more_actions(&mut self, ui: &mut egui::Ui, inst: &Instance) {
        if ui.button("Rename").clicked() {
            self.rename_draft = Some((inst.id.clone(), inst.name.clone()));
            ui.close_menu();
        }
        if ui.button("Change icon").clicked() {
            self.icon_picker = Some(inst.id.clone());
            ui.close_menu();
        }
        if ui.button("Change group").clicked() {
            self.group_draft = Some((inst.id.clone(), inst.group.clone()));
            ui.close_menu();
        }
        if ui.button("Create shortcut").clicked() {
            self.alert = Some(match launch::create_shortcut(inst) {
                Ok(()) => "Shortcut created on the desktop.".into(),
                Err(e) => format!("Shortcut failed: {e}"),
            });
            ui.close_menu();
        }
        ui.separator();
        if ui.button(RichText::new("Delete").color(theme::palette().danger)).clicked() {
            self.confirm_delete = Some(inst.id.clone());
            ui.close_menu();
        }
    }

    pub(crate) fn main_window(&mut self, ctx: &egui::Context) {
        let p = theme::palette();
        let bar = |x: f32, y: f32| egui::Frame::none().fill(p.background).inner_margin(egui::Margin::symmetric(x, y));
        egui::TopBottomPanel::top("toolbar").frame(bar(12.0, 8.0)).show(ctx, |ui| self.toolbar(ui, &p));
        egui::TopBottomPanel::bottom("status").frame(bar(14.0, 6.0)).show(ctx, |ui| self.status_bar(ui, &p));
        // Panels stack upwards, so this one sits just above the status bar.
        if self.update_waiting() {
            egui::TopBottomPanel::bottom("update").frame(bar(12.0, 6.0)).show(ctx, |ui| self.update_bar(ui, &p));
        }
        // The welcome screen has nothing to show on the side, so it gets the full width.
        if !self.instances.is_empty() {
            egui::SidePanel::right("side")
                .exact_width(SIDE_WIDTH)
                .resizable(false)
                .frame(bar(16.0, 16.0))
                .show(ctx, |ui| self.side_panel(ui, &p));
        }
        egui::CentralPanel::default().frame(bar(18.0, 16.0)).show(ctx, |ui| self.instance_grid(ui, &p));
    }

    pub(crate) fn toolbar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (logo, _) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), Sense::hover());
            egui::Image::new(&self.logo).paint_at(ui, logo);
            ui.add(egui::Label::new(RichText::new("GreenLauncher").strong().size(15.0)).selectable(false));
            ui.add_space(8.0);
            // Leave room on the right for the account chip and the three icon buttons.
            let width = (ui.available_width() - 290.0).clamp(110.0, 240.0);
            widgets::search_box(ui, p, &mut self.search, width);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let account = self.accounts.first().map(|a| a.username.as_str());
                if widgets::account_chip(ui, p, account).clicked() {
                    self.open_settings(Section::Accounts);
                }
                ui.add_space(4.0);
                if widgets::icon_button(ui, p, Icon::Settings, "Settings").clicked() {
                    self.open_settings(Section::General);
                }
                if widgets::icon_button(ui, p, Icon::Console, "Console").clicked() {
                    self.show_console("log");
                }
                self.folders_button(ui, p);
            });
        });
    }

    fn folders_button(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let folders = widgets::icon_button(ui, p, Icon::Folder, "Open folders");
        let popup = ui.make_persistent_id("folders");
        if folders.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup));
        }
        egui::popup_below_widget(ui, popup, &folders, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            ui.set_min_width(170.0);
            for (label, path) in [
                ("Instances", data::instances_dir()),
                ("Java runtimes", data::runtimes_dir()),
                ("Launcher data", data::launcher_dir()),
            ] {
                if ui.button(label).clicked() {
                    if let Err(e) = open_folder(path) {
                        self.alert = Some(format!("Could not open folder: {e}"));
                    }
                }
            }
        });
    }

    /// Running status and the selected instance on the left, total playtime on the right.
    pub(crate) fn status_bar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let total: u64 = self.instances.iter().map(|i| i.playtime_seconds).sum();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        let summary = match self.selected_instance() {
            Some(i) => {
                let mut text = format!("Minecraft {}  •  {}", i.mc_version, i.loader.label());
                if i.last_played > 0 {
                    text += &format!("  •  Last played {}", widgets::ago(i.last_played, now));
                }
                if self.settings.show_playtime {
                    text += &format!("  •  Played {}", widgets::short_time(i.playtime_seconds));
                }
                text
            }
            None => "No instance selected".into(),
        };
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.settings.show_playtime {
                    ui.label(RichText::new(format!("Total playtime {}", widgets::short_time(total))).color(p.muted).size(12.0));
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if !self.running.is_empty() {
                        let (dot, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
                        ui.painter().circle_filled(dot.center(), 3.5, p.accent);
                        ui.label(RichText::new(&self.console.status).color(p.accent).size(12.0));
                        ui.add_space(4.0);
                    }
                    ui.add(egui::Label::new(RichText::new(summary).color(p.muted).size(12.0)).truncate());
                });
            });
        });
    }

    /// Large icon, key facts and the main actions for the selected instance.
    pub(crate) fn side_panel(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let selected = self.selected_instance();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let Some(inst) = selected else {
                ui.add_space(48.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("No instance selected").strong().size(13.5));
                    ui.add_space(2.0);
                    ui.label(RichText::new("Pick one from the list to launch it.").color(p.muted).size(12.0));
                });
                return;
            };
            let busy = self.running.contains_key(&inst.id);
            let started = self.started.contains_key(&inst.id);
            ui.vertical_centered(|ui| {
                let (icon, response) = ui.allocate_exact_size(egui::vec2(76.0, 76.0), Sense::click());
                let face = self.face_of(ui.ctx(), &inst);
                face.paint(ui.painter(), icon);
                if response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Change icon").clicked() {
                    self.icon_picker = Some(inst.id.clone());
                }
                ui.add_space(8.0);
                ui.add(egui::Label::new(RichText::new(&inst.name).strong().size(15.0)).wrap());
                ui.add_space(8.0);
                let vgal = ui.painter().layout_no_wrap(inst.mc_version.clone(), egui::FontId::proportional(11.0), p.muted);
                let lgal = ui.painter().layout_no_wrap(inst.loader.label().to_owned(), egui::FontId::proportional(11.0), p.accent);
                let (vw, lw, h, gap) = (vgal.size().x + 16.0, lgal.size().x + 16.0, 21.0, 6.0);
                let (row, _) = ui.allocate_exact_size(egui::vec2(vw + gap + lw, h), Sense::hover());
                let vr = egui::Rect::from_min_size(row.min, egui::vec2(vw, h));
                let lr = egui::Rect::from_min_size(egui::pos2(vr.max.x + gap, row.min.y), egui::vec2(lw, h));
                let painter = ui.painter();
                painter.rect_filled(vr, Rounding::same(h / 2.0), theme::blend(p.background, p.text, 0.10));
                painter.rect_filled(lr, Rounding::same(h / 2.0), theme::blend(p.background, p.accent, 0.18));
                let vpos = egui::pos2(vr.center().x - vgal.size().x / 2.0, vr.center().y - vgal.size().y / 2.0);
                painter.galley(vpos, vgal, p.muted);
                let lpos = egui::pos2(lr.center().x - lgal.size().x / 2.0, lr.center().y - lgal.size().y / 2.0);
                painter.galley(lpos, lgal, p.accent);
                ui.add_space(8.0);
                let mut meta = if inst.last_played > 0 {
                    format!("Last played {}", widgets::ago(inst.last_played, now))
                } else {
                    "Never played".to_owned()
                };
                if self.settings.show_playtime {
                    meta += &format!("  •  Played {}", widgets::short_time(inst.playtime_seconds));
                }
                ui.add(egui::Label::new(RichText::new(meta).color(p.muted).size(12.0)).wrap());
            });
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                let width = ui.available_width();
                if !busy {
                    let launch = widgets::accent_button(ui, p, "▶  Launch", width, 40.0, 14.5).on_hover_text("Launch this instance (Enter)");
                    if launch.clicked() {
                        self.launch(&inst.id);
                    }
                } else if started {
                    let (row, _) = ui.allocate_exact_size(egui::vec2(width, 24.0), Sense::hover());
                    let painter = ui.painter();
                    painter.circle_filled(egui::pos2(row.min.x + 5.0, row.center().y), 4.0, p.accent);
                    painter.text(
                        egui::pos2(row.min.x + 16.0, row.center().y),
                        egui::Align2::LEFT_CENTER,
                        "Running",
                        egui::FontId::proportional(14.0),
                        p.accent,
                    );
                    let stop = egui::Button::new(RichText::new("Stop game").color(p.danger).size(13.0));
                    if ui.add_sized([width, 34.0], stop).clicked() {
                        self.kill(&inst.id);
                    }
                } else {
                    ui.allocate_ui_with_layout(egui::vec2(width, 40.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.spinner();
                        ui.label(RichText::new("Starting…").color(p.accent).size(14.0));
                    });
                }
                ui.add_space(2.0);
                let gap = 6.0;
                let bw = ((width - 2.0 * gap) / 3.0).max(40.0);
                let more_id = ui.make_persistent_id("instance-more");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    let button = |ui: &mut egui::Ui, label: &str| ui.add_sized([bw, 32.0], egui::Button::new(RichText::new(label).size(12.5)));
                    if button(ui, "Edit").on_hover_text("Mods, worlds, notes and instance settings").clicked() {
                        self.open_edit(inst.id.clone());
                    }
                    if button(ui, "Folder").on_hover_text("Open the game folder").clicked() {
                        if let Err(e) = open_folder(inst.minecraft_dir()) {
                            self.alert = Some(format!("Could not open folder: {e}"));
                        }
                    }
                    let more = button(ui, "More  …").on_hover_text("Rename, change icon, create shortcut, delete…");
                    if more.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(more_id));
                    }
                    egui::popup_below_widget(ui, more_id, &more, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                        ui.set_min_width(150.0);
                        self.more_actions(ui, &inst);
                    });
                });
            });
        });
    }

    pub(crate) fn instance_grid(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if self.instances.is_empty() {
            self.empty_state(ui, p);
            return;
        }
        let query = self.search.trim().to_lowercase();
        let mut visible: Vec<Instance> = self
            .instances
            .iter()
            .filter(|i| query.is_empty() || [&i.name, &i.mc_version, &i.loader.label().to_string()].iter().any(|s| s.to_lowercase().contains(&query)))
            .cloned()
            .collect();
        // Groups in order, ungrouped last.
        let sort = self.settings.sort_by;
        visible.sort_by_key(|i| {
            // Most recent and most played come first, so those numbers are reversed.
            let rank = match sort {
                SortBy::Name => 0,
                SortBy::LastPlayed => u64::MAX - i.last_played,
                SortBy::Playtime => u64::MAX - i.playtime_seconds,
            };
            (i.group.is_empty(), i.group.to_lowercase(), i.group.clone(), rank, widgets::natural_key(&i.name))
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Your instances").strong().size(20.0));
            ui.add_space(2.0);
            let count = if query.is_empty() {
                let n = self.instances.len();
                format!("{n} instance{}", if n == 1 { "" } else { "s" })
            } else {
                format!("{} of {}", visible.len(), self.instances.len())
            };
            ui.label(RichText::new(count).color(p.muted).size(12.5));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let add = widgets::accent_button(ui, p, "+  Add instance", 0.0, 34.0, 13.5).on_hover_text("Create a new instance (Ctrl+N)");
                if add.clicked() {
                    self.open_create();
                }
            });
        });
        ui.add_space(14.0);
        if visible.is_empty() {
            self.no_matches(ui, p);
            return;
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for members in visible.chunk_by(|a, b| a.group == b.group) {
                let group = &members[0].group;
                let name = if group.is_empty() { "Ungrouped" } else { group.as_str() };
                // A search always shows its matches, even inside folded groups.
                let open = !query.is_empty() || !self.collapsed.contains(group);
                if widgets::group_header(ui, p, name, open, members.len()).clicked() && !self.collapsed.remove(group) {
                    self.collapsed.insert(group.clone());
                }
                if !open {
                    continue;
                }
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
                    for inst in members {
                        self.instance_card(ui, p, inst, now);
                    }
                });
                ui.add_space(10.0);
            }
        });
    }

    fn instance_card(&mut self, ui: &mut egui::Ui, p: &Palette, inst: &Instance, now: u64) {
        let selected = self.selected.as_deref() == Some(&inst.id);
        let running = self.running.contains_key(&inst.id);
        let starting = running && !self.started.contains_key(&inst.id);
        let face = self.face_of(ui.ctx(), inst);
        let info = widgets::CardInfo {
            name: &inst.name,
            version: &inst.mc_version,
            loader: inst.loader.label(),
            last_played: inst.last_played,
            playtime: inst.playtime_seconds,
            now,
            icon_side: looks::icon_side(self.settings.tile_size),
            selected,
            running,
            starting,
            show_playtime: self.settings.show_playtime,
        };
        let result = widgets::card(ui, p, &info, &face);
        if result.launch {
            self.selected = Some(inst.id.clone());
            self.launch(&inst.id);
        } else if result.response.clicked() || result.response.secondary_clicked() {
            self.selected = Some(inst.id.clone());
        }
        if result.response.double_clicked() && !running {
            self.launch(&inst.id);
        }
        result.response.context_menu(|ui| {
            if !running && ui.button("Launch").clicked() {
                self.launch(&inst.id);
                ui.close_menu();
            }
            if running && ui.button("Kill").clicked() {
                self.kill(&inst.id);
                ui.close_menu();
            }
            ui.separator();
            self.instance_actions(ui, inst);
        });
    }

    /// Friendly first-run screen shown when there are no instances at all.
    fn empty_state(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let logo = self.logo.clone();
        ui.vertical_centered(|ui| {
            ui.add_space(84.0);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(72.0, 72.0), Sense::hover());
            egui::Image::new(&logo).paint_at(ui, rect);
            ui.add_space(18.0);
            ui.label(RichText::new("Welcome to GreenLauncher").strong().size(22.0));
            ui.add_space(6.0);
            ui.label(RichText::new("Create your first instance to download Minecraft and start playing.").color(p.muted).size(13.5));
            ui.add_space(18.0);
            if widgets::accent_button(ui, p, "+  Create your first instance", 0.0, 40.0, 14.0).clicked() {
                self.open_create();
            }
            ui.add_space(14.0);
            ui.label(RichText::new("Versions, Java and mod loaders are set up for you.").color(p.muted).size(12.0));
        });
    }

    /// Shown when a search hides every instance.
    fn no_matches(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let query = self.search.trim().to_owned();
        ui.vertical_centered(|ui| {
            ui.add_space(60.0);
            ui.label(RichText::new("No instances found").strong().size(16.0));
            ui.add_space(4.0);
            ui.label(RichText::new(format!("Nothing matches \"{query}\".")).color(p.muted).size(13.0));
            ui.add_space(12.0);
            if ui.button("Clear search").clicked() {
                self.search.clear();
            }
        });
    }
}

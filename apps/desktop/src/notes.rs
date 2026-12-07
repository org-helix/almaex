//! Notes, in three columns like Obsidian: folders (with Recent and the trash), the notes of
//! the selected place by date (list or cards), and the open note. Right-click for actions; drag
//! a note onto a folder to move it.

use crate::api::{self, Client, Pending};
use crate::app::{Env, NoteFont};
use crate::drawing;
use crate::editor::{self, Segment};
use crate::i18n::tr;
use crate::media;
use crate::model::{Folder, FolderContent, Note, NoteGraph, NoteSummary, TrashedNote};
use crate::motion;
use crate::note_list;
use crate::rules;
use crate::tf;
use crate::theme::{self, pal};
use crate::ui::{self, Action, Load};
use eframe::egui::{self, CornerRadius, Margin, Rect, RichText, Sense, vec2};
use lucide_icons::Icon;
use serde_json::{Value, json};

struct FolderDrag(String);

const COLUMN_GAP: f32 = 12.0;
const COLUMN_INSET: f32 = 6.0;

#[derive(Clone, Copy)]
struct ColumnDrag {
    pane: u8,
    grab_x: f32,
}

/// A change sent to the server once confirmed.
type Work = Box<dyn FnOnce(&Client) -> api::Result<Value> + Send>;

#[derive(Clone, PartialEq)]
enum Place {
    Folder(Option<String>),
    Recent,
    Trash,
}

enum Prompt {
    NewFolder(Option<String>),
    RenameFolder(String),
    RenameNote(String),
}

struct Open {
    id: String,
    title: String,
    segments: Vec<Segment>,
    load: Load<Note>,
    /// When the last unsaved change was made.
    dirty_since: Option<f64>,
    /// When the last local change was made, and when the last check for changes made
    /// elsewhere (another device) was sent.
    edited: f64,
    checked: f64,
    saving: Action,
    failed: bool,
    editor: editor::Editor,
    /// An image being chosen and sent, to go after text segment n (None: the choice was cancelled).
    adding_image: Option<(usize, Pending<Option<String>>)>,
}

pub struct Notes {
    started: bool,
    last_frame: u64,
    place: Place,
    folders: Load<Vec<Folder>>,
    expanded: std::collections::HashSet<String>,
    content: Load<FolderContent>,
    recent: Load<Vec<NoteSummary>>,
    trash: Load<Vec<TrashedNote>>,
    open: Option<Open>,
    /// Distraction-free writing, without the navigation, folders or notes list.
    fullscreen: bool,
    normal_editor_rect: Option<egui::Rect>,
    fullscreen_editor_shown: bool,
    editor_scroll: f32,
    restore_editor_scroll: Option<f32>,
    action: Action,
    created: Option<Pending<Note>>,
    prompt: Option<(Prompt, String)>,
    confirm: Option<(String, Work)>,
    /// A [[link]] clicked: its title, and the note it names once found.
    following: Option<(String, Pending<Value>)>,
    images: media::Images,
    /// Every note's title, read again each time a [[link]] is started, to suggest them.
    titles: Load<NoteGraph>,
    linking: bool,
    /// The lifted column, kept above its neighbours until it settles.
    column_drag: Option<ColumnDrag>,
}

impl Default for Notes {
    fn default() -> Self {
        Notes {
            started: false,
            last_frame: 0,
            place: Place::Folder(None),
            folders: Load::default(),
            expanded: Default::default(),
            content: Load::default(),
            recent: Load::default(),
            trash: Load::default(),
            open: None,
            fullscreen: false,
            normal_editor_rect: None,
            fullscreen_editor_shown: false,
            editor_scroll: 0.0,
            restore_editor_scroll: None,
            action: Action::default(),
            created: None,
            prompt: None,
            confirm: None,
            following: None,
            images: media::Images::default(),
            titles: Load::default(),
            linking: false,
            column_drag: None,
        }
    }
}

impl Notes {
    /// Everything is read again on the next frame (after an Undo, for instance).
    pub fn reload_all(&mut self) {
        self.started = false;
    }

    fn fullscreen_progress(&self, ctx: &egui::Context) -> f32 {
        crate::motion::fade(
            ctx,
            egui::Id::unique("note-fullscreen"),
            self.fullscreen && self.open.is_some(),
            0.24,
        )
    }

    pub fn note_fullscreen(&self, ctx: &egui::Context) -> bool {
        let progress = self.fullscreen_progress(ctx);
        self.open.is_some() && (self.fullscreen || progress > 0.0)
    }

    fn reload(&mut self, ctx: &egui::Context, client: &Client) {
        self.folders.cached(ctx, client, "/api/folders");
        match &self.place {
            Place::Folder(id) => {
                let path = format!("/api/folders/{}", id.as_deref().unwrap_or("root"));
                self.content.cached(ctx, client, &path);
            }
            Place::Recent => self.recent.cached(ctx, client, "/api/notes/recent"),
            Place::Trash => self.trash.cached(ctx, client, "/api/trash"),
        }
    }

    fn refresh_open(&mut self, ctx: &egui::Context, client: &Client) {
        let Some(open) = &mut self.open else { return };
        if open.load.loading()
            || open.dirty_since.is_some()
            || open.saving.busy()
            || open.adding_image.is_some()
            || open.editor.canvas.is_some()
        {
            return;
        }
        let path = format!("/api/notes/{}", open.id);
        open.load.cached(ctx, client, &path);
    }

    fn run(
        &mut self,
        ctx: &egui::Context,
        client: &Client,
        work: impl FnOnce(&Client) -> api::Result<Value> + Send + 'static,
    ) {
        let c = client.clone();
        self.action.start(api::spawn(ctx, move || work(&c)));
    }

    pub fn open_note(&mut self, ctx: &egui::Context, client: &Client, id: &str) {
        if self.open.as_ref().is_some_and(|o| o.id == id) {
            return;
        }
        self.flush(ctx, client);
        self.editor_scroll = 0.0;
        self.restore_editor_scroll = Some(0.0);
        let path = format!("/api/notes/{id}");
        let mut load = Load::default();
        load.cached(ctx, client, &path);
        self.open = Some(Open {
            id: id.to_owned(),
            title: String::new(),
            segments: Vec::new(),
            load,
            dirty_since: None,
            edited: f64::NEG_INFINITY,
            checked: 0.0,
            saving: Action::default(),
            failed: false,
            editor: editor::Editor::default(),
            adding_image: None,
        });
    }

    /// Sends the open note's unsaved changes now (before switching note or section).
    fn flush(&mut self, ctx: &egui::Context, client: &Client) {
        let Some(open) = &mut self.open else { return };
        if open.dirty_since.take().is_some() {
            let body = json!({ "title": open.title, "blocks": editor::blocks(&open.segments) });
            let c = client.clone();
            let path = format!("/api/notes/{}", open.id);
            open.saving
                .start(api::spawn(ctx, move || c.patch(&path, &body)));
        }
    }

    /// When the window closes: the last changes are sent, and waited for.
    pub fn save_before_exit(&mut self, client: &Client) {
        let Some(open) = &mut self.open else { return };
        if open.dirty_since.take().is_some() {
            let body = json!({ "title": open.title, "blocks": editor::blocks(&open.segments) });
            let _ = client.patch::<Value>(&format!("/api/notes/{}", open.id), &body);
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, env: &mut Env) {
        let ctx = ui.ctx().clone();
        let client = env.client.clone();
        let frame = ctx.cumulative_frame_nr();
        let returned = self.last_frame > 0 && frame > self.last_frame + 1;
        self.last_frame = frame;
        if returned {
            self.column_drag = None;
        }
        if !self.started {
            self.started = true;
            self.reload(&ctx, &client);
            // Development: HELIX_NOTE opens that note (for screenshots).
            if self.open.is_none()
                && let Ok(id) = std::env::var("HELIX_NOTE")
            {
                self.open_note(&ctx, &client, &id);
            }
        } else if returned {
            self.reload(&ctx, &client);
            self.refresh_open(&ctx, &client);
        }
        self.folders.poll();
        self.content.poll();
        self.recent.poll();
        self.trash.poll();
        if let Some(result) = self.action.poll() {
            if let Err(e) = result {
                env.toast(&ctx, e.message(), None);
            }
            self.reload(&ctx, &client);
        }
        if let Some(Ok(note)) = self.created.as_ref().and_then(Pending::poll) {
            self.created = None;
            self.reload(&ctx, &client);
            self.open_note(&ctx, &client, &note.id);
        }
        self.autosave(&ctx, &client);
        if let Some((title, pending)) = &self.following
            && let Some(result) = pending.poll()
        {
            let title = title.clone();
            self.following = None;
            match result.map(|v| v["id"].as_str().map(str::to_owned)) {
                Ok(Some(id)) => self.open_note(&ctx, &client, &id),
                Ok(None) | Err(api::ApiError::Status(404, _)) => env.toast(
                    &ctx,
                    tf!("Aucune note « {} »", "No note titled “{}”", title),
                    None,
                ),
                Err(e) => env.toast(&ctx, e.message(), None),
            }
        }

        if self.open.is_none() {
            self.fullscreen = false;
        }
        if self.note_fullscreen(&ctx) {
            self.column_drag = None;
            let full = ui.available_rect_before_wrap();
            let normal = self.normal_editor_rect.unwrap_or(full);
            let rect = normal.lerp_towards(&full, self.fullscreen_progress(&ctx));
            let mut editor = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("fullscreen-editor")
                    .max_rect(rect),
            );
            editor.set_clip_rect(ui.clip_rect().intersect(rect));
            self.fullscreen_editor_shown = true;
            self.editor(&mut editor, env);
            self.dialogs(&ctx, &client);
            return;
        }
        if std::mem::take(&mut self.fullscreen_editor_shown) {
            self.restore_editor_scroll = Some(self.editor_scroll);
        }

        crate::brand::section_hero(
            ui,
            tr("Notes", "Notes"),
            tr("Vos notes,", "Your notes,"),
            tr("bien rangées.", "neatly kept."),
        );
        self.columns(ui, env);
        self.dialogs(&ctx, &client);
    }

    fn columns(&mut self, ui: &mut egui::Ui, env: &mut Env) {
        let ctx = ui.ctx().clone();
        let bounds = ui.available_rect_before_wrap();
        let ids = [0_u8, 1, 2].map(|pane| ui.scope_id().with(("notes-column", pane)));
        let height = bounds.height();
        let mut widths = env.settings.notes_widths;
        let fixed = widths[0] + widths[1];
        let total = bounds.width() - 2.0 * COLUMN_GAP;
        // A narrow window narrows the folders and the list; the note keeps room to write.
        let k = ((total - 320.0) / fixed).clamp(0.4, 1.0);
        let sizes = [widths[0] * k, widths[1] * k, (total - fixed * k).max(200.0)];

        for (pane, id) in (0_u8..).zip(ids) {
            let grip = id.with("grip");
            if ctx.drag_started_id() == Some(grip)
                && let Some(response) = ctx.read_response(grip)
                && let Some(press) = ctx.input(|i| i.pointer.press_origin())
            {
                self.column_drag = Some(ColumnDrag {
                    pane,
                    grab_x: press.x - response.rect.left() + COLUMN_INSET,
                });
            }
        }

        let mut order = env.settings.notes_order;
        let mut following_pointer = None;
        if let Some(drag) = self.column_drag {
            let id = ids[drag.pane as usize];
            let active = ctx.is_being_dragged(id.with("grip"));
            let released = ctx.drag_stopped_id() == Some(id.with("grip"))
                && ctx.input(|i| i.pointer.any_released());
            if (active || released)
                && let Some(pointer) = ctx.pointer_interact_pos()
            {
                let x = pointer.x - drag.grab_x - bounds.left();
                order = column_order_at(order, sizes, drag.pane, x);
                motion::glide(&ctx, id, x, motion::PANEL, true);
                if active {
                    following_pointer = Some((drag.pane, x));
                } else {
                    env.settings.notes_order = order;
                }
            }
        }

        let mut rects = [Rect::NOTHING; 3];
        let mut x = 0.0;
        let mut moving = false;
        for (slot, pane) in order.into_iter().enumerate() {
            let index = pane as usize;
            let width = sizes[index];
            let left = match following_pointer {
                Some((dragged, pointer_x)) if dragged == pane => pointer_x,
                _ => motion::glide(
                    &ctx,
                    ids[index],
                    x,
                    motion::PANEL,
                    self.column_drag.is_none(),
                ),
            };
            moving |= (left - x).abs() > 0.01;
            rects[index] = Rect::from_min_size(bounds.min + vec2(left, 0.0), vec2(width, height));
            x += width;
            if let Some(&next) = order.get(slot + 1) {
                if following_pointer.is_none() {
                    let gap =
                        Rect::from_min_size(bounds.min + vec2(x, 0.0), vec2(COLUMN_GAP, height));
                    let mut splitter = ui.new_child(
                        egui::UiBuilder::new()
                            .id_salt(("notes-splitter", slot))
                            .max_rect(gap),
                    );
                    let delta = ui::splitter(&mut splitter, height) / k;
                    // The folders or the list next to the gap change; the note takes the rest.
                    if pane != 2 {
                        widths[index] += delta;
                    } else {
                        widths[next as usize] -= delta;
                    }
                }
                x += COLUMN_GAP;
            }
        }
        env.settings.notes_widths = [widths[0].clamp(160.0, 420.0), widths[1].clamp(220.0, 520.0)];

        let mut draw_order = order;
        draw_order.sort_by_key(|&pane| self.column_drag.is_some_and(|drag| drag.pane == pane));
        for pane in draw_order {
            let index = pane as usize;
            column(ui, rects[index], ids[index], pane, |ui| match pane {
                0 => self.places(ui, env),
                1 => self.list(ui, env),
                _ => {
                    self.normal_editor_rect = Some(ui.available_rect_before_wrap());
                    self.editor(ui, env);
                }
            });
        }
        if following_pointer.is_none() && !moving {
            self.column_drag = None;
        }
        ui.advance_cursor_after_rect(Rect::from_min_size(bounds.min, vec2(x, height)));
    }

    /// Saves the open note 0.8 s after its last change; runs on every frame, whatever the
    /// section on screen.
    pub fn autosave(&mut self, ctx: &egui::Context, client: &Client) {
        let now = ctx.input(|i| i.time);
        let Some(open) = &mut self.open else { return };
        if let Some(result) = open.saving.poll() {
            open.failed = result.is_err();
            if result.is_ok() && open.dirty_since.is_none() {
                // The list shows the new title and preview.
                self.reload(ctx, client);
                return;
            }
        }
        if let Some(since) = open.dirty_since {
            if now - since > 0.8 && !open.saving.busy() {
                self.flush(ctx, client);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(300));
            }
        }
    }

    // ── Column 1: places ────────────────────────────────────────────────────

    fn places(&mut self, ui: &mut egui::Ui, env: &mut Env) {
        let ctx = ui.ctx().clone();
        let client = env.client.clone();
        header(
            ui,
            tr("Dossiers", "Folders"),
            |_| {},
            |ui| {
                if theme::icon_button(ui, Icon::FolderPlus, tr("Nouveau dossier", "New folder"))
                    .clicked()
                {
                    let parent = match &self.place {
                        Place::Folder(id) => id.clone(),
                        _ => None,
                    };
                    self.prompt = Some((Prompt::NewFolder(parent), String::new()));
                }
            },
        );
        ui.add_space(8.0);
        let mut go = None;
        let root = ui::row(
            ui,
            Icon::Inbox,
            tr("Notes", "Notes"),
            "",
            self.place == Place::Folder(None),
        );
        if root.clicked() {
            go = Some(Place::Folder(None));
        }
        if ui::row(
            ui,
            Icon::Clock,
            tr("Récentes", "Recent"),
            "",
            self.place == Place::Recent,
        )
        .clicked()
        {
            go = Some(Place::Recent);
        }
        self.drop_target(&ctx, &client, &root, None);
        let folders = self.folders.data.clone().unwrap_or_default();
        if !folders.is_empty() {
            ui.add_space(12.0);
            ui.label(theme::eyebrow(tr("Mes dossiers", "My folders")));
        }
        egui::ScrollArea::vertical().id_salt("folders").max_height(ui.available_height() - 48.0).show(ui, |ui| {
            let mut ancestors = Vec::<f32>::new();
            for (folder, depth) in tree(&folders) {
                ancestors.truncate(depth);
                let opacity = ancestors.last().copied().unwrap_or(1.0);
                let open = self.expanded.contains(&folder.id);
                let openness = if crate::motion::enabled() {
                    ctx.animate_bool_with_time(ui.scope_id().with(&folder.id), open, 0.16)
                } else if open {
                    1.0
                } else {
                    0.0
                };
                ancestors.push(opacity * openness);
                if opacity == 0.0 {
                    continue;
                }
                ui.scope(|ui| {
                    ui.multiply_opacity(opacity);
                    let selected = self.place == Place::Folder(Some(folder.id.clone()));
                    let parent = folders.iter().any(|child| child.parent_id.as_deref() == Some(&folder.id));
                    let (resp, toggled) = folder_row(ui, &folder.name, depth, parent.then_some(open), selected);
                    if toggled && !self.expanded.remove(&folder.id) {
                        self.expanded.insert(folder.id.clone());
                    }
                    if resp.dragged() {
                        resp.dnd_set_drag_payload(FolderDrag(folder.id.clone()));
                    }
                    if resp.clicked() {
                        go = Some(Place::Folder(Some(folder.id.clone())));
                    }
                    self.drop_target(&ctx, &client, &resp, Some(folder.id.clone()));
                    resp.context_menu(|ui| {
                        if ui.button(tr("Renommer", "Rename")).clicked() {
                            self.prompt = Some((Prompt::RenameFolder(folder.id.clone()), folder.name.clone()));
                            ui.close();
                        }
                        if ui.button(tr("Nouveau sous-dossier", "New subfolder")).clicked() {
                            self.prompt = Some((Prompt::NewFolder(Some(folder.id.clone())), String::new()));
                            ui.close();
                        }
                        if ui.button(tr("Supprimer", "Delete")).clicked() {
                            let id = folder.id.clone();
                            self.confirm = Some((
                                tf!("Supprimer le dossier « {} » ? Ses notes iront dans la corbeille.", "Delete the folder “{}”? Its notes go to the trash.", folder.name),
                                Box::new(move |c: &Client| c.delete(&format!("/api/folders/{id}"))),
                            ));
                            ui.close();
                        }
                    });
                });
            }
        });
        ui.separator();
        if ui::row(
            ui,
            Icon::Trash,
            tr("Corbeille", "Trash"),
            "",
            self.place == Place::Trash,
        )
        .clicked()
        {
            go = Some(Place::Trash);
        }
        if let Some(place) = go {
            self.place = place;
            self.reload(&ctx, &client);
        }
    }

    /// A folder row takes notes dragged onto it.
    fn drop_target(
        &mut self,
        ctx: &egui::Context,
        client: &Client,
        resp: &egui::Response,
        folder: Option<String>,
    ) {
        if let Some(note) = resp.dnd_release_payload::<String>() {
            let id = (*note).clone();
            let body = json!({ "folderId": folder });
            self.run(ctx, client, move |c| {
                c.patch(&format!("/api/notes/{id}"), &body)
            });
        }
        if let Some(source) = resp.dnd_release_payload::<FolderDrag>()
            && folder.as_deref() != Some(source.0.as_str())
        {
            if let Some(parent) = &folder {
                self.expanded.insert(parent.clone());
            }
            let id = source.0.clone();
            self.run(ctx, client, move |c| {
                c.patch(
                    &format!("/api/folders/{id}"),
                    &json!({ "parentId": folder }),
                )
            });
        }
        if resp.dnd_hover_payload::<String>().is_some()
            || resp.dnd_hover_payload::<FolderDrag>().is_some()
        {
            resp.ctx.layer_painter(resp.layer_id).rect_stroke(
                resp.rect,
                CornerRadius::same(8),
                egui::Stroke::new(2.0, pal().ring),
                egui::StrokeKind::Inside,
            );
        }
    }

    // ── Column 2: notes ─────────────────────────────────────────────────────

    fn list(&mut self, ui: &mut egui::Ui, env: &mut Env) {
        let ctx = ui.ctx().clone();
        let client = env.client.clone();
        let (title, loading, error) = match &self.place {
            Place::Recent => (
                tr("Récentes", "Recent").to_owned(),
                self.recent.loading(),
                self.recent.error.clone(),
            ),
            Place::Trash => (
                tr("Corbeille", "Trash").to_owned(),
                self.trash.loading(),
                self.trash.error.clone(),
            ),
            Place::Folder(None) => (
                tr("Notes", "Notes").to_owned(),
                self.content.loading(),
                self.content.error.clone(),
            ),
            Place::Folder(Some(_)) => (
                self.content
                    .data
                    .as_ref()
                    .and_then(|c| c.folder.as_ref())
                    .map(|f| f.name.clone())
                    .unwrap_or_default(),
                self.content.loading(),
                self.content.error.clone(),
            ),
        };
        let notes_empty_before = match &self.place {
            Place::Recent => self.recent.data.is_none(),
            Place::Trash => self.trash.data.is_none(),
            Place::Folder(_) => self.content.data.is_none(),
        };
        let notes: Vec<NoteSummary> = match &self.place {
            Place::Recent => self.recent.data.clone().unwrap_or_default(),
            Place::Trash => Vec::new(),
            Place::Folder(_) => self
                .content
                .data
                .as_ref()
                .map(|c| c.notes.clone())
                .unwrap_or_default(),
        };
        let trash = self.place == Place::Trash;
        let grid = env.settings.notes_grid;
        let mut toggle_grid = false;
        header(
            ui,
            &title,
            |ui| {
                let (glyph, tip) = if grid {
                    (Icon::List, tr("Liste", "List"))
                } else {
                    (Icon::LayoutGrid, tr("Grille", "Grid"))
                };
                toggle_grid = !trash && theme::icon_button(ui, glyph, tip).clicked();
            },
            |ui| {
                if !trash
                    && theme::icon_button(ui, Icon::Plus, tr("Nouvelle note", "New note")).clicked()
                {
                    let folder = match &self.place {
                        Place::Folder(id) => id.clone(),
                        _ => None,
                    };
                    let c = client.clone();
                    self.created = Some(api::spawn(&ctx, move || {
                        c.post("/api/notes", &json!({ "folderId": folder }))
                    }));
                }
            },
        );
        if toggle_grid {
            env.settings.notes_grid = !grid;
        }
        ui.vertical_centered(|ui| {
            // Only the first load shows; a refresh after a save stays quiet.
            if loading && notes_empty_before {
                ui.spinner();
            } else {
                let n = if trash {
                    self.trash.data.as_ref().map_or(0, Vec::len)
                } else {
                    notes.len()
                };
                let label = if n > 1 {
                    tf!("{n} notes", "{n} notes")
                } else {
                    tf!("{n} note", "{n} note")
                };
                ui.label(theme::eyebrow(label));
            }
        });
        ui::error(ui, &error);
        ui.add_space(4.0);

        if trash {
            self.trash_list(ui, &ctx, &client);
            return;
        }
        // The folder's own subfolders come first, as in a file manager.
        let subfolders: Vec<Folder> = match &self.place {
            Place::Folder(Some(id)) => self
                .folders
                .data
                .iter()
                .flatten()
                .filter(|f| f.parent_id.as_ref() == Some(id))
                .cloned()
                .collect(),
            _ => Vec::new(),
        };
        let today = chrono::Local::now().date_naive();
        let open_id = self.open.as_ref().map(|o| o.id.clone());
        let mut open = None;
        let mut go = None;
        egui::ScrollArea::vertical()
            .id_salt("notes")
            .show(ui, |ui| {
                for folder in &subfolders {
                    let resp = folder_row(ui, &folder.name, 0, None, false).0;
                    if resp.clicked() {
                        go = Some(folder.id.clone());
                    }
                    self.drop_target(&ctx, &client, &resp, Some(folder.id.clone()));
                }
                if notes.is_empty() && subfolders.is_empty() && !loading {
                    ui.add_space(24.0);
                    ui.vertical_centered(|ui| {
                        ui.label(theme::muted(tr(
                            "Rien ici pour l’instant. Créez une note avec +.",
                            "Nothing here yet. Create a note with +.",
                        )));
                    });
                }
                let gap = 12.0;
                let available = ui.available_width();
                let columns = (((available + gap) / (136.0 + gap)).floor() as usize).max(1);
                let width = (available - gap * (columns - 1) as f32) / columns as f32;
                for group in note_list::group(&notes, today) {
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(group.title)
                            .family(theme::semibold())
                            .color(pal().text),
                    );
                    ui.add_space(2.0);
                    let selected = |note: &NoteSummary| open_id.as_deref() == Some(&note.id);
                    if grid {
                        for row in group.notes.chunks(columns) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for note in row.iter().map(|&i| &notes[i]) {
                                    let date = note_list::date_label(&note.updated_at, today);
                                    let resp =
                                        note_list::card(ui, note, &date, selected(note), width)
                                            .on_hover_text(note_list::title_of(note));
                                    if self.note_actions(&resp, env, note) {
                                        open = Some(note.id.clone());
                                    }
                                }
                            });
                        }
                    } else {
                        for (position, note) in group.notes.iter().map(|&i| &notes[i]).enumerate() {
                            if position > 0 {
                                ui.separator();
                            }
                            let date = note_list::date_label(&note.updated_at, today);
                            let resp = note_list::row(ui, note, &date, selected(note));
                            if self.note_actions(&resp, env, note) {
                                open = Some(note.id.clone());
                            }
                        }
                    }
                }
            });
        if let Some(id) = go {
            if let Place::Folder(Some(parent)) = &self.place {
                self.expanded.insert(parent.clone());
            }
            self.place = Place::Folder(Some(id));
            self.reload(&ctx, &client);
        }
        if let Some(id) = open {
            self.open_note(&ctx, &client, &id);
        }
    }

    /// A note in the list or the gallery can be dragged and has a menu: true when clicked.
    fn note_actions(&mut self, resp: &egui::Response, env: &mut Env, note: &NoteSummary) -> bool {
        drag_note(resp, note, note_list::title_of(note));
        self.note_menu(resp, env, note);
        resp.clicked()
    }

    fn note_menu(&mut self, resp: &egui::Response, env: &mut Env, note: &NoteSummary) {
        let ctx = resp.ctx.clone();
        let client = env.client.clone();
        resp.context_menu(|ui| {
            if ui.button(tr("Renommer", "Rename")).clicked() {
                self.prompt = Some((Prompt::RenameNote(note.id.clone()), note.title.clone()));
                ui.close();
            }
            let pin = if note.pinned {
                tr("Ne plus épingler", "Unpin")
            } else {
                tr("Épingler en haut", "Pin to the top")
            };
            if ui.button(pin).clicked() {
                let (id, pinned) = (note.id.clone(), !note.pinned);
                self.run(&ctx, &client, move |c| {
                    c.patch(&format!("/api/notes/{id}"), &json!({ "pinned": pinned }))
                });
                ui.close();
            }
            ui.menu_button(tr("Déplacer vers", "Move to"), |ui| {
                let mut targets = vec![(
                    None,
                    tr("Notes (sans dossier)", "Notes (no folder)").to_owned(),
                    0,
                )];
                let folders = self.folders.data.clone().unwrap_or_default();
                targets.extend(
                    tree(&folders)
                        .into_iter()
                        .map(|(f, d)| (Some(f.id.clone()), f.name.clone(), d)),
                );
                for (target, name, depth) in targets {
                    let label = format!("{}{}", "   ".repeat(depth), name);
                    if ui
                        .add_enabled(target != note.folder_id, egui::Button::new(label))
                        .clicked()
                    {
                        let id = note.id.clone();
                        self.run(&ctx, &client, move |c| {
                            c.patch(&format!("/api/notes/{id}"), &json!({ "folderId": target }))
                        });
                        ui.close();
                    }
                }
            });
            if ui
                .button(tr("Exporter en Markdown…", "Export as Markdown…"))
                .clicked()
            {
                self.export(&client, &note.id);
                ui.close();
            }
            if ui
                .button(tr("Exporter en PDF…", "Export as PDF…"))
                .clicked()
            {
                self.export_pdf(&ctx, &client, &note.id);
                ui.close();
            }
            ui.separator();
            if ui.button(tr("Supprimer", "Delete")).clicked() {
                let id = note.id.clone();
                if self.open.as_ref().is_some_and(|o| o.id == id) {
                    self.open = None;
                }
                self.run(&ctx, &client, {
                    let id = id.clone();
                    move |c| c.delete(&format!("/api/notes/{id}"))
                });
                env.toast(
                    &ctx,
                    tr("Mise à la corbeille", "Moved to the trash").into(),
                    Some(Box::new(move |c: &Client| {
                        let _ = c.post::<Value>(&format!("/api/notes/{id}/restore"), &json!({}));
                    })),
                );
                ui.close();
            }
        });
    }

    /// Saves the note as a Markdown file, chosen with the system's dialog.
    fn export(&self, client: &Client, id: &str) {
        let client = client.clone();
        let id = id.to_owned();
        std::thread::spawn(move || {
            let Ok(note) = client.get::<Note>(&format!("/api/notes/{id}")) else {
                return;
            };
            let name = if note.title.trim().is_empty() {
                "note".to_owned()
            } else {
                note.title.replace(['/', '\\', ':'], "-")
            };
            let Some(path) = rfd::FileDialog::new()
                .set_file_name(format!("{name}.md"))
                .add_filter("Markdown", &["md"])
                .save_file()
            else {
                return;
            };
            let title = if note.title.is_empty() {
                String::new()
            } else {
                format!("# {}\n\n", note.title)
            };
            let _ = std::fs::write(path, title + &rules::blocks_to_markdown(&note.blocks));
        });
    }

    /// Saves the note as a PDF, with its images and drawings, chosen with the system's dialog.
    fn export_pdf(&mut self, ctx: &egui::Context, client: &Client, id: &str) {
        let id = id.to_owned();
        self.run(ctx, client, move |c| {
            let note: Note = c.get(&format!("/api/notes/{id}"))?;
            let name = if note.title.trim().is_empty() {
                "note".to_owned()
            } else {
                note.title.replace(['/', '\\', ':'], "-")
            };
            let Some(path) = rfd::FileDialog::new()
                .set_file_name(format!("{name}.pdf"))
                .add_filter("PDF", &["pdf"])
                .save_file()
            else {
                return Ok(Value::Null);
            };
            let pdf = crate::pdf::render(&note.title, &note.blocks, |b| match b.kind.as_str() {
                "image" => c
                    .get_bytes(&format!("/api/attachments/{}", b.text))
                    .ok()
                    .and_then(|bytes| {
                        media::paper_picture(&bytes, b.image_layout.and_then(|layout| layout.crop))
                    }),
                _ => media::drawing_picture(&drawing::parse(&b.text), 1600),
            })
            .map_err(|e| api::ApiError::Status(0, e))?;
            std::fs::write(path, pdf).map_err(|e| api::ApiError::Status(0, e.to_string()))?;
            Ok(Value::Null)
        });
    }

    fn trash_list(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, client: &Client) {
        let notes = self.trash.data.clone().unwrap_or_default();
        ui.label(theme::muted(tr(
            "Les notes restent 30 jours dans la corbeille.",
            "Notes stay 30 days in the trash.",
        )));
        ui.add_space(6.0);
        egui::ScrollArea::vertical()
            .id_salt("trash")
            .max_height(ui.available_height() - 48.0)
            .show(ui, |ui| {
                if notes.is_empty() && !self.trash.loading() {
                    ui.label(theme::muted(tr(
                        "La corbeille est vide.",
                        "The trash is empty.",
                    )));
                }
                for note in &notes {
                    let title = if note.title.is_empty() {
                        tr("Sans titre", "Untitled")
                    } else {
                        &note.title
                    };
                    let resp = ui::row(ui, Icon::Trash, title, &note.preview, false);
                    resp.context_menu(|ui| {
                        if ui.button(tr("Restaurer", "Restore")).clicked() {
                            let id = note.id.clone();
                            self.run(ctx, client, move |c| {
                                c.post(&format!("/api/notes/{id}/restore"), &json!({}))
                            });
                            ui.close();
                        }
                        if ui
                            .button(tr("Supprimer définitivement", "Delete for good"))
                            .clicked()
                        {
                            let id = note.id.clone();
                            self.confirm = Some((
                                tf!(
                                    "Supprimer définitivement « {} » ?",
                                    "Delete “{}” for good?",
                                    title
                                ),
                                Box::new(move |c: &Client| c.delete(&format!("/api/trash/{id}"))),
                            ));
                            ui.close();
                        }
                    });
                    if resp.clicked() {
                        let id = note.id.clone();
                        self.run(ctx, client, move |c| {
                            c.post(&format!("/api/notes/{id}/restore"), &json!({}))
                        });
                    }
                }
            });
        if !notes.is_empty()
            && theme::ghost_button(
                ui,
                RichText::new(tr("Vider la corbeille", "Empty the trash")).color(pal().error),
            )
            .clicked()
        {
            self.confirm = Some((
                tr(
                    "Supprimer définitivement toutes les notes de la corbeille ?",
                    "Delete every note in the trash for good?",
                )
                .into(),
                Box::new(|c: &Client| c.delete("/api/trash")),
            ));
        }
    }

    // ── Column 3: the open note ─────────────────────────────────────────────

    fn editor(&mut self, ui: &mut egui::Ui, env: &mut Env) {
        let ctx = ui.ctx().clone();
        let restore_scroll = self.restore_editor_scroll.take();
        let Some(open) = &mut self.open else {
            crate::brand::backdrop(ui, ui.max_rect());
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() / 3.0);
                ui.label(theme::icon(Icon::NotebookPen, 36.0, pal().accent));
                ui.label(theme::muted(tr(
                    "Choisissez une note, ou créez-en une avec +.",
                    "Pick a note, or create one with +.",
                )));
            });
            return;
        };
        let now = ctx.input(|i| i.time);
        // The note as the server has it, unless it was changed here in the meantime (the
        // local text wins, and is saved over it).
        if open.load.poll()
            && let Some(note) = &open.load.data
            && open.dirty_since.is_none()
            && !open.saving.busy()
            && open.adding_image.is_none()
            && open.editor.canvas.is_none()
            && open.edited < open.checked
        {
            // Block ids are made anew on each save: the text is what's compared.
            let segments = editor::segments(&note.blocks);
            if note.title != open.title || segments != open.segments {
                open.title = note.title.clone();
                if segments != open.segments {
                    open.editor.reset_selection();
                }
                open.segments = segments;
            }
        }
        // Every 30 s, and when the window comes back to the front, while nothing is waiting
        // to be saved: has another device changed it? Not more often: on the shared server
        // each check counts.
        // shortcut: fetches the whole note each time, fine for text; a "changed since"
        // route would spare big drawings.
        let refocused = ctx.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::WindowFocused(true)))
        });
        if open.load.data.is_some()
            && !open.load.loading()
            && open.dirty_since.is_none()
            && !open.saving.busy()
            && open.adding_image.is_none()
            && open.editor.canvas.is_none()
            && ctx.input(|i| i.focused)
        {
            if now - open.checked >= 30.0 || refocused {
                open.checked = now;
                let path = format!("/api/notes/{}", open.id);
                open.load.cached(&ctx, env.client, &path);
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
        if open.load.data.is_none() {
            ui::error(ui, &open.load.error);
            if open.load.error.is_none() {
                ui.spinner();
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            // The note's typeface, for every note.
            let button =
                theme::icon_button(ui, Icon::Settings, tr("Police de la note", "Note font"));
            egui::Popup::menu(&button).show(|ui| {
                for (font, label) in [
                    (NoteFont::Sans, "Geist"),
                    (NoteFont::Serif, "Source Serif 4"),
                    (NoteFont::Mono, "Geist Mono"),
                ] {
                    let text = RichText::new(label).family(font.family());
                    if ui
                        .selectable_label(env.settings.note_font == font, text)
                        .clicked()
                    {
                        env.settings.note_font = font;
                        ui.close();
                    }
                }
            });
            if ui
                .add_enabled_ui(open.adding_image.is_none(), |ui| {
                    theme::icon_button(ui, Icon::Image, tr("Insérer une image", "Insert an image"))
                })
                .inner
                .clicked()
            {
                let after = open.segments.len().saturating_sub(1);
                open.adding_image = Some((after, pick_image(&ctx, env.client, &open.id, None)));
            }
            open.editor.toolbar(ui);
            ui.separator();
            let status = if open.failed {
                RichText::new(tr("Non enregistré", "Not saved")).color(pal().error)
            } else if open.dirty_since.is_some() || open.saving.busy() {
                theme::muted(tr("Enregistrement…", "Saving…"))
            } else {
                theme::muted(tr("Enregistré", "Saved"))
            };
            let (icon, label) = if self.fullscreen {
                (
                    Icon::Minimize,
                    tr("Quitter le plein écran", "Exit full screen"),
                )
            } else {
                (Icon::Maximize, tr("Plein écran", "Full screen"))
            };
            if theme::icon_button(ui, icon, label).clicked() {
                self.restore_editor_scroll = Some(self.editor_scroll);
                self.fullscreen = !self.fullscreen;
                ctx.request_repaint();
            }
            ui.label(status.size(12.0));
        });
        ui.add_space(4.0);
        let note_font = env.settings.note_font;
        let mut link = None;
        // The page: a panel set off from the canvas, the text at a reading width inside.
        egui::Frame::new()
            .fill(pal().panel)
            .stroke(egui::Stroke::new(1.0, pal().hairline))
            .corner_radius(16)
            .inner_margin(Margin::symmetric(32, 24))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let mut scroll = egui::ScrollArea::vertical().id_salt("editor");
                if let Some(offset) = restore_scroll {
                    scroll = scroll.vertical_scroll_offset(offset);
                }
                let output = scroll.show(ui, |ui| {
                    // A reading width, never wider than the column.
                    ui.set_max_width(ui.available_width().min(720.0));
                    let title = ui.add(
                        egui::TextEdit::singleline(&mut open.title)
                            .font(egui::FontId::new(30.0, theme::display()))
                            .hint_text(tr("Titre", "Title"))
                            .frame(egui::Frame::NONE)
                            .desired_width(f32::INFINITY),
                    );
                    // Enter or ↓ in the title goes on to the text.
                    // (A single line lets go of the focus on Enter.)
                    let enter = title.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let down =
                        title.has_focus() && ui.input(|i| i.key_pressed(egui::Key::ArrowDown));
                    if (enter || down)
                        && let Some(i) = open
                            .segments
                            .iter()
                            .position(|s| matches!(s, Segment::Text(_)))
                    {
                        editor::focus(ui, i, 0);
                    }
                    ui.add_space(8.0);
                    self.titles.poll();
                    let titles: Vec<&str> = self
                        .titles
                        .data
                        .iter()
                        .flat_map(|g| &g.notes)
                        .filter(|n| n.id != open.id)
                        .map(|n| n.title.as_str())
                        .collect();
                    let out = editor::show(
                        ui,
                        &mut open.segments,
                        &mut open.editor,
                        note_font,
                        &mut self.images,
                        env.client,
                        &titles,
                    );
                    if out.linking && !self.linking {
                        self.titles.cached(&ctx, env.client, "/api/notes/graph");
                    }
                    self.linking = out.linking;
                    link = out.open;
                    if let Some((after, pixels)) = out
                        .pasted_image
                        .map(|(i, p)| (i, Some(p)))
                        .or_else(|| out.add_image_after.map(|i| (i, None)))
                        && open.adding_image.is_none()
                    {
                        open.adding_image =
                            Some((after, pick_image(&ctx, env.client, &open.id, pixels)));
                    }
                    if open.adding_image.is_some() {
                        media::sending(ui);
                    }
                    if title.changed() || out.changed {
                        open.dirty_since = Some(now);
                        open.edited = now;
                    }
                });
                self.editor_scroll = output.state.clamped_offset().y;
            });
        if let Some(canvas) = &mut open.editor.canvas
            && let Some(result) = canvas.show(&ctx)
        {
            if let (Some(d), Some(Segment::Drawing(json))) =
                (result, open.segments.get_mut(canvas.index))
            {
                *json = serde_json::to_string(&d).unwrap_or_default();
                open.dirty_since = Some(now);
                open.edited = now;
            }
            open.editor.canvas = None;
        }
        if let Some((after, pending)) = &open.adding_image
            && let Some(result) = pending.poll()
        {
            let after = *after;
            open.adding_image = None;
            match result {
                Ok(Some(id)) => {
                    editor::insert_image(&mut open.segments, after, id);
                    open.editor.reset_selection();
                    open.dirty_since = Some(now);
                    open.edited = now;
                }
                Ok(None) => {}
                Err(e) => env.toast(&ctx, e.message(), None),
            }
        }
        if let Some(title) = link {
            self.follow_link(&ctx, env.client, title);
        }
    }

    /// Opens the note a [[link]] names (found by the server, by its title).
    fn follow_link(&mut self, ctx: &egui::Context, client: &Client, title: String) {
        let c = client.clone();
        let path = format!("/api/notes/by-title?title={}", api::encode(&title));
        self.following = Some((title, api::spawn(ctx, move || c.get(&path))));
    }

    // ── Dialogs ─────────────────────────────────────────────────────────────

    fn dialogs(&mut self, ctx: &egui::Context, client: &Client) {
        if let Some((prompt, value)) = &mut self.prompt {
            let title = match prompt {
                Prompt::NewFolder(_) => tr("Nouveau dossier", "New folder"),
                Prompt::RenameFolder(_) | Prompt::RenameNote(_) => tr("Renommer", "Rename"),
            };
            let mut done = None;
            egui::Modal::new(egui::Id::unique("notes-prompt")).show(ctx, |ui| {
                ui.set_width(360.0);
                ui.label(theme::title(title));
                let r = ui.add(
                    egui::TextEdit::singleline(value)
                        .desired_width(f32::INFINITY)
                        .margin(vec2(10.0, 8.0)),
                );
                r.request_focus();
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if theme::primary_button(ui, "OK").clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::Enter))
                    {
                        done = Some(true);
                    }
                    if theme::ghost_button(ui, tr("Annuler", "Cancel")).clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::Escape))
                    {
                        done = Some(false);
                    }
                });
            });
            if let Some(ok) = done {
                let (prompt, value) = self.prompt.take().unwrap();
                let name = value.trim().to_owned();
                if ok && !name.is_empty() {
                    match prompt {
                        Prompt::NewFolder(parent) => self.run(ctx, client, move |c| {
                            c.post("/api/folders", &json!({ "name": name, "parentId": parent }))
                        }),
                        Prompt::RenameFolder(id) => self.run(ctx, client, move |c| {
                            c.patch(&format!("/api/folders/{id}"), &json!({ "name": name }))
                        }),
                        Prompt::RenameNote(id) => {
                            if let Some(open) = self.open.as_mut().filter(|o| o.id == id) {
                                open.title = name.clone();
                            }
                            self.run(ctx, client, move |c| {
                                c.patch(&format!("/api/notes/{id}"), &json!({ "title": name }))
                            });
                        }
                    }
                }
            }
        }
        if let Some((message, _)) = &self.confirm {
            let mut done = None;
            egui::Modal::new(egui::Id::unique("notes-confirm")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(RichText::new(message).size(15.0).color(pal().text));
                ui.label(theme::muted(tr(
                    "C’est définitif.",
                    "This can’t be undone.",
                )));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if theme::primary_button(ui, tr("Supprimer", "Delete")).clicked() {
                        done = Some(true);
                    }
                    if theme::ghost_button(ui, tr("Annuler", "Cancel")).clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::Escape))
                    {
                        done = Some(false);
                    }
                });
            });
            if let Some(ok) = done {
                let (_, work) = self.confirm.take().unwrap();
                if ok {
                    self.open = None;
                    self.run(ctx, client, work);
                }
            }
        }
    }
}

/// A fixed-width column with its own scrolling.
/// A note dragged toward a folder: the payload, and its title following the pointer.
fn drag_note(resp: &egui::Response, note: &NoteSummary, title: &str) {
    if !resp.dragged() {
        return;
    }
    resp.dnd_set_drag_payload(note.id.clone());
    resp.ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    if let Some(pos) = resp.ctx.pointer_interact_pos() {
        egui::Area::new(egui::Id::unique("note-drag"))
            .order(egui::Order::Tooltip)
            .fixed_pos(pos + vec2(12.0, 8.0))
            .interactable(false)
            .show(&resp.ctx, |ui| {
                egui::Frame::new()
                    .fill(pal().selected)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.label(theme::icon(Icon::FileText, 14.0, pal().text));
                        ui.label(RichText::new(title).color(pal().text));
                    });
            });
    }
}

/// Asks for an image file and sends it (scaled down first if it is a big photo); its
/// attachment id, or None when no file was chosen.
fn pick_image(
    ctx: &egui::Context,
    client: &Client,
    note_id: &str,
    pixels: Option<std::sync::Arc<egui::ColorImage>>,
) -> Pending<Option<String>> {
    let c = client.clone();
    let note_id = note_id.to_owned();
    api::spawn(ctx, move || {
        let (name, bytes, mime) = if let Some(image) = pixels {
            let bytes = media::clipboard_png(&image).ok_or_else(|| {
                api::ApiError::Status(0, tr("Image illisible", "Unreadable image").into())
            })?;
            ("clipboard.png".to_owned(), bytes, "image/png")
        } else {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("Image", &["png", "jpg", "jpeg", "svg"])
                .pick_file()
            else {
                return Ok(None);
            };
            let (bytes, mime) = media::prepare(&path).map_err(|e| api::ApiError::Status(0, e))?;
            (
                path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("image")
                    .to_owned(),
                bytes,
                mime,
            )
        };
        let query = format!(
            "/api/attachments?noteId={note_id}&filename={}",
            api::encode(&name)
        );
        let attachment: Value = c.upload(&query, mime, &bytes)?;
        Ok(attachment["id"].as_str().map(str::to_owned))
    })
}

/// A column's title, centred, with room for one button on each side.
fn header(
    ui: &mut egui::Ui,
    title: &str,
    left: impl FnOnce(&mut egui::Ui),
    right: impl FnOnce(&mut egui::Ui),
) {
    let rect = ui.allocate_space(vec2(ui.available_width(), 32.0)).1;
    ui.put(
        rect.shrink2(vec2(36.0, 0.0)),
        egui::Label::new(theme::title(title)).truncate(),
    );
    let side = |ui: &mut egui::Ui, salt: &str, layout| {
        ui.new_child(
            egui::UiBuilder::new()
                .id_salt(salt)
                .max_rect(rect)
                .layout(layout),
        )
    };
    left(&mut side(
        ui,
        "header-left",
        egui::Layout::left_to_right(egui::Align::Center),
    ));
    right(&mut side(
        ui,
        "header-right",
        egui::Layout::right_to_left(egui::Align::Center),
    ));
}

/// A folder: indented by depth, its icon and name, and at the end the arrow that unfolds it
/// (`open` is None without subfolders). Returns the row and whether the arrow was clicked.
fn folder_row(
    ui: &mut egui::Ui,
    name: &str,
    depth: usize,
    open: Option<bool>,
    selected: bool,
) -> (egui::Response, bool) {
    let c = pal();
    let (rect, resp) =
        ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    // The arrow is added after the row, so it takes its own clicks.
    let arrow = open.map(|open| {
        let area = Rect::from_min_max(egui::pos2(rect.right() - 32.0, rect.top()), rect.max);
        let tip = if open {
            tr("Replier", "Collapse")
        } else {
            tr("Déplier", "Expand")
        };
        let arrow = ui.interact(area, resp.id.with("arrow"), Sense::click());
        arrow.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
        (arrow.on_hover_text(tip), open)
    });
    let painter = ui.painter_at(rect);
    let hovered = resp.hovered() || arrow.as_ref().is_some_and(|(a, _)| a.hovered());
    if selected || hovered {
        let fill = if selected { c.selected } else { c.fill_hover };
        painter.rect_filled(rect, CornerRadius::same(8), fill);
    }
    let icon = |at: egui::Pos2, glyph: Icon, color| {
        painter.text(
            at,
            egui::Align2::CENTER_CENTER,
            glyph.unicode().to_string(),
            egui::FontId::new(16.0, theme::icons()),
            color,
        );
    };
    let left = rect.left() + 20.0 + depth.min(6) as f32 * 16.0;
    let glyph = if open == Some(true) {
        Icon::FolderOpen
    } else {
        Icon::Folder
    };
    icon(egui::pos2(left, rect.center().y), glyph, c.accent);
    if let Some((arrow, open)) = &arrow {
        let glyph = if *open {
            Icon::ChevronDown
        } else {
            Icon::ChevronRight
        };
        icon(arrow.rect.center(), glyph, c.muted);
    }
    let x = left + 18.0;
    let end = rect.right() - if open.is_some() { 32.0 } else { 8.0 };
    let mut job = egui::text::LayoutJob::simple_singleline(
        name.to_owned(),
        egui::FontId::new(14.0, theme::medium()),
        c.text,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width((end - x).max(1.0));
    let galley = painter.layout_job(job);
    painter.galley(
        egui::pos2(x, rect.center().y - galley.size().y / 2.0),
        galley,
        c.text,
    );
    (resp, arrow.is_some_and(|(a, _)| a.clicked()))
}

fn pane_name(pane: u8) -> &'static str {
    match pane {
        0 => tr("Dossiers", "Folders"),
        1 => tr("Liste des notes", "Note list"),
        _ => tr("Note ouverte", "Open note"),
    }
}

/// Insert the dragged card at the nearest slot, preserving the other cards' relative order.
fn column_order_at(mut order: [u8; 3], widths: [f32; 3], pane: u8, x: f32) -> [u8; 3] {
    let from = order.iter().position(|&p| p == pane).unwrap();
    let mut left = 0.0;
    let mut to = 0;
    for other in order.into_iter().filter(|&p| p != pane) {
        let step = widths[other as usize] + COLUMN_GAP;
        if x < left + step / 2.0 {
            break;
        }
        left += step;
        to += 1;
    }
    if to < from {
        order[to..=from].rotate_right(1);
    } else {
        order[from..=to].rotate_left(1);
    }
    order
}

/// A fixed-width card with its own scrolling and a grip to drag it elsewhere.
fn column(ui: &mut egui::Ui, rect: Rect, id: egui::Id, pane: u8, add: impl FnOnce(&mut egui::Ui)) {
    ui.painter().rect(
        rect,
        CornerRadius::same(12),
        pal().panel,
        egui::Stroke::new(1.0, pal().hairline),
        egui::StrokeKind::Inside,
    );
    let mut ui = ui.new_child(
        egui::UiBuilder::new()
            .scope_id(id)
            .max_rect(rect.shrink(COLUMN_INSET))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    ui.set_clip_rect(ui.clip_rect().intersect(rect.shrink(1.0)));
    let grip_rect = ui.allocate_space(vec2(ui.available_width(), 12.0)).1;
    let grip = ui
        .interact(grip_rect, id.with("grip"), Sense::drag())
        .on_hover_cursor(egui::CursorIcon::Grab)
        .on_hover_text(tf!(
            "Glissez pour déplacer « {} »",
            "Drag to move “{}”",
            pane_name(pane)
        ));
    if grip.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    ui.painter().text(
        grip_rect.center(),
        egui::Align2::CENTER_CENTER,
        Icon::GripHorizontal.unicode().to_string(),
        egui::FontId::new(12.0, theme::icons()),
        if grip.hovered() || grip.dragged() {
            pal().text
        } else {
            pal().muted
        },
    );
    add(&mut ui);
}

#[cfg(test)]
#[test]
fn dragged_column_moves_to_the_nearest_slot() {
    let order = [0, 1, 2];
    let widths = [200.0, 300.0, 500.0];
    assert_eq!(column_order_at(order, widths, 0, 150.0), order);
    assert_eq!(column_order_at(order, widths, 0, 160.0), [1, 0, 2]);
    assert_eq!(column_order_at(order, widths, 0, 575.0), [1, 2, 0]);
    assert_eq!(column_order_at(order, widths, 2, 0.0), [2, 0, 1]);
}

/// Folders in tree order, with their depth.
fn tree(folders: &[Folder]) -> Vec<(&Folder, usize)> {
    fn walk<'a>(
        all: &'a [Folder],
        parent: Option<&str>,
        depth: usize,
        out: &mut Vec<(&'a Folder, usize)>,
    ) {
        for f in all.iter().filter(|f| f.parent_id.as_deref() == parent) {
            out.push((f, depth));
            walk(all, Some(&f.id), depth + 1, out);
        }
    }
    let mut out = Vec::new();
    walk(folders, None, 0, &mut out);
    out
}

use crate::image_pipeline::normalize_path_key;
use crate::ZViewApp;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use zero_ui::{
    box_el, col, row, spacer, text, z_button_ghost, z_button_primary, z_tabs, z_text_input_state,
    AppEvent, Element, KeyCode, TextInputState, UiContext,
};

pub const ACT_OPEN_RENAME: u64 = 58;
pub const ACT_CLOSE_RENAME: u64 = 59;
pub const ACT_RENAME_INPUT: u64 = 60;
pub const ACT_RENAME_APPLY: u64 = 61;
pub const ACT_RENAME_TAB_SINGLE: u64 = 62;
pub const ACT_RENAME_TAB_BATCH: u64 = 63;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RenameMode {
    #[default]
    Single,
    Batch,
}

#[derive(Default)]
pub struct RenameModalState {
    pub open: bool,
    pub mode: RenameMode,
    pub input: TextInputState,
    pub error: Option<String>,
}

pub fn build_single_target(path: &Path, new_name: &str) -> Result<PathBuf, String> {
    let trimmed = new_name.trim();
    if trimmed.is_empty() || trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains("..") {
        return Err("Invalid filename".to_string());
    }
    let parent = path.parent().ok_or_else(|| "Missing parent directory".to_string())?;
    let has_ext = Path::new(trimmed).extension().is_some();
    let final_name = if has_ext {
        trimmed.to_string()
    } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        format!("{trimmed}.{ext}")
    } else {
        trimmed.to_string()
    };
    Ok(normalize_path_key(&parent.join(final_name)))
}

pub fn build_batch_plan(files: &[PathBuf], prefix: &str) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let trimmed = prefix.trim();
    if trimmed.is_empty() || trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains("..") {
        return Err("Invalid batch prefix".to_string());
    }
    let width = files.len().to_string().len().max(3);
    let source_set: HashSet<PathBuf> = files.iter().map(|p| normalize_path_key(p)).collect();
    let mut seen_targets = HashSet::new();
    let mut plan = Vec::with_capacity(files.len());

    for (idx, src) in files.iter().enumerate() {
        let parent = src.parent().ok_or_else(|| "Missing parent directory".to_string())?;
        let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("");
        let name = if ext.is_empty() {
            format!("{trimmed}{:0width$}", idx + 1)
        } else {
            format!("{trimmed}{:0width$}.{ext}", idx + 1)
        };
        let dst = normalize_path_key(&parent.join(name));
        if !seen_targets.insert(dst.clone()) {
            return Err(format!("Duplicate target: {}", dst.display()));
        }
        if dst != normalize_path_key(src) && dst.exists() && !source_set.contains(&dst) {
            return Err(format!("Target already exists: {}", dst.display()));
        }
        plan.push((src.clone(), dst));
    }
    Ok(plan)
}

impl ZViewApp {
    pub(crate) fn open_rename_modal(&mut self, ctx: &mut UiContext) {
        let Some(ref path) = self.viewport.current_path else {
            return;
        };
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        self.rename.open = true;
        self.rename.mode = RenameMode::Single;
        self.rename.error = None;
        self.rename.input.clear();
        self.rename.input.insert_str(name);
        self.rename.input.set_focused(true);
        ctx.set_focus(Some(ACT_RENAME_INPUT));
    }

    pub(crate) fn close_rename_modal(&mut self, ctx: &mut UiContext) {
        self.rename.open = false;
        self.rename.error = None;
        self.rename.input.set_focused(false);
        ctx.set_focus(None);
    }

    pub(crate) fn handle_rename_event(&mut self, event: &AppEvent, ctx: &mut UiContext) -> bool {
        match event {
            AppEvent::KeyPress(KeyCode::Escape) => {
                self.close_rename_modal(ctx);
                true
            }
            AppEvent::KeyPress(KeyCode::Enter) => {
                self.apply_rename(ctx);
                true
            }
            AppEvent::KeyPress(_)
            | AppEvent::TextInput(_)
            | AppEvent::ImePreedit { .. }
            | AppEvent::ImeCommit(_) => {
                if self.rename.input.focused {
                    self.rename.input.handle_event(event, ctx.modifiers);
                    self.rename.error = None;
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    pub(crate) fn handle_rename_action(&mut self, action: u64, ctx: &mut UiContext) -> bool {
        match action {
            ACT_OPEN_RENAME => self.open_rename_modal(ctx),
            ACT_CLOSE_RENAME => self.close_rename_modal(ctx),
            ACT_RENAME_INPUT => {
                self.rename.input.set_focused(true);
                ctx.set_focus(Some(ACT_RENAME_INPUT));
            }
            ACT_RENAME_TAB_SINGLE => {
                self.rename.mode = RenameMode::Single;
                self.rename.error = None;
                let name = self
                    .viewport
                    .current_path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();
                self.rename.input.clear();
                self.rename.input.insert_str(&name);
            }
            ACT_RENAME_TAB_BATCH => {
                self.rename.mode = RenameMode::Batch;
                self.rename.error = None;
                self.rename.input.clear();
                self.rename.input.insert_str("img_");
            }
            ACT_RENAME_APPLY => self.apply_rename(ctx),
            _ => return false,
        }
        true
    }

    pub(crate) fn apply_rename(&mut self, ctx: &mut UiContext) {
        match self.rename.mode {
            RenameMode::Single => self.apply_single_rename(ctx),
            RenameMode::Batch => self.apply_batch_rename(ctx),
        }
    }

    fn apply_single_rename(&mut self, ctx: &mut UiContext) {
        let Some(old_path) = self.viewport.current_path.clone() else {
            return;
        };
        let target = match build_single_target(&old_path, &self.rename.input.value) {
            Ok(p) => p,
            Err(e) => {
                self.rename.error = Some(e);
                return;
            }
        };
        if target == old_path {
            self.close_rename_modal(ctx);
            return;
        }
        if target.exists() {
            self.rename.error = Some("File already exists".to_string());
            return;
        }
        if let Err(e) = std::fs::rename(&old_path, &target) {
            self.rename.error = Some(e.to_string());
            return;
        }

        self.viewport.pipeline.evict(&old_path);
        self.viewport.gpu_cache.remove(&old_path, ctx);
        self.filmstrip.thumbs.evict(&old_path, ctx);
        for slot in &mut self.viewport.folder_files {
            if *slot == old_path {
                *slot = target.clone();
            }
        }
        let fname = target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        self.viewport.current_path = Some(target.clone());
        if let Some(ref mut meta) = self.viewport.metadata {
            meta.file_name = fname.clone();
        }
        ctx.set_title(format!("{fname} — ZView Rust"));
        self.viewport.watcher.watch(target);
        self.rebuild_filmstrip_filter(ctx);
        self.close_rename_modal(ctx);
        self.set_notice(self.tr().notice_renamed);
    }

    fn apply_batch_rename(&mut self, ctx: &mut UiContext) {
        let targets: Vec<PathBuf> = self
            .filmstrip
            .filtered_indices
            .iter()
            .filter_map(|&idx| self.viewport.folder_files.get(idx).cloned())
            .collect();
        if targets.is_empty() {
            self.rename.error = Some("No files to rename".to_string());
            return;
        }
        let plan = match build_batch_plan(&targets, &self.rename.input.value) {
            Ok(p) => p,
            Err(e) => {
                self.rename.error = Some(e);
                return;
            }
        };
        if let Err(e) = execute_two_phase_rename(&plan) {
            self.rename.error = Some(e);
            return;
        }

        let current_old = self.viewport.current_path.clone();
        let mut new_active = None;
        for (src, dst) in &plan {
            self.viewport.pipeline.evict(src);
            self.viewport.gpu_cache.remove(src, ctx);
            self.filmstrip.thumbs.evict(src, ctx);
            if current_old.as_ref() == Some(src) {
                new_active = Some(dst.clone());
            }
        }
        if let Some(next_path) = new_active {
            self.viewport.current_path = Some(next_path);
        }
        self.rescan_current_folder();
        self.close_rename_modal(ctx);
        self.set_notice(self.tr().notice_batch_renamed);
    }

    pub(crate) fn view_rename_modal(&self, ctx: &UiContext) -> Element {
        let t = &ctx.theme;
        let s = self.tr();
        let active_tab = match self.rename.mode {
            RenameMode::Single => 0,
            RenameMode::Batch => 1,
        };
        let placeholder = match self.rename.mode {
            RenameMode::Single => s.rename_single_ph,
            RenameMode::Batch => s.rename_batch_ph,
        };
        let preview = match self.rename.mode {
            RenameMode::Single => self
                .viewport
                .current_path
                .as_ref()
                .and_then(|p| build_single_target(p, &self.rename.input.value).ok())
                .and_then(|p| p.file_name().and_then(|n| n.to_str()).map(str::to_string))
                .unwrap_or_else(|| "-".to_string()),
            RenameMode::Batch => {
                let n = self.filmstrip.filtered_indices.len();
                let pfx = self.rename.input.value.trim();
                if pfx.is_empty() {
                    "-".to_string()
                } else {
                    format!("{pfx}001.. ({n})")
                }
            }
        };

        let mut card = col()
            .w(420.0)
            .p(18.0)
            .gap(12.0)
            .rounded(10.0)
            .bg(t.bg_card)
            .border(1.0, t.border_default)
            .stop_pointer()
            .focus_trap()
            .child(
                row()
                    .w_full()
                    .items_center()
                    .child(text(s.rename_title).font_size(12.0).bold().color(t.primary_accent))
                    .child(spacer())
                    .child(z_button_ghost(s.close, ACT_CLOSE_RENAME, t)),
            )
            .child(z_tabs(
                &[
                    (s.rename_tab_single, ACT_RENAME_TAB_SINGLE),
                    (s.rename_tab_batch, ACT_RENAME_TAB_BATCH),
                ],
                active_tab,
                t,
            ))
            .child(z_text_input_state(&self.rename.input, placeholder, ACT_RENAME_INPUT, t).w_full())
            .child(
                text(format!("{} {preview}", s.rename_preview_prefix))
                    .font_size(11.5)
                    .mono()
                    .color(t.text_secondary),
            );

        if let Some(ref err) = self.rename.error {
            card = card.child(text(err.clone()).font_size(11.5).color(t.danger));
        }

        card = card.child(
            row()
                .w_full()
                .justify_between()
                .child(z_button_ghost(s.rename_cancel, ACT_CLOSE_RENAME, t))
                .child(z_button_primary(s.rename_apply, ACT_RENAME_APPLY, t)),
        );

        box_el()
            .absolute()
            .left(0.0)
            .top(0.0)
            .fill()
            .z_index(120)
            .stop_pointer()
            .items_center()
            .justify_center()
            .on_click(ACT_CLOSE_RENAME)
            .child(card)
    }
}

fn execute_two_phase_rename(plan: &[(PathBuf, PathBuf)]) -> Result<(), String> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut temps = Vec::with_capacity(plan.len());
    for (idx, (src, dst)) in plan.iter().enumerate() {
        if src == dst {
            temps.push((src.clone(), dst.clone(), false));
            continue;
        }
        let parent = src.parent().ok_or_else(|| "Missing parent".to_string())?;
        let tmp = parent.join(format!(".zview_tmp_{stamp}_{idx}"));
        std::fs::rename(src, &tmp).map_err(|e| e.to_string())?;
        temps.push((tmp, dst.clone(), true));
    }
    for (tmp, dst, moved) in temps {
        if moved {
            std::fs::rename(&tmp, &dst).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

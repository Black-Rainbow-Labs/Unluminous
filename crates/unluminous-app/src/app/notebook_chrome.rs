//! What a notebook tab draws round its cells: the toolbar across the top, the kernel it runs on, the
//! line offering to install `ipykernel` when the Python has none, and the variables down the right.
//!
//! The reference editor's notebook toolbar, in the reference editor's order: add a code cell, move the cell up and down, run
//! the cell and select the one below, run all, interrupt, restart, clear all outputs — then the cell
//! type, and at the right the kernel and what it is doing (the exploration notes of
//! `task-2220`, which photographed it).

use std::path::{Path, PathBuf};

use egui::{CornerRadius, Pos2, Rect, Stroke, Vec2};
use unluminous_jupyter::kernel::{KernelState, Python, Variable};
use unluminous_jupyter::nbformat::CellKind;

use crate::app::actions::Action;
use crate::app::notebook::{KernelSlot, Run};
use crate::app::notebook_actions::NotebookAction;
use crate::app::UnluminousApp;
use crate::components::controls;
use crate::components::controls::WithHint;
use crate::components::notebook_view;
use crate::theme::color;

/// How tall the toolbar is, and the line under it offering to install `ipykernel`. Tall enough for the window's
/// 30 point chips with the bar's own room round them (`task-3245`).
const TOOLBAR: f32 = 42.0;
/// A round chip on the toolbar, and the gap between two.
const CHIP: f32 = 30.0;
const CHIP_GAP: f32 = 4.0;
/// The gap between two groups of chips.
const GROUP_GAP: f32 = 14.0;
/// How wide the cell type and the outline select chips are.
const KIND_WIDTH: f32 = 118.0;
const OUTLINE_WIDTH: f32 = 118.0;
/// How wide the outline's list is at the least and at the most: wide enough for a heading's words, which used to
/// be cut to the chip's own width (`task-3245`).
const OUTLINE_LIST: f32 = 320.0;
const OUTLINE_LIST_MOST: f32 = 520.0;
/// The least the kernel picker is drawn at, which the toolbar's buttons give way to.
const KERNEL_LEAST: f32 = 150.0;
const BANNER: f32 = 30.0;

/// How wide the kernel picker's list is at the least, so a Python's name, version and the quiet
/// column beside it fit. `task-2229`.
const KERNEL_LIST: f32 = 360.0;

/// How long a Python's list of kernels is believed before opening the picker asks for it again, so a
/// kernel installed while the window was open, such as the Rust one, appears. `task-2229`.
pub const KERNELSPECS_FRESH: std::time::Duration = std::time::Duration::from_secs(10);

/// What the kernel picker chose.
#[derive(Debug, Clone, PartialEq)]
enum KernelChoice {
    Python(PathBuf),
    Spec(String),
    Install(PathBuf),
    /// Install evcxr, the Rust kernel, with the chosen Python's help. `task-2229`.
    InstallRust(PathBuf),
    /// Install the Lean 4 kernel Unluminous ships, with the chosen Python. `task-3224`.
    InstallLean(PathBuf),
    LookAgain,
}

impl UnluminousApp {
    /// A notebook tab: its toolbar, its cells, and its variables when they are showing. Answers whether
    /// the cells took the keyboard, as `show_editor` does.
    pub(crate) fn show_a_notebook(&mut self, ui: &mut egui::Ui, area: Rect, focused: bool) -> bool {
        let index = self.files.active_index();
        let toolbar = Rect::from_min_size(area.min, Vec2::new(area.width(), TOOLBAR));
        self.show_the_notebook_toolbar(ui, toolbar, index);
        let mut top = toolbar.bottom();
        if let Some((reason, missing)) = self.kernel_problem(index) {
            let banner =
                Rect::from_min_size(Pos2::new(area.left(), top), Vec2::new(area.width(), BANNER));
            self.show_the_kernel_problem(ui, banner, index, &reason, missing.as_deref());
            top = banner.bottom();
        }
        let showing =
            self.files.at(index).notebook.as_deref().is_some_and(|tab| tab.variables_showing);
        let side = if showing { (area.width() * 0.3).clamp(220.0, 440.0) } else { 0.0 };
        let cells = Rect::from_min_max(
            Pos2::new(area.left(), top),
            Pos2::new(area.right() - side, area.bottom()),
        );
        let took = self.show_editor(ui, cells, focused);
        if showing {
            let panel = Rect::from_min_max(Pos2::new(cells.right(), top), area.max);
            self.show_the_variables(ui, panel, index);
        }
        took
    }

    /// Why the notebook at `index` has no kernel, and which package is missing, when that is so.
    fn kernel_problem(&self, index: usize) -> Option<(String, Option<String>)> {
        match &self.files.at(index).notebook.as_deref()?.kernel {
            KernelSlot::Failed { reason, missing } => Some((reason.clone(), missing.clone())),
            _ => None,
        }
    }

    /// The toolbar across the top of a notebook, in the window's furniture (`task-3245`): round chips raised out of
    /// the bar with the design's line marks, the run marks in the run widget's green, and the cell type, the outline
    /// and the kernel as the window's select chips, whose lists are as wide as their rows.
    fn show_the_notebook_toolbar(&mut self, ui: &mut egui::Ui, area: Rect, index: usize) {
        ui.painter().rect_filled(area, CornerRadius::ZERO, color::toolbar());
        ui.painter().hline(area.x_range(), area.bottom() - 0.5, Stroke::new(1.0, color::divider()));
        // The select chips are the Word tab's, which are sized by that tab's zoom. The toolbar does not zoom, so it
        // draws them at one and puts back whatever the Word tab had asked for.
        let word_zoom = crate::components::word::kit::zoom(ui.ctx());
        crate::components::word::kit::set_zoom(ui.ctx(), 1.0);
        // **Nothing on the toolbar is drawn past it** (`task-3245`): a chip is a `rux` layer of its own, which the
        // `Ui`'s clip does not reach, so in a narrow editing area the run chips were drawn over the pane beside it. A
        // button that does not fit before the variables chip is left off; `notebook` commands still reach it.
        let limit = area.right() - 10.0 - CHIP - 8.0;
        let x = self.show_the_toolbar_buttons(ui, area, limit) + GROUP_GAP;
        let variables = Rect::from_center_size(
            Pos2::new(area.right() - 10.0 - CHIP / 2.0, area.center().y),
            Vec2::splat(CHIP),
        );
        let variables = match variables.left() >= area.left() + 10.0 {
            true => variables,
            false => Rect::from_min_size(Pos2::new(area.right(), area.top()), Vec2::ZERO),
        };
        let showing =
            self.files.at(index).notebook.as_deref().is_some_and(|tab| tab.variables_showing);
        if variables.width() > 0.0
            && notebook_view::toolbar_chip(
                ui,
                variables,
                "Variables",
                notebook_view::Mark::Svg(&crate::theme::svg_icon::VARIABLE),
                notebook_view::Tint::Plain,
                showing,
            )
        {
            self.notebook_wanted = Some(Action::Notebook(NotebookAction::ToggleVariables));
        }
        let room = (variables.left() - 8.0 - x).max(0.0);
        let parts = toolbar_room(room);
        let chip = |left: f32, width: f32| {
            Rect::from_min_size(
                Pos2::new(left, area.center().y - CHIP / 2.0),
                Vec2::new(width, CHIP),
            )
        };
        let mut pen = x;
        if parts.kind > 0.0 {
            self.show_the_cell_type(ui, chip(pen, parts.kind), index);
            pen += parts.kind + 8.0;
        }
        if parts.outline > 0.0 {
            self.show_the_outline(ui, chip(pen, parts.outline), index);
            pen += parts.outline + 8.0;
        }
        let kernel_area = chip(variables.left() - 8.0 - parts.kernel, parts.kernel);
        self.show_the_kernel_picker(ui, kernel_area, index);
        crate::components::word::kit::set_zoom(ui.ctx(), word_zoom);
        let between = Rect::from_min_max(
            Pos2::new(pen + 4.0, area.top()),
            Pos2::new(kernel_area.left() - 8.0, area.bottom()),
        );
        self.show_what_is_running(ui, between, index);
    }

    /// The row of icon buttons at the left of the toolbar, as many as fit before `limit` with room left for the
    /// kernel picker (`toolbar_buttons_that_fit`). Pressing one asks for its action. Answers where the row ends.
    fn show_the_toolbar_buttons(&mut self, ui: &mut egui::Ui, area: Rect, limit: f32) -> f32 {
        let room = limit - (area.left() + 10.0) - KERNEL_LEAST - GROUP_GAP;
        let mut x = area.left() + 10.0;
        let mut group = None;
        for (what, name, mark, tint, in_group) in toolbar_buttons_that_fit(room) {
            // A wider gap between the groups: adding and moving, running, and the kernel.
            if group.is_some_and(|was| was != in_group) {
                x += GROUP_GAP - CHIP_GAP;
            }
            group = Some(in_group);
            let place = Rect::from_center_size(
                Pos2::new(x + CHIP / 2.0, area.center().y),
                Vec2::splat(CHIP),
            );
            if notebook_view::toolbar_chip(ui, place, name, mark, tint, false) {
                self.notebook_wanted = Some(Action::Notebook(what));
                self.focus = crate::app::Focus::Editor;
            }
            x += CHIP + CHIP_GAP;
        }
        match group {
            Some(_) => x - CHIP_GAP,
            None => area.left() + 10.0 - GROUP_GAP,
        }
    }

    /// The chosen cell's kind, which choosing another converts it to.
    fn show_the_cell_type(&mut self, ui: &mut egui::Ui, area: Rect, index: usize) {
        let chosen = self.chosen_cells(index);
        let kind = self
            .files
            .at(index)
            .notebook
            .as_deref()
            .and_then(|tab| tab.spans.get(chosen.start))
            .map(|span| span.kind)
            .unwrap_or(CellKind::Code);
        let label = |kind: CellKind| match kind {
            CellKind::Code => "Code",
            CellKind::Markdown => "Markdown",
            CellKind::Raw => "Raw",
        };
        let picked = crate::components::word::kit::select_chip(
            ui,
            area,
            "Cell type",
            label(kind),
            160.0,
            |ui| {
                let mut picked = None;
                for option in [CellKind::Code, CellKind::Markdown, CellKind::Raw] {
                    if controls::menu_row(ui, label(option), "", true, option == kind, 0.0) {
                        picked = Some(option);
                    }
                }
                picked
            },
        );
        if let Some(option) = picked {
            self.notebook_wanted = Some(Action::Notebook(NotebookAction::Convert(option)));
        }
    }

    /// The notebook's outline: every Markdown heading, set in by its level, and every code cell by its
    /// first line. Choosing one goes to it. The reference editor's Structure view of a notebook.
    fn show_the_outline(&mut self, ui: &mut egui::Ui, area: Rect, index: usize) {
        let Some(tab) = self.files.at_mut(index).notebook.as_deref_mut() else { return };
        if std::mem::take(&mut tab.outline_wanted) {
            // `Notebook Outline` opens the select chip's own popup, which egui keeps under the chip's id.
            let button = ui.id().with(("word-select", OUTLINE_NAME));
            egui::Popup::open_id(ui.ctx(), button.with("popup"));
        }
        let rows = outline_rows(&tab.model.cells);
        // As wide as the longest row, between [`OUTLINE_LIST`] and [`OUTLINE_LIST_MOST`]: the list was the chip's
        // own width and cut every heading to a few letters (`task-3245`).
        let font = egui::FontId::proportional(12.5);
        let widest = rows
            .iter()
            .map(|(_, depth, words)| {
                let words = ui.fonts_mut(|fonts| {
                    fonts.layout_no_wrap(words.clone(), font.clone(), color::text()).size().x
                });
                words + 12.0 * *depth as f32 + 48.0
            })
            .fold(0.0f32, f32::max);
        let list = widest.clamp(OUTLINE_LIST, OUTLINE_LIST_MOST);
        let picked = crate::components::word::kit::select_chip(
            ui,
            area,
            OUTLINE_NAME,
            "Outline",
            list,
            |ui| {
                if rows.is_empty() {
                    controls::menu_row(ui, "No headings or code cells yet", "", false, false, 0.0);
                }
                let mut picked = None;
                for (cell, depth, words) in &rows {
                    let indent = 12.0 * *depth as f32;
                    if controls::menu_row(ui, words, "", true, false, indent) {
                        picked = Some(*cell);
                    }
                }
                picked
            },
        );
        if let Some(cell) = picked {
            self.choose_a_cell(index, cell, false);
            self.focus = crate::app::Focus::Editor;
        }
    }

    /// What the notebook is doing, in the middle of the toolbar: the cell that is running, or a link to
    /// the cell that ran last, which is the reference editor's `Go to Cell 7`.
    fn show_what_is_running(&mut self, ui: &mut egui::Ui, area: Rect, index: usize) {
        let Some(tab) = self.files.at(index).notebook.as_deref() else { return };
        let running = tab.running.as_ref().and_then(|running| tab.index_of(&running.cell));
        let last = tab
            .runs
            .iter()
            .filter_map(|(id, run)| match run {
                Run::Done { at, .. } => tab.index_of(id).map(|cell| (cell, *at)),
                _ => None,
            })
            .max_by_key(|(_, at)| *at)
            .map(|(cell, _)| cell);
        let (words, cell) = match (running, last) {
            (Some(cell), _) => (format!("Cell {} is running", cell + 1), Some(cell)),
            (None, Some(cell)) => (format!("Go to Cell {}", cell + 1), Some(cell)),
            _ => return,
        };
        let font = egui::FontId::proportional(12.0);
        let width = ui.fonts_mut(|fonts| {
            fonts.layout_no_wrap(words.clone(), font.clone(), color::text_dim()).size().x
        });
        // Left out rather than drawn over its neighbours when the toolbar is too narrow for it.
        if width + 12.0 > area.width() {
            return;
        }
        let place = Rect::from_center_size(
            Pos2::new(area.right() - width / 2.0 - 4.0, area.center().y),
            Vec2::new(width + 8.0, 22.0),
        );
        let response = ui
            .interact(place, ui.id().with("notebook-go-to-cell"), egui::Sense::click())
            .with_hint(&words);
        let tint = if response.hovered() { color::accent() } else { color::text_dim() };
        ui.painter().text(place.center(), egui::Align2::CENTER_CENTER, &words, font, tint);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &words));
        if response.clicked() {
            if let Some(cell) = cell {
                self.choose_a_cell(index, cell, false);
            }
        }
    }

    /// The kernel the notebook runs on, and the list of Pythons and kernels to choose another from.
    fn show_the_kernel_picker(&mut self, ui: &mut egui::Ui, area: Rect, index: usize) {
        if area.width() < 60.0 {
            return;
        }
        self.look_for_pythons();
        let words = self.kernel_words(index);
        let pythons: Vec<Python> = self.pythons.found().to_vec();
        let python = self.notebook_python(index);
        if let Some(path) = &python {
            // The select chip's popup, which egui keeps under the chip's id.
            let popup = ui.id().with(("word-select", "Kernel")).with("popup");
            let stale = self
                .kernelspecs_asked
                .get(path)
                .is_some_and(|asked| asked.elapsed() > KERNELSPECS_FRESH);
            if stale && egui::Popup::is_id_open(ui.ctx(), popup) {
                self.kernelspecs.remove(path);
            }
            self.ask_for_the_kernelspecs(path);
        }
        let specs = python
            .as_ref()
            .and_then(|path| self.kernelspecs.get(path).cloned().flatten().and_then(Result::ok))
            .unwrap_or_default();
        let list = KERNEL_LIST.max(area.width());
        let choice =
            crate::components::word::kit::select_chip(ui, area, "Kernel", &words, list, |ui| {
                kernel_rows(ui, &pythons, python.as_deref(), &specs)
            });
        if let Some(choice) = choice {
            self.take_a_kernel_choice(index, choice);
        }
    }

    /// What the kernel picker says: the Python, the kernel and what it is doing.
    fn kernel_words(&self, index: usize) -> String {
        let Some(tab) = self.files.at(index).notebook.as_deref() else { return String::new() };
        let python =
            tab.python.as_deref().map(python_name).unwrap_or_else(|| "No kernel yet".to_owned());
        let state = match &tab.kernel {
            KernelSlot::NotStarted => "starts on the first run".to_owned(),
            KernelSlot::Failed { .. } => "could not start".to_owned(),
            KernelSlot::Live(kernel) => match kernel.state() {
                KernelState::Starting => "starting".to_owned(),
                KernelState::Idle => "idle".to_owned(),
                KernelState::Busy => "busy".to_owned(),
                KernelState::Restarting => "restarting".to_owned(),
                KernelState::Stopped => "shut down".to_owned(),
                KernelState::Dead(_) => "died".to_owned(),
            },
        };
        // A kernel that is not the Python's own is named too, so a Rust notebook says it runs Rust.
        // `task-2229`.
        let spec = &tab.model.metadata["kernelspec"];
        let name = tab.kernel_name.as_deref().or_else(|| spec["name"].as_str());
        match name.filter(|name| !matches!(*name, "python3" | "python")) {
            Some(name) => {
                let shown = spec["display_name"].as_str().filter(|_| spec["name"] == name);
                format!("{python} \u{00B7} {} \u{00B7} {state}", shown.unwrap_or(name))
            }
            None => format!("{python} \u{00B7} {state}"),
        }
    }

    /// Ask, on a thread, which kernels the Python at `python` has, once.
    pub(crate) fn ask_for_the_kernelspecs(&mut self, python: &Path) {
        if self.kernelspecs.contains_key(python) {
            return;
        }
        self.kernelspecs.insert(python.to_path_buf(), None);
        self.kernelspecs_asked.insert(python.to_path_buf(), std::time::Instant::now());
        let found = std::sync::Arc::new(std::sync::Mutex::new(None));
        let (path, wake) = (python.to_path_buf(), self.thread_waker());
        let into = found.clone();
        std::thread::spawn(move || {
            let specs = unluminous_jupyter::kernel::list_kernelspecs(&path);
            *into.lock().expect("not poisoned") = Some((path, specs));
            wake();
        });
        self.kernelspec_answers.push(found);
    }

    /// Take the kernelspec lists the threads have finished.
    pub(crate) fn take_the_kernelspecs(&mut self) {
        let mut waiting = Vec::new();
        for answer in self.kernelspec_answers.drain(..) {
            let taken = answer.lock().expect("not poisoned").take();
            match taken {
                Some((path, specs)) => {
                    self.kernelspecs.insert(path, Some(specs));
                }
                None => waiting.push(answer),
            }
        }
        self.kernelspec_answers = waiting;
    }

    /// Act on what the kernel picker chose.
    fn take_a_kernel_choice(&mut self, index: usize, choice: KernelChoice) {
        match choice {
            KernelChoice::Python(path) => self.choose_a_python(index, &path),
            KernelChoice::Spec(name) => self.choose_a_kernelspec(index, &name),
            KernelChoice::Install(path) => self.install_ipykernel(index, &path),
            KernelChoice::InstallRust(path) => self.install_the_rust_kernel(index, &path),
            KernelChoice::InstallLean(path) => self.install_the_lean_kernel(index, &path),
            KernelChoice::LookAgain => {
                self.pythons = crate::app::notebook_kernel::Pythons::NotLooked;
                self.kernelspecs.clear();
                self.look_for_pythons();
            }
        }
    }

    /// Run the notebook at `index` on the Python at `path` from now on, restarting its kernel there.
    pub(crate) fn choose_a_python(&mut self, index: usize, path: &Path) {
        let Some(tab) = self.files.at_mut(index).notebook.as_deref_mut() else { return };
        tab.python = Some(path.to_path_buf());
        let had_one = matches!(tab.kernel, KernelSlot::Live(_) | KernelSlot::Failed { .. });
        if had_one {
            self.shut_down_the_kernel(index);
            self.start_the_kernel(index, path);
        }
    }

    /// Run the notebook at `index` on the kernelspec `name` from now on, and write it into the
    /// notebook's metadata so the file says what it was run with, as Jupyter does.
    pub(crate) fn choose_a_kernelspec(&mut self, index: usize, name: &str) {
        // The kernelspec's own display name and language, from the listing the picker was drawn from,
        // so the file says what it runs before the kernel has even started. `task-2229`.
        let listed = self.notebook_python(index).and_then(|python| {
            let specs = self.kernelspecs.get(&python).cloned().flatten()?.ok()?;
            specs.into_iter().find(|spec| spec.name == name)
        });
        let file = self.files.at_mut(index);
        let Some(tab) = file.notebook.as_deref_mut() else { return };
        tab.kernel_name = Some(name.to_owned());
        let before = crate::app::notebook_frame::notebook_extension(&tab.model.metadata);
        if let Some(metadata) = tab.model.metadata.as_object_mut() {
            let spec = metadata.entry("kernelspec").or_insert_with(|| serde_json::json!({}));
            if let Some(spec) = spec.as_object_mut() {
                spec.insert("name".to_owned(), serde_json::Value::String(name.to_owned()));
                if let Some(listed) = &listed {
                    spec.insert("display_name".to_owned(), listed.display_name.clone().into());
                    spec.insert("language".to_owned(), listed.language.clone().into());
                }
            }
            // A `language_info` from another language would go on colouring the cells as that one
            // until the new kernel answered, so it goes, and the kernelspec's language decides.
            let other = listed.as_ref().is_some_and(|listed| {
                let said = metadata
                    .get("language_info")
                    .and_then(|info| info.get("name"))
                    .and_then(serde_json::Value::as_str);
                said.is_some_and(|said| !said.eq_ignore_ascii_case(&listed.language))
            });
            if other {
                metadata.remove("language_info");
            }
        }
        if crate::app::notebook_frame::notebook_extension(&tab.model.metadata) != before {
            file.coloured_revision = None;
            file.cached.symbols = None;
        }
        file.document.note_a_change_outside_the_text();
        let python = tab.python.clone();
        if let (Some(python), true) = (python, matches!(tab.kernel, KernelSlot::Live(_))) {
            self.shut_down_the_kernel(index);
            self.start_the_kernel(index, &python);
        }
    }

    /// Install `ipykernel` into the Python at `path`, in the run tile so the install can be watched,
    /// and look at the Pythons again once it has had time to finish.
    pub(crate) fn install_ipykernel(&mut self, index: usize, path: &Path) {
        let command = unluminous_jupyter::kernel::install_command(path)
            .into_iter()
            .map(|part| if part.contains(' ') { format!("\"{part}\"") } else { part })
            .collect::<Vec<_>>()
            .join(" ");
        let was_selected = self.run_selected.clone();
        let configuration = crate::services::run_configurations::Configuration::new(
            "Install ipykernel".to_owned(),
            &command,
        );
        match self.start_a_run(configuration) {
            Ok(()) => self.message = Some(format!("Installing ipykernel: {command}")),
            Err(problem) => self.message = Some(problem),
        }
        self.run_selected = was_selected;
        self.pythons = crate::app::notebook_kernel::Pythons::NotLooked;
        if let Some(tab) = self.files.at_mut(index).notebook.as_deref_mut() {
            tab.kernel = KernelSlot::NotStarted;
            tab.python = Some(path.to_path_buf());
        }
    }

    /// Install evcxr, the Rust kernel, in the run tile with the Python at `python`, so the build can be
    /// watched. It takes a few minutes the first time. Opening the kernel picker afterwards lists the
    /// Rust kernel, because a listing older than [`KERNELSPECS_FRESH`] is asked for again. `task-2229`.
    pub(crate) fn install_the_rust_kernel(&mut self, index: usize, python: &Path) {
        let command = unluminous_jupyter::kernel::rust_install_command(python);
        self.install_a_kernel_in_the_run_tile(
            index,
            python,
            Ok(command),
            "Install the Rust kernel",
            "Installing the Rust kernel (evcxr) in the run tile. The first build takes a few minutes.",
        );
    }

    /// Install the Lean 4 kernel in the run tile with the Python at `python`: ipykernel when that
    /// Python has none, elan and the stable Lean when there is no Lean, the `lean4` kernelspec, and the
    /// Lean REPL for the default Lean. `task-3224`.
    pub(crate) fn install_the_lean_kernel(&mut self, index: usize, python: &Path) {
        let command = unluminous_jupyter::kernel::lean_install_command(python)
            .map_err(|problem| format!("Could not write the Lean kernel's installer: {problem}"));
        self.install_a_kernel_in_the_run_tile(
            index,
            python,
            command,
            "Install the Lean kernel",
            "Installing the Lean 4 kernel in the run tile. Installing Lean itself, when it is missing, takes a few minutes.",
        );
    }

    /// Run a kernel's install command in the run tile, so it can be watched, and forget the Python's
    /// list of kernels so the picker asks for it again.
    ///
    /// @param index - the notebook tab
    /// @param python - the Python the kernel is installed with
    /// @param command - the program and its arguments, or why there is none
    /// @param name - the run configuration's name
    /// @param started - what the status line says once the run has started
    fn install_a_kernel_in_the_run_tile(
        &mut self,
        index: usize,
        python: &Path,
        command: Result<Vec<String>, String>,
        name: &str,
        started: &str,
    ) {
        let command = match command {
            Ok(command) => command,
            Err(problem) => {
                self.message = Some(problem);
                return;
            }
        };
        let command = command
            .into_iter()
            .map(|part| if part.contains(' ') { format!("\"{part}\"") } else { part })
            .collect::<Vec<_>>()
            .join(" ");
        let was_selected = self.run_selected.clone();
        let configuration =
            crate::services::run_configurations::Configuration::new(name.to_owned(), &command);
        match self.start_a_run(configuration) {
            Ok(()) => self.message = Some(started.to_owned()),
            Err(problem) => self.message = Some(problem),
        }
        self.run_selected = was_selected;
        self.kernelspecs.remove(python);
        if let Some(tab) = self.files.at_mut(index).notebook.as_deref_mut() {
            if matches!(tab.kernel, KernelSlot::Failed { .. }) {
                tab.kernel = KernelSlot::NotStarted;
            }
            tab.python = Some(python.to_path_buf());
        }
    }

    /// The line under the toolbar saying why there is no kernel, with the way out.
    fn show_the_kernel_problem(
        &mut self,
        ui: &mut egui::Ui,
        area: Rect,
        index: usize,
        reason: &str,
        missing: Option<&str>,
    ) {
        ui.painter().rect_filled(area, CornerRadius::ZERO, color::failure().gamma_multiply(0.19));
        let python = self.notebook_python(index);
        let mut right = area.right() - 8.0;
        if let (Some(python), Some("ipykernel" | "jupyter_client")) = (python.as_ref(), missing) {
            let button = Rect::from_min_max(
                Pos2::new(right - 130.0, area.top() + 4.0),
                Pos2::new(right, area.bottom() - 4.0),
            );
            if controls::choice_button(ui, button, "Install ipykernel", false) {
                self.install_ipykernel(index, python);
            }
            right = button.left() - 8.0;
        }
        if let (Some(python), Some("evcxr")) = (python.as_ref(), missing) {
            let button = Rect::from_min_max(
                Pos2::new(right - 170.0, area.top() + 4.0),
                Pos2::new(right, area.bottom() - 4.0),
            );
            if controls::choice_button(ui, button, "Install the Rust kernel", false) {
                self.install_the_rust_kernel(index, python);
            }
            right = button.left() - 8.0;
        }
        if let (Some(python), Some("lean")) = (python.as_ref(), missing) {
            let button = Rect::from_min_max(
                Pos2::new(right - 170.0, area.top() + 4.0),
                Pos2::new(right, area.bottom() - 4.0),
            );
            if controls::choice_button(ui, button, "Install the Lean kernel", false) {
                self.install_the_lean_kernel(index, python);
            }
            right = button.left() - 8.0;
        }
        let font = egui::FontId::proportional(12.0);
        let words = controls::truncate_chars(reason, 160, 150);
        let clip = Rect::from_min_max(area.min, Pos2::new(right, area.max.y));
        ui.painter().with_clip_rect(clip).text(
            Pos2::new(area.left() + 12.0, area.center().y),
            egui::Align2::LEFT_CENTER,
            words,
            font,
            color::text_strong(),
        );
    }

    /// The variables the kernel holds, down the right of the notebook: name, type, value and shape,
    /// DataFrames first, as the reference editor sorts them.
    fn show_the_variables(&mut self, ui: &mut egui::Ui, area: Rect, index: usize) {
        ui.painter().rect_filled(area, CornerRadius::ZERO, color::explorer());
        ui.painter().vline(area.left(), area.y_range(), Stroke::new(1.0, color::divider()));
        let heading = Rect::from_min_size(area.min, Vec2::new(area.width(), 36.0));
        ui.painter().text(
            Pos2::new(heading.left() + 12.0, heading.center().y),
            egui::Align2::LEFT_CENTER,
            "Variables",
            egui::FontId::proportional(12.5),
            color::text_strong(),
        );
        let refresh = Rect::from_center_size(
            Pos2::new(heading.right() - 20.0, heading.center().y),
            Vec2::splat(24.0),
        );
        if notebook_view::toolbar_chip(
            ui,
            refresh,
            "Refresh Variables",
            notebook_view::Mark::Svg(&crate::theme::svg_icon::ROTATE_CCW),
            notebook_view::Tint::Plain,
            false,
        ) {
            self.ask_for_the_variables(index);
        }
        let Some(tab) = self.files.at(index).notebook.as_deref() else { return };
        let mut rows = tab.variables.clone();
        rows.sort_by_key(|row| (row.type_name != "DataFrame", row.name.to_lowercase()));
        let painter = ui.painter().with_clip_rect(area);
        let mut y = heading.bottom() + 4.0;
        if rows.is_empty() {
            let live = matches!(tab.kernel, KernelSlot::Live(_));
            paint_no_variables(&painter, area, y, live);
        }
        for row in rows {
            paint_a_variable(&painter, area, y, &row);
            y += 36.0;
            if y > area.bottom() {
                break;
            }
        }
    }
}

/// The words in the variables panel when the kernel holds none: that there are none yet, or that a
/// cell has to run first when `live` is false because there is no kernel.
fn paint_no_variables(painter: &egui::Painter, area: Rect, y: f32, live: bool) {
    let words = match live {
        true => "No variables yet.",
        false => "Run a cell to see its variables.",
    };
    painter.text(
        Pos2::new(area.left() + 12.0, y + 10.0),
        egui::Align2::LEFT_CENTER,
        words,
        egui::FontId::proportional(12.0),
        color::text_dim(),
    );
}

/// One variable in the panel, at height `y`: its name, type and shape on one line and its value under it.
fn paint_a_variable(painter: &egui::Painter, area: Rect, y: f32, row: &Variable) {
    let font = egui::FontId::monospace(11.5);
    let shape =
        row.shape.clone().or(row.size.map(|size| format!("len {size}"))).unwrap_or_default();
    let head = format!("{} : {} {}", row.name, row.type_name, shape);
    painter.text(
        Pos2::new(area.left() + 12.0, y + 9.0),
        egui::Align2::LEFT_CENTER,
        head,
        font.clone(),
        color::text(),
    );
    let value = controls::truncate_chars(&row.value.replace('\n', " "), 60, 57);
    painter.text(
        Pos2::new(area.left() + 24.0, y + 25.0),
        egui::Align2::LEFT_CENTER,
        value,
        font,
        color::text_dim(),
    );
}

/// How wide the cell type chip, the outline chip and the kernel picker are drawn in `room` points of toolbar
/// between the buttons and the variables chip (`task-3245`). The kernel picker gives way first, down to 150 points,
/// then the two select chips share what is left down to 64 points each, then the outline is left off, then the cell
/// type. A width of nothing means the chip is not drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToolbarRoom {
    pub kind: f32,
    pub outline: f32,
    pub kernel: f32,
}

/// See [`ToolbarRoom`].
pub fn toolbar_room(room: f32) -> ToolbarRoom {
    const KERNEL_MOST: f32 = 300.0;
    const SELECT_LEAST: f32 = 64.0;
    let selects = KIND_WIDTH + 8.0 + OUTLINE_WIDTH + 8.0;
    let kernel = (room - selects).clamp(KERNEL_LEAST.min(room), KERNEL_MOST);
    let rest = (room - kernel - 8.0).max(0.0);
    let (kind, outline) = if rest >= KIND_WIDTH + 8.0 + OUTLINE_WIDTH {
        (KIND_WIDTH, OUTLINE_WIDTH)
    } else if rest >= SELECT_LEAST * 2.0 + 8.0 {
        let each = (rest - 8.0) / 2.0;
        (each, each)
    } else if rest >= SELECT_LEAST {
        (rest.min(KIND_WIDTH), 0.0)
    } else {
        (0.0, 0.0)
    };
    ToolbarRoom { kind, outline, kernel }
}

/// One of the toolbar's buttons: what it does, its name, its mark, what its colour says, and which group it is in.
type ToolbarButton =
    (NotebookAction, &'static str, notebook_view::Mark, notebook_view::Tint, usize);

/// The toolbar's buttons in order: what each does, its name, its mark, what its colour says and its group. Lucide's
/// marks beside the design's own, at one weight (`task-3245`: *"Most of the icons look bad"*).
fn toolbar_buttons() -> [ToolbarButton; 8] {
    use crate::theme::svg_icon;
    use notebook_view::{Mark, Tint};
    [
        (
            NotebookAction::AddBelow(CellKind::Code),
            "Code Cell Below",
            Mark::Svg(&svg_icon::PLUS),
            Tint::Plain,
            0,
        ),
        (NotebookAction::MoveUp, "Move Cell Up", Mark::Svg(&svg_icon::CHEVRON_UP), Tint::Plain, 0),
        (
            NotebookAction::MoveDown,
            "Move Cell Down",
            Mark::Svg(&svg_icon::CHEVRON_DOWN),
            Tint::Plain,
            0,
        ),
        (
            NotebookAction::RunCellSelectBelow,
            "Run Cell and Select Below (Shift+Enter)",
            Mark::Rux(rux::Icon::Start),
            Tint::Go,
            1,
        ),
        (
            NotebookAction::RunAll,
            "Run All (Ctrl+Alt+Shift+Enter)",
            Mark::Svg(&svg_icon::FAST_FORWARD),
            Tint::Go,
            1,
        ),
        (
            NotebookAction::Interrupt,
            "Interrupt Kernel",
            Mark::Svg(&svg_icon::SQUARE),
            Tint::Plain,
            2,
        ),
        (
            NotebookAction::Restart,
            "Restart Kernel",
            Mark::Svg(&svg_icon::ROTATE_CCW),
            Tint::Plain,
            2,
        ),
        (
            NotebookAction::ClearAllOutputs,
            "Clear All Outputs",
            Mark::Svg(&svg_icon::ERASER),
            Tint::Danger,
            2,
        ),
    ]
}

/// The toolbar's buttons that fit in `room` points, in their order (`task-3245`). The moves give way first, then
/// clearing the outputs, restarting, interrupting and adding a cell; the two run buttons go last. Each is still on
/// the `Notebook` menu and its keys.
fn toolbar_buttons_that_fit(room: f32) -> Vec<ToolbarButton> {
    let width = |buttons: &[ToolbarButton]| -> f32 {
        let mut groups: Vec<usize> = buttons.iter().map(|button| button.4).collect();
        groups.dedup();
        buttons.len() as f32 * (CHIP + CHIP_GAP) - CHIP_GAP
            + groups.len().saturating_sub(1) as f32 * (GROUP_GAP - CHIP_GAP)
    };
    let mut buttons = toolbar_buttons().to_vec();
    let leaving = [
        NotebookAction::MoveDown,
        NotebookAction::MoveUp,
        NotebookAction::ClearAllOutputs,
        NotebookAction::Restart,
        NotebookAction::Interrupt,
        NotebookAction::AddBelow(CellKind::Code),
        NotebookAction::RunAll,
        NotebookAction::RunCellSelectBelow,
    ];
    for what in leaving {
        if buttons.is_empty() || width(&buttons) <= room {
            break;
        }
        buttons.retain(|button| button.0 != what);
    }
    buttons
}

/// The rows of the kernel picker: each Python found, each kernel the chosen one has, and the ways out.
fn kernel_rows(
    ui: &mut egui::Ui,
    pythons: &[Python],
    chosen: Option<&Path>,
    specs: &[unluminous_jupyter::kernel::KernelSpec],
) -> Option<KernelChoice> {
    let mut picked = None;
    controls::menu_heading(ui, "Python", 0.0);
    if pythons.is_empty() {
        controls::menu_row(ui, "Looking for Pythons on this machine...", "", false, false, 0.0);
    }
    for python in pythons {
        let name = format!("{} ({})", python_name(&python.path), python.version);
        // What the Python lacks goes in the row's quiet column, not on the end of its name, so the
        // name keeps the room and the rows line up. `task-2229`.
        let lacks = match (python.has_ipykernel, python.has_jupyter_client) {
            (true, _) => "",
            (false, true) => "no ipykernel",
            (false, false) => "no Jupyter",
        };
        if controls::menu_row(ui, &name, lacks, true, chosen == Some(python.path.as_path()), 0.0) {
            picked = Some(KernelChoice::Python(python.path.clone()));
        }
    }
    if !specs.is_empty() {
        controls::menu_heading(ui, "Kernel", 0.0);
        for spec in specs {
            if controls::menu_row(ui, &spec.display_name, &spec.language, true, false, 0.0) {
                picked = Some(KernelChoice::Spec(spec.name.clone()));
            }
        }
    }
    controls::menu_heading(ui, "", 0.0);
    if let Some(chosen) = chosen {
        if controls::menu_row(ui, "Install ipykernel into this Python", "", true, false, 0.0) {
            picked = Some(KernelChoice::Install(chosen.to_path_buf()));
        }
        if offers_the_rust_kernel(specs)
            && controls::menu_row(ui, "Install the Rust kernel (evcxr)", "", true, false, 0.0)
        {
            picked = Some(KernelChoice::InstallRust(chosen.to_path_buf()));
        }
        if offers_the_lean_kernel(specs)
            && controls::menu_row(ui, "Install the Lean 4 kernel", "", true, false, 0.0)
        {
            picked = Some(KernelChoice::InstallLean(chosen.to_path_buf()));
        }
    }
    if controls::menu_row(ui, "Look for Pythons again", "", true, false, 0.0) {
        picked = Some(KernelChoice::LookAgain);
    }
    picked
}

/// Whether the picker offers to install the Rust kernel: when the chosen Python's Jupyter has listed
/// its kernels and none of them runs Rust. Not while the list is still being asked for, which would
/// offer it for a moment on every machine. `task-2229`.
pub fn offers_the_rust_kernel(specs: &[unluminous_jupyter::kernel::KernelSpec]) -> bool {
    !specs.is_empty() && !specs.iter().any(|spec| spec.language.eq_ignore_ascii_case("rust"))
}

/// Whether the picker offers to install the Lean kernel: when the chosen Python's Jupyter has listed
/// its kernels and none of them runs Lean. `task-3224`.
pub fn offers_the_lean_kernel(specs: &[unluminous_jupyter::kernel::KernelSpec]) -> bool {
    !specs.is_empty() && !specs.iter().any(|spec| spec.language.eq_ignore_ascii_case("lean"))
}

/// What the outline dropdown is called, which is also how its popup is found to open it.
const OUTLINE_NAME: &str = "Notebook outline";

/// The outline's rows: the cell, how deep to set it in, and its words. A Markdown cell gives one row
/// for each heading in it; a code cell gives one row, its first line that is not blank.
pub fn outline_rows(cells: &[unluminous_jupyter::nbformat::Cell]) -> Vec<(usize, usize, String)> {
    let mut rows = Vec::new();
    let mut depth = 0;
    for (at, cell) in cells.iter().enumerate() {
        match cell.kind {
            CellKind::Markdown => {
                for line in cell.source.lines() {
                    let level = line.chars().take_while(|ch| *ch == '#').count();
                    if (1..=6).contains(&level) && line[level..].starts_with(' ') {
                        depth = level;
                        rows.push((at, level - 1, line[level..].trim().to_owned()));
                    }
                }
            }
            CellKind::Code => {
                let first =
                    cell.source.lines().find(|line| !line.trim().is_empty()).unwrap_or("(empty)");
                let words = controls::truncate_chars(first.trim(), 48, 45);
                rows.push((at, depth, format!("[{}] {words}", at + 1)));
            }
            CellKind::Raw => {}
        }
    }
    rows
}

/// What a Python is called on the toolbar: its environment's folder name, or its own file name.
pub fn python_name(path: &Path) -> String {
    let folder = path.parent().and_then(|parent| {
        let up = match parent.file_name()?.to_string_lossy().as_ref() {
            "Scripts" | "bin" => parent.parent()?,
            _ => parent,
        };
        up.file_name().map(|name| name.to_string_lossy().to_string())
    });
    folder.unwrap_or_else(|| path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_toolbar_buttons_give_way_moves_first_and_running_last() {
        let all = toolbar_buttons_that_fit(1000.0);
        assert_eq!(all.len(), 8);
        let names = |room: f32| -> Vec<&'static str> {
            toolbar_buttons_that_fit(room).into_iter().map(|button| button.1).collect()
        };
        assert!(!names(250.0).contains(&"Move Cell Up"), "{:?}", names(250.0));
        let two = names(CHIP * 2.0 + CHIP_GAP);
        assert_eq!(
            two,
            ["Run Cell and Select Below (Shift+Enter)", "Run All (Ctrl+Alt+Shift+Enter)"],
            "the run buttons stay longest"
        );
        assert!(names(0.0).is_empty());
    }

    #[test]
    fn the_toolbar_gives_the_kernel_room_first_and_drops_the_outline_before_the_cell_type() {
        let wide = toolbar_room(900.0);
        assert_eq!((wide.kind, wide.outline, wide.kernel), (KIND_WIDTH, OUTLINE_WIDTH, 300.0));
        let middling = toolbar_room(400.0);
        assert_eq!(middling.kernel, 150.0, "{middling:?}");
        assert!(middling.kind > 64.0 && middling.outline > 64.0, "{middling:?}");
        let narrow = toolbar_room(240.0);
        assert_eq!((narrow.outline, narrow.kernel), (0.0, 150.0), "{narrow:?}");
        assert!(narrow.kind >= 64.0, "{narrow:?}");
        let tiny = toolbar_room(120.0);
        assert_eq!((tiny.kind, tiny.outline), (0.0, 0.0), "{tiny:?}");
        assert!(tiny.kernel <= 120.0, "{tiny:?}");
    }

    #[test]
    fn the_outline_lists_each_heading_by_its_level_and_each_code_cell_under_it() {
        use unluminous_jupyter::nbformat::Cell;
        let cells = vec![
            Cell::new(CellKind::Markdown, "a", "# Load\nsome words\n## Clean"),
            Cell::new(CellKind::Code, "b", "\nimport pandas as pd"),
            Cell::new(CellKind::Raw, "c", "raw"),
        ];
        let rows = outline_rows(&cells);
        assert_eq!(
            rows,
            vec![
                (0, 0, "Load".to_owned()),
                (0, 1, "Clean".to_owned()),
                (1, 2, "[2] import pandas as pd".to_owned()),
            ]
        );
    }

    #[test]
    fn the_rust_kernel_is_offered_only_when_the_listed_kernels_have_none() {
        use unluminous_jupyter::kernel::KernelSpec;
        let spec = |name: &str, language: &str| KernelSpec {
            name: name.to_owned(),
            display_name: name.to_owned(),
            language: language.to_owned(),
        };
        assert!(offers_the_rust_kernel(&[spec("python3", "python")]));
        assert!(!offers_the_rust_kernel(&[spec("python3", "python"), spec("rust", "rust")]));
        assert!(!offers_the_rust_kernel(&[]), "not while the list is still being asked for");
    }

    #[test]
    fn the_lean_kernel_is_offered_only_when_the_listed_kernels_have_none() {
        use unluminous_jupyter::kernel::KernelSpec;
        let spec = |name: &str, language: &str| KernelSpec {
            name: name.to_owned(),
            display_name: name.to_owned(),
            language: language.to_owned(),
        };
        assert!(offers_the_lean_kernel(&[spec("python3", "python"), spec("rust", "rust")]));
        assert!(!offers_the_lean_kernel(&[spec("python3", "python"), spec("lean4", "lean")]));
        assert!(!offers_the_lean_kernel(&[]), "not while the list is still being asked for");
    }

    #[test]
    fn a_python_is_named_after_its_environment() {
        assert_eq!(python_name(Path::new("C:/work/project/.venv/Scripts/python.exe")), ".venv");
        assert_eq!(python_name(Path::new("/home/a/env/bin/python3")), "env");
        assert_eq!(python_name(Path::new("C:/Python313/python.exe")), "Python313");
    }
}

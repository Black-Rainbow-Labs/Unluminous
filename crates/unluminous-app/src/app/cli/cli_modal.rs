//! `modal` -- the dialogs that take the whole window's keyboard while they are open: `Find Action`,
//! `Go to File`, `Find in Files`, `Settings`, the text prompts and the confirmations. `MODALS` is
//! the one list of which ones exist at all.

use super::*;

impl UnluminousApp {
    pub(crate) fn cli_modal(
        &mut self,
        request: &Request,
        verb: &str,
        ctx: &egui::Context,
    ) -> Outcome {
        match verb {
            "list" => {
                let open = self.open_modal();
                lines(
                    request,
                    match &open {
                        Some(name) => format!("{name} is open"),
                        None => "No modal is open".to_owned(),
                    },
                    MODALS.iter().map(|(name, what)| format!("{name:<16}{what}")).collect(),
                    json!({
                        "open": open,
                        "modals": MODALS.iter().map(|(name, what)| json!({ "name": name, "summary": what })).collect::<Vec<Value>>(),
                    }),
                )
            }
            "open" => self.cli_modal_open(request),
            "state" => ok(request, self.modal_sentence(), self.modal_value(ctx)),
            "type" => self.cli_modal_type(request),
            "results" => self.cli_modal_results(request),
            "choose" => self.cli_modal_choose(request),
            "accept" => self.cli_modal_accept(request, ctx),
            "cancel" => self.cli_modal_cancel(request),
            "move" | "size" | "reset" => self.cli_modal_geometry(request, verb, ctx),
            "zoom" => cli_modal_zoom(request, ctx),
            _ => unknown(request),
        }
    }

    /// Which modal is open, by the name `modal open` takes.
    pub(crate) fn open_modal(&self) -> Option<String> {
        if self.palette.is_some() {
            return Some("command-palette".to_owned());
        }
        if self.terminal_appearance.is_some() {
            return Some("terminal-appearance".to_owned());
        }
        if self.go_to_file.is_some() {
            return Some("go-to-file".to_owned());
        }
        if self.find_in_files.is_some() {
            return Some("find-in-files".to_owned());
        }
        if self.settings_window.open {
            return Some("settings".to_owned());
        }
        if self.about.is_some() {
            return Some("about".to_owned());
        }
        if self.report.as_ref().is_some_and(|report| report.showing) {
            return Some("report".to_owned());
        }
        if self.pair_dialog.showing {
            return Some(crate::app::pairing::MODAL.to_owned());
        }
        if self.setup.showing {
            return Some("setup".to_owned());
        }
        if let Some(prompt) = &self.prompt {
            return Some(prompt_name(prompt).to_owned());
        }
        if self.save_dialog.is_some() {
            return Some("save".to_owned());
        }
        if self.template_manager.is_some() {
            return Some("templates".to_owned());
        }
        if self.new_project.is_some() {
            return Some("create-project".to_owned());
        }
        if self.background_grid.is_some() {
            return Some("background".to_owned());
        }
        if self.confirmation.is_some() {
            return Some("confirmation".to_owned());
        }
        if self.git.as_ref().is_some_and(|git| git.panel.open) {
            return Some("commit".to_owned());
        }
        if self.git.as_ref().is_some_and(|git| git.dialogs.open.is_some()) {
            return Some("git-dialog".to_owned());
        }
        None
    }

    fn modal_sentence(&self) -> String {
        match self.open_modal() {
            Some(name) => format!("{name} is open"),
            None => "No modal is open".to_owned(),
        }
    }

    pub(crate) fn modal_value(&self, ctx: &egui::Context) -> Value {
        let Some(name) = self.open_modal() else {
            return json!({ "open": Value::Null });
        };
        let id = modal_id(&name);
        let rect = id
            .and_then(|id| modal::drawn(ctx, id))
            .map(|rect| in_window_points(rect, ctx.zoom_factor()));
        let mut value = json!({
            "open": name,
            "rect": rect.map(|rect| json!({
                "x": rect.min.x, "y": rect.min.y, "width": rect.width(), "height": rect.height(),
            })),
        });
        let map = value.as_object_mut().expect("an object");
        if let Some(palette) = &self.palette {
            map.insert("query".to_owned(), json!(palette.query));
            map.insert("results".to_owned(), json!(palette.results().len()));
            map.insert("chosen".to_owned(), json!(palette.chosen));
        }
        if let Some(picker) = &self.terminal_appearance {
            let list = &picker.lists[picker.column.index()];
            let chosen = picker.chosen();
            map.insert("column".to_owned(), json!(picker.column.name()));
            map.insert("query".to_owned(), json!(list.query));
            map.insert("results".to_owned(), json!(list.results().len()));
            map.insert("chosen".to_owned(), json!(list.chosen));
            map.insert(
                "appearance".to_owned(),
                json!({ "theme": chosen.theme, "shader": chosen.shader, "cursor": chosen.cursor }),
            );
        }
        if let Some(go) = &self.go_to_file {
            map.insert("query".to_owned(), json!(go.query));
            map.insert("results".to_owned(), json!(go.results().len()));
            map.insert("chosen".to_owned(), json!(go.chosen));
        }
        if let Some(find) = &self.find_in_files {
            map.insert("query".to_owned(), json!(find.query));
            map.insert("matchCase".to_owned(), json!(find.match_case));
            map.insert("results".to_owned(), json!(find.hits().len()));
            map.insert("chosen".to_owned(), json!(find.chosen));
            map.insert("searching".to_owned(), json!(find.is_searching()));
        }
        if let Some(about) = &self.about {
            map.insert("developer".to_owned(), json!(about.developer));
            map.insert("version".to_owned(), json!(about.version));
            map.insert("buildDate".to_owned(), json!(about.built));
        }
        if self.settings_window.open {
            map.insert("page".to_owned(), json!(self.settings_window.page.title()));
            map.insert("search".to_owned(), json!(self.settings_window.search));
        }
        if let Some(prompt) = &self.prompt {
            map.insert("title".to_owned(), json!(prompt.title));
            map.insert("note".to_owned(), json!(prompt.note));
            map.insert("query".to_owned(), json!(prompt.value));
            map.insert("confirm".to_owned(), json!(prompt.confirm));
        }
        if let Some(dialog) = &self.template_manager {
            let chosen = dialog.chosen.map(|at| &dialog.drafts[at]);
            map.insert("scope".to_owned(), json!(dialog.scope.name()));
            map.insert("includes".to_owned(), json!(dialog.include));
            map.insert("chosen".to_owned(), json!(chosen.map(|draft| draft.template.name.clone())));
            map.insert(
                "templates".to_owned(),
                json!(dialog
                    .showing()
                    .iter()
                    .map(|&at| dialog.drafts[at].template.name.clone())
                    .collect::<Vec<_>>()),
            );
            map.insert(
                "refused".to_owned(),
                json!(crate::services::file_templates::refusal(&dialog.drafts)),
            );
        }
        if let Some(dialog) = &self.save_dialog {
            map.insert("tab".to_owned(), json!(dialog.tab_name));
            map.insert("folder".to_owned(), json!(dialog.folder.to_string_lossy()));
            map.insert("query".to_owned(), json!(dialog.name));
            map.insert("target".to_owned(), json!(dialog.target().to_string_lossy()));
            map.insert("closing".to_owned(), json!(dialog.closing));
            map.insert("refused".to_owned(), json!(dialog.refusal()));
            map.insert("results".to_owned(), json!(dialog.rows().len()));
        }
        if let Some(question) = &self.confirmation {
            map.insert("title".to_owned(), json!(question.title));
            map.insert("note".to_owned(), json!(question.note));
            map.insert("confirm".to_owned(), json!(question.button));
        }
        value
    }

    fn cli_modal_open(&mut self, request: &Request) -> Outcome {
        let Some(name) = request.text("name") else {
            return no(request, code::USAGE, "Say which modal to open.");
        };
        let query = request.text("query").unwrap_or_default();
        match name.as_str() {
            // The same function `Choose Terminal Theme` calls, with the themes holding the keys. `task-2601`.
            "terminal-appearance" => {
                use crate::components::terminal_appearance::Column;
                self.close_every_modal();
                self.open_the_terminal_appearance(None, Column::Theme);
                let picker = self.terminal_appearance.as_mut().expect("it is open");
                let list = picker.active();
                list.query = query;
                list.refresh();
                let found = list.results().len();
                ok(
                    request,
                    format!("Terminal Appearance is open with {found} themes"),
                    json!({ "open": "terminal-appearance", "results": found, "column": "theme" }),
                )
            }
            // The palette is opened over the entries the menus hold right now, which is the one
            // function `Find Action` itself calls — `task-1922` WP4.
            "command-palette" => {
                self.close_every_modal();
                self.open_the_command_palette();
                let palette = self.palette.as_mut().expect("it is open");
                palette.query = query;
                palette.refresh();
                let found = palette.results().len();
                ok(
                    request,
                    format!("Find Action is open with {found} results"),
                    json!({ "open": "command-palette", "results": found }),
                )
            }
            // The Templates manager, on the template `--query` names when it names one. `task-2336`.
            "templates" => {
                let chosen = Some(query.as_str()).filter(|name| !name.trim().is_empty());
                self.open_the_template_manager(false, chosen);
                let showing = self.template_manager.as_ref().map(|dialog| dialog.showing().len());
                ok(
                    request,
                    "The Templates manager is open. `explorer template-set` changes a template with no dialog.",
                    json!({ "open": "templates", "results": showing }),
                )
            }
            "go-to-file" => {
                self.close_every_modal();
                self.tree.reload();
                let mut go = GoToFile::default();
                go.query = query;
                let root = self.tree.root().to_path_buf();
                let files = self.tree.all_files().to_vec();
                go.refresh(&root, &files);
                let found = go.results().len();
                self.go_to_file = Some(go);
                ok(
                    request,
                    format!("Go to File is open with {found} results"),
                    json!({ "open": "go-to-file", "results": found }),
                )
            }
            "find-in-files" => {
                self.close_every_modal();
                self.tree.reload();
                let mut find = FindInFiles::open(self.thread_waker());
                find.query = query;
                find.match_case = request.switch("match-case");
                let files = self.tree.all_files().to_vec();
                find.pump(&files);
                self.find_in_files = Some(find);
                ok(
                    request,
                    "Find in Files is open. `modal results --wait 5000` waits for the search.",
                    json!({ "open": "find-in-files" }),
                )
            }
            "settings" => {
                self.close_every_modal();
                self.settings_window.open();
                if let Some(page) = request.text("page") {
                    // A plugin's page is named by its plugin's id, such as `agent-tasks` (task-2930).
                    let contributed = self
                        .plugin_ui
                        .surfaces()
                        .pages
                        .iter()
                        .position(|surface| surface.plugin.eq_ignore_ascii_case(page.trim()))
                        .map(|slot| crate::settings::Page::Plugin(slot as u8));
                    let Some(chosen) = settings_page(&page).or(contributed) else {
                        return no(
                            request,
                            code::USAGE,
                            format!("{page} is not a Settings page. Say appearance, editor, plugins, terminal or mcp, or the id of a plugin with a page such as agent-tasks."),
                        );
                    };
                    self.settings_window.page = chosen;
                }
                ok(
                    request,
                    format!("Settings is open at {}", self.settings_window.page.title()),
                    json!({ "open": "settings", "page": self.settings_window.page.title() }),
                )
            }
            "about" => {
                self.close_every_modal();
                let about = crate::components::about_dialog::About::current();
                let answer = json!({
                    "open": "about",
                    "developer": about.developer,
                    "version": about.version,
                    "buildDate": about.built,
                });
                self.about = Some(about);
                ok(request, "About Unluminous is open", answer)
            }
            "report" => {
                self.open_the_report();
                ok(request, "Report an Issue is open", json!({ "open": "report" }))
            }
            crate::app::pairing::MODAL => {
                self.open_the_pair_dialog();
                ok(request, "Pair a Phone is open", json!({ "open": crate::app::pairing::MODAL }))
            }
            "setup" => {
                self.open_the_setup();
                ok(request, "Set Up Unluminous is open", json!({ "open": "setup" }))
            }
            "new-file" | "rename" => self.cli_modal_open_prompt(request, &name, &query),
            // **The dialog, not the making.** `explorer new-project` is how a project is made with no
            // dialog at all; this is for driving the dialog itself, which is what every other modal
            // here is for. `--query` seeds the name, because that is what `query` means on the others.
            "background" => {
                self.close_every_modal();
                self.background_grid = Some(None);
                let pictures = self.background_names();
                ok(
                    request,
                    format!("Background is open with {} pictures", pictures.len()),
                    json!({
                        "open": "background",
                        "pictures": pictures,
                        "showing": self.settings.background_image,
                    }),
                )
            }
            "create-project" => {
                self.close_every_modal();
                let mut project =
                    crate::components::new_project_dialog::NewProject::beside(self.tree.root());
                if !query.trim().is_empty() {
                    project.name = query.clone();
                }
                if let Some(location) = request.text("path") {
                    project.location = location;
                }
                let folder = project.folder().to_string_lossy().into_owned();
                let refused = project.why_not();
                self.new_project = Some(project);
                ok(
                    request,
                    format!("Create Project is open, and would make {folder}"),
                    json!({ "open": "create-project", "folder": folder, "refused": refused }),
                )
            }
            other => no(
                request,
                code::USAGE,
                format!("There is no modal called {other}. `modal list` names them."),
            ),
        }
    }

    fn cli_modal_open_prompt(&mut self, request: &Request, name: &str, query: &str) -> Outcome {
        let path = match self.cli_path_argument(request, "path") {
            Some(path) => path,
            None if name == "rename" => match self.document().path() {
                Some(path) => path.to_path_buf(),
                None => return no(request, code::USAGE, "Say --path: which file to rename."),
            },
            None => self.tree.root().to_path_buf(),
        };
        if !path.exists() {
            return no(request, code::NOT_FOUND, format!("There is nothing at {}", path.display()));
        }
        self.close_every_modal();
        let mut prompt = match name {
            "new-file" => {
                if !path.is_dir() {
                    return no(
                        request,
                        code::USAGE,
                        format!("{} is not a folder; a new file goes in one.", path.display()),
                    );
                }
                Prompt::new(
                    "New File",
                    &format!(
                        "A new, empty file in {}. Any extension: example.txt, test.json, main.rs.",
                        crate::services::paths::the_useful_end_of(&path.display().to_string())
                    ),
                    "example.txt",
                    "Create",
                    Purpose::NewFile(path),
                )
            }
            _ => {
                let existing = path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_default();
                Prompt::new(
                    "Rename",
                    &format!("Rename {}.", path.display()),
                    &existing,
                    "Rename",
                    Purpose::Rename(path),
                )
            }
        };
        if !query.is_empty() {
            prompt.value = query.to_owned();
        }
        let title = prompt.title.clone();
        let value = prompt.value.clone();
        self.prompt = Some(prompt);
        ok(
            request,
            format!("{title} is open with {value} in its box"),
            json!({ "open": name, "query": value }),
        )
    }

    fn cli_modal_type(&mut self, request: &Request) -> Outcome {
        let text = request.text("text").unwrap_or_default();
        if let Some(picker) = &mut self.terminal_appearance {
            let column = picker.column.name();
            let list = picker.active();
            list.query = text.clone();
            list.refresh();
            let found = list.results().len();
            return ok(
                request,
                format!("{found} rows of the {column} list match {text}"),
                json!({ "query": text, "results": found, "column": column }),
            );
        }
        if let Some(palette) = &mut self.palette {
            palette.query = text.clone();
            palette.refresh();
            let found = palette.results().len();
            return ok(
                request,
                format!("{found} commands match {text}"),
                json!({ "query": text, "results": found }),
            );
        }
        if let Some(go) = &mut self.go_to_file {
            go.query = text.clone();
            let root = self.tree.root().to_path_buf();
            let files = self.tree.all_files().to_vec();
            go.refresh(&root, &files);
            let found = go.results().len();
            return ok(
                request,
                format!("{found} files match {text}"),
                json!({ "query": text, "results": found }),
            );
        }
        if let Some(project) = &mut self.new_project {
            // The name, because that is the field a person types in first and `query` meant the name
            // when the dialog was opened. `--path` is the other field, for the same reason.
            project.name = text.clone();
            if let Some(location) = request.text("path") {
                project.location = location;
            }
            project.problem = None;
            let folder = project.folder().to_string_lossy().into_owned();
            let refused = project.why_not();
            return ok(
                request,
                format!("Create Project would make {folder}"),
                json!({ "name": text, "folder": folder, "refused": refused }),
            );
        }
        if let Some(find) = &mut self.find_in_files {
            find.query = text.clone();
            if request.switch("match-case") {
                find.match_case = true;
            }
            let files = self.tree.all_files().to_vec();
            find.pump(&files);
            return ok(
                request,
                format!("Searching for {text}"),
                json!({ "query": text, "searching": true }),
            );
        }
        if self.settings_window.open {
            self.settings_window.search = text.clone();
            return ok(
                request,
                format!("Searching the settings for {text}"),
                json!({ "query": text }),
            );
        }
        if let Some(prompt) = &mut self.prompt {
            prompt.value = text.clone();
            return ok(request, format!("Put {text} in the box"), json!({ "query": text }));
        }
        // The Save dialog's name, and with `--folder` the folder it goes in. `task-2336`.
        let folder = request.text("folder").map(|folder| self.cli_path(&folder));
        if let Some(dialog) = &mut self.save_dialog {
            if !text.is_empty() {
                dialog.name = text.clone();
                dialog.problem = None;
            }
            if let Some(folder) = folder {
                if let Err(problem) = dialog.choose(&folder) {
                    return no(request, code::NOT_FOUND, problem);
                }
            }
            let target = dialog.target().to_string_lossy().into_owned();
            let refused = dialog.refusal();
            return ok(
                request,
                format!("Save would write {target}"),
                json!({ "query": dialog.name, "target": target, "refused": refused }),
            );
        }
        no(request, code::NOT_APPLICABLE, "No modal with a box in it is open.")
    }

    fn cli_modal_results(&mut self, request: &Request) -> Outcome {
        let limit = request.whole("limit").unwrap_or(50);
        if let Some(find) = &mut self.find_in_files {
            let files = self.tree.all_files().to_vec();
            find.pump(&files);
            if find.is_searching() && request.has("wait") {
                return Outcome::Hold(Waiting::ModalResults {
                    limit,
                    until: waits_for(request, "wait", DEFAULT_WAIT),
                });
            }
        }
        Outcome::Reply(self.modal_results_reply(request, limit))
    }

    /// What `modal results` answers, once there is something to answer with.
    pub(crate) fn modal_results_reply(&self, request: &Request, limit: usize) -> Reply {
        // The Save dialog's folder tree, as it is opened. `task-2336`.
        if let Some(dialog) = &self.save_dialog {
            let rows = dialog.rows();
            let shown: Vec<(usize, String, usize)> = rows
                .iter()
                .take(limit)
                .enumerate()
                .map(|(at, (folder, depth))| (at, folder.to_string_lossy().into_owned(), *depth))
                .collect();
            return Reply::done(
                &request.command,
                format!(
                    "{} folders are showing; {} is chosen",
                    rows.len(),
                    dialog.folder.display()
                ),
                json!({
                    "results": shown.iter().map(|(at, folder, depth)| json!({
                        "index": at, "folder": folder, "depth": depth,
                        "chosen": Path::new(folder) == dialog.folder,
                    })).collect::<Vec<Value>>(),
                    "total": rows.len(),
                    "lines": shown.iter().map(|(at, folder, depth)| format!("{at:<4}{}{folder}", "  ".repeat(*depth))).collect::<Vec<String>>(),
                }),
            );
        }
        if let Some(picker) = &self.terminal_appearance {
            let list = &picker.lists[picker.column.index()];
            let rows: Vec<Value> = list
                .results()
                .iter()
                .take(limit)
                .enumerate()
                .map(|(at, row)| json!({ "index": at, "label": row.command.label, "summary": row.command.menu }))
                .collect();
            let printed: Vec<String> = list
                .results()
                .iter()
                .take(limit)
                .enumerate()
                .map(|(at, row)| {
                    format!("{at:<4}{}{}", column(&row.command.label, 32), row.command.menu)
                })
                .collect();
            return Reply::done(
                &request.command,
                format!("{} rows of the {} list", list.results().len(), picker.column.name()),
                json!({
                    "column": picker.column.name(),
                    "results": rows,
                    "total": list.results().len(),
                    "chosen": list.chosen,
                    "lines": printed,
                }),
            );
        }
        if let Some(palette) = &self.palette {
            let rows: Vec<Value> = palette
                .results()
                .iter()
                .take(limit)
                .enumerate()
                .map(|(at, row)| {
                    json!({
                        "index": at,
                        "name": row.command.name,
                        "label": row.command.label,
                        "menu": row.command.menu,
                        "shortcut": row.command.shortcut,
                        "enabled": row.command.enabled,
                    })
                })
                .collect();
            let printed: Vec<String> = palette
                .results()
                .iter()
                .take(limit)
                .enumerate()
                .map(|(at, row)| {
                    format!("{at:<4}{}{}", column(&row.command.label, 32), row.command.menu)
                })
                .collect();
            return Reply::done(
                &request.command,
                format!("{} commands match {}", palette.results().len(), palette.query),
                json!({
                    "results": rows,
                    "total": palette.results().len(),
                    "chosen": palette.chosen,
                    "lines": printed,
                }),
            );
        }
        if let Some(go) = &self.go_to_file {
            let rows: Vec<Value> = go
                .results()
                .iter()
                .take(limit)
                .enumerate()
                .map(|(at, found)| {
                    json!({
                        "index": at,
                        "name": found.name,
                        "folder": found.folder,
                        "path": found.path.to_string_lossy(),
                        "score": found.score,
                    })
                })
                .collect();
            let printed: Vec<String> = go
                .results()
                .iter()
                .take(limit)
                .enumerate()
                .map(|(at, found)| format!("{at:<4}{}{}", column(&found.name, 32), found.folder))
                .collect();
            return Reply::done(
                &request.command,
                format!("{} files match {}", go.results().len(), go.query),
                json!({ "results": rows, "total": go.results().len(), "chosen": go.chosen, "lines": printed }),
            );
        }
        if let Some(find) = &self.find_in_files {
            let rows: Vec<Value> = find
                .hits()
                .iter()
                .take(limit)
                .enumerate()
                .map(|(at, hit)| {
                    json!({
                        "index": at,
                        "path": hit.path.to_string_lossy(),
                        "line": hit.line,
                        "text": hit.text,
                    })
                })
                .collect();
            let printed: Vec<String> = find
                .hits()
                .iter()
                .take(limit)
                .enumerate()
                .map(|(at, hit)| {
                    format!("{at:<4}{}:{} {}", hit.path.display(), hit.line, hit.text.trim())
                })
                .collect();
            return Reply::done(
                &request.command,
                format!(
                    "{} matches for {}{}",
                    find.hits().len(),
                    find.query,
                    if find.is_searching() { ", still searching" } else { "" }
                ),
                json!({
                    "results": rows,
                    "total": find.hits().len(),
                    "chosen": find.chosen,
                    "searching": find.is_searching(),
                    "lines": printed,
                }),
            );
        }
        Reply::failed(
            &request.command,
            code::NOT_APPLICABLE,
            "No modal with results in it is open.",
        )
    }

    fn cli_modal_choose(&mut self, request: &Request) -> Outcome {
        let Some(index) = request.whole("index") else {
            return no(request, code::USAGE, "Say which row, counting from 0.");
        };
        if let Some(picker) = &mut self.terminal_appearance {
            let column = picker.column.name();
            let list = picker.active();
            if index >= list.results().len() {
                return no(
                    request,
                    code::NOT_FOUND,
                    format!("There is no row {index}; there are {}.", list.results().len()),
                );
            }
            list.chosen = index;
            let label = list.chosen_command().map(|command| command.label.clone());
            return ok(
                request,
                format!(
                    "Chose row {index} of the {column} list, which every terminal now previews"
                ),
                json!({ "chosen": index, "label": label, "column": column }),
            );
        }
        if let Some(palette) = &mut self.palette {
            if index >= palette.results().len() {
                return no(
                    request,
                    code::NOT_FOUND,
                    format!("There is no row {index}; there are {}.", palette.results().len()),
                );
            }
            palette.chosen = index;
            let name = palette.chosen_command().map(|command| command.name.clone());
            return ok(
                request,
                format!("Chose row {index}"),
                json!({ "chosen": index, "name": name }),
            );
        }
        if let Some(go) = &mut self.go_to_file {
            if index >= go.results().len() {
                return no(
                    request,
                    code::NOT_FOUND,
                    format!("There is no row {index}; there are {}.", go.results().len()),
                );
            }
            go.chosen = index;
            let path = go.chosen_path().map(|path| path.to_string_lossy().to_string());
            return ok(
                request,
                format!("Chose row {index}"),
                json!({ "chosen": index, "path": path }),
            );
        }
        if let Some(find) = &mut self.find_in_files {
            if index >= find.hits().len() {
                return no(
                    request,
                    code::NOT_FOUND,
                    format!("There is no row {index}; there are {}.", find.hits().len()),
                );
            }
            find.chosen = index;
            return ok(request, format!("Chose row {index}"), json!({ "chosen": index }));
        }
        // A row of the Save dialog's tree is a folder, and choosing it opens it too. `task-2336`.
        if let Some(dialog) = &mut self.save_dialog {
            let Some((folder, _)) = dialog.rows().get(index).cloned() else {
                return no(
                    request,
                    code::NOT_FOUND,
                    format!("There is no row {index}; there are {}.", dialog.rows().len()),
                );
            };
            dialog.folder = folder.clone();
            dialog.open(&folder);
            return ok(
                request,
                format!("Chose {}", folder.display()),
                json!({ "chosen": index, "folder": folder.to_string_lossy() }),
            );
        }
        no(request, code::NOT_APPLICABLE, "No modal with a list in it is open.")
    }

    fn cli_modal_accept(&mut self, request: &Request, ctx: &egui::Context) -> Outcome {
        if request.has("index") {
            if let Outcome::Reply(reply) = self.cli_modal_choose(request) {
                if !reply.ok {
                    return Outcome::Reply(reply);
                }
            }
        }
        if let Some(picker) = self.terminal_appearance.take() {
            let chosen = picker.chosen();
            self.termoil_target = None;
            let said = self.keep_the_terminal_appearance(&chosen);
            return ok(
                request,
                said,
                json!({ "theme": self.settings.terminal_theme, "shader": self.settings.terminal_shader, "cursor_effect": self.settings.terminal_cursor_effect }),
            );
        }
        if let Some(palette) = self.palette.take() {
            let Some(command) = palette.chosen_command().cloned() else {
                self.palette = Some(palette);
                return no(
                    request,
                    code::NOT_FOUND,
                    "Nothing is chosen, so there is nothing to run.",
                );
            };
            if !command.enabled {
                // Refused with the reason rather than run, which is what the palette itself does
                // with a dimmed row — and it is left open, because being told why is the answer.
                self.palette = Some(palette);
                return no(
                    request,
                    code::NOT_APPLICABLE,
                    format!(
                        "{} cannot be used just now. It is on the {} menu.",
                        command.label, command.menu
                    ),
                );
            }
            let name = command.name.clone();
            self.run_action(command.action, ctx);
            return ok(
                request,
                self.message.clone().unwrap_or_else(|| format!("Ran {name}")),
                json!({ "ran": name, "message": self.message }),
            );
        }
        if let Some(go) = self.go_to_file.take() {
            let Some(path) = go.chosen_path() else {
                self.go_to_file = Some(go);
                return no(
                    request,
                    code::NOT_FOUND,
                    "Nothing is chosen, so there is nothing to open.",
                );
            };
            if let Err(reason) = self.open_path_permanently(&path) {
                return no(request, code::FAILED, reason);
            }
            return ok(
                request,
                format!("Opened {}", path.display()),
                json!({ "path": path.to_string_lossy(), "tab": self.files.active_index() }),
            );
        }
        if let Some(find) = self.find_in_files.take() {
            let Some(hit) = find.chosen_hit().cloned() else {
                self.find_in_files = Some(find);
                return no(
                    request,
                    code::NOT_FOUND,
                    "Nothing is chosen, so there is nothing to open.",
                );
            };
            self.open_the_match(&hit.path, hit.offset.clone());
            let at = self.caret_position();
            return ok(
                request,
                format!("Opened {} at line {}", hit.path.display(), hit.line),
                json!({
                    "path": hit.path.to_string_lossy(),
                    "line": hit.line,
                    "caret": { "line": at.line, "column": at.column },
                }),
            );
        }
        if self.settings_window.open {
            self.settings_window.open = false;
            return done(request, "Closed Settings.");
        }
        if self.about.take().is_some() {
            // There is nothing to accept in the About box, so its one button and `modal accept` do
            // the same thing the Close button does.
            return done(request, "Closed About Unluminous.");
        }
        if let Some(project) = self.new_project.take() {
            // Through `make_the_project`, which is the one place a project is made — so the dialog's
            // own button, this, and `explorer new-project` are one thing.
            if let Some(problem) = project.why_not() {
                let folder = project.folder().to_string_lossy().into_owned();
                self.new_project = Some(project);
                return no(request, code::NOT_APPLICABLE, format!("{problem} ({folder})"));
            }
            let folder = project.folder();
            return match self.make_the_project(&folder, project.git, project.in_a_tab) {
                Ok(()) => ok(
                    request,
                    format!("Made {}", folder.display()),
                    json!({ "folder": folder.to_string_lossy(), "git": project.git }),
                ),
                Err(problem) => no(request, code::REFUSED, problem),
            };
        }
        if let Some(prompt) = self.prompt.take() {
            let value = prompt.value.clone();
            self.run_prompt(prompt);
            return ok(
                request,
                self.message.clone().unwrap_or_else(|| format!("Confirmed with {value}")),
                json!({ "value": value, "message": self.message }),
            );
        }
        // The Templates manager: `OK`, which writes every change and closes it. `task-2336`.
        if let Some(dialog) = self.template_manager.take() {
            self.answer_the_template_manager(
                dialog,
                crate::components::templates_dialog::Answer::Ok,
            );
            return match self.template_manager.as_ref().and_then(|dialog| dialog.said.clone()) {
                Some((problem, true)) => no(request, code::REFUSED, problem),
                _ => ok(
                    request,
                    self.message.clone().unwrap_or_else(|| "Saved the templates".to_owned()),
                    json!({ "message": self.message }),
                ),
            };
        }
        // The Save dialog: Save, or `--discard` for its `Don't Save`. Through the function its buttons call.
        if let Some(dialog) = self.save_dialog.take() {
            let answer = match request.switch("discard") {
                true => crate::components::save_dialog::Answer::DontSave,
                false => crate::components::save_dialog::Answer::Save,
            };
            return match self.answer_the_save_dialog(dialog, answer) {
                Ok(said) => ok(request, said.clone(), json!({ "message": said })),
                Err(problem) => no(request, code::REFUSED, problem),
            };
        }
        if let Some(question) = self.confirmation.take() {
            // Through the same function the dialog's button goes through, so a question answered
            // from a script and one answered by hand are the same answer.
            let label = self.answer_the_question(question.answer);
            return ok(request, format!("Confirmed: {label}"), json!({ "confirmed": label }));
        }
        if self.git.as_ref().is_some_and(|git| git.panel.open) {
            return no(
                request,
                code::NOT_APPLICABLE,
                "The commit panel needs a message and files chosen; drive it with `git action` instead.",
            );
        }
        let _ = ctx;
        no(request, code::NOT_APPLICABLE, "No modal is open.")
    }

    fn cli_modal_cancel(&mut self, request: &Request) -> Outcome {
        let Some(name) = self.open_modal() else {
            return no(request, code::NOT_APPLICABLE, "No modal is open.");
        };
        self.close_every_modal();
        ok(request, format!("Shut {name}"), json!({ "closed": name }))
    }

    /// Shut whatever is open, which is what opening another one does and what Escape does.
    ///
    /// `pub(crate)` because `run_action` is in `app::mod`, two modules up from here rather than one,
    /// and `About Unluminous` shuts the others exactly as `modal open` does.
    pub(crate) fn close_every_modal(&mut self) {
        self.palette = None;
        self.put_the_terminal_appearance_back();
        self.go_to_file = None;
        self.find_in_files = None;
        self.about = None;
        // The report's draft is kept; only its modal is put away. `task-2276`.
        if let Some(report) = self.report.as_mut() {
            report.showing = false;
        }
        // The offer the dialog showed is deleted on the board when the dialog goes. `task-30`.
        if self.pair_dialog.showing {
            self.close_the_pair_dialog();
        }
        // A setup run carries on while its dialog is put away. `task-2301`.
        self.setup.showing = false;
        self.settings_window.open = false;
        self.prompt = None;
        self.save_dialog = None;
        self.template_manager = None;
        self.new_project = None;
        self.background_grid = None;
        self.confirmation = None;
        self.breakpoint_dialog = None;
        self.evaluate = None;
        if let Some(git) = self.git.as_mut() {
            git.panel.open = false;
            git.dialogs.open = None;
        }
    }

    fn cli_modal_geometry(
        &mut self,
        request: &Request,
        verb: &str,
        ctx: &egui::Context,
    ) -> Outcome {
        let Some(name) = self.open_modal() else {
            return no(request, code::NOT_APPLICABLE, "No modal is open.");
        };
        let Some(id) = modal_id(&name) else {
            return no(request, code::NOT_APPLICABLE, format!("{name} cannot be moved."));
        };
        let Some(rect) = modal::drawn(ctx, id) else {
            return no(
                request,
                code::NOT_APPLICABLE,
                format!("{name} has not been drawn yet, so there is nothing to move."),
            );
        };
        if verb == "reset" {
            modal::reset_placement(ctx, id);
            return done(request, format!("Put {name} back in the middle."));
        }
        let mut placement = modal::placement(ctx, id);
        // In the window's points, which `modal state` reports, and divided by the interface's zoom on
        // the way in. See `in_window_points`.
        let zoom = ctx.zoom_factor();
        let read = |name: &str| request.number(name).map(|value| value as f32 / zoom);
        let message = if verb == "move" {
            let x = read("x").unwrap_or(rect.min.x);
            let y = read("y").unwrap_or(rect.min.y);
            placement.offset += egui::Pos2::new(x, y) - rect.min;
            format!("Moved {name} to {:.0}, {:.0}", x * zoom, y * zoom)
        } else {
            let width = read("width").unwrap_or(rect.width());
            let height = read("height").unwrap_or(rect.height());
            placement.grown += egui::Vec2::new(width, height) - rect.size();
            format!("Made {name} {:.0} by {:.0}", width * zoom, height * zoom)
        };
        modal::set_placement(ctx, id, placement);
        ctx.request_repaint();
        done(request, message)
    }
}

/// `modal zoom` — how big the modal that is open is drawn. `task-2198`.
///
/// Asked of egui rather than of `open_modal`, because the modal in front may be one a plugin drew, such as
/// the Agent Tasks ticket, which `modal open` has no name for. Its zoom is kept under its own egui id by
/// `components::modal`, which is the same place the wheel and the keys change it.
fn cli_modal_zoom(request: &Request, ctx: &egui::Context) -> Outcome {
    let Some(id) = modal::the_open_one(ctx) else {
        return no(request, code::NOT_APPLICABLE, "No modal is open.");
    };
    let asked = request.text("factor").map(|said| said.trim().to_owned());
    match asked.as_deref() {
        None | Some("") => {}
        Some("reset") => modal::set_zoom(ctx, id, settings::DEFAULT_ZOOM),
        // Refused rather than clamped, for the reason `panel zoom` gives.
        Some(said) => match said.parse::<f32>() {
            Ok(factor)
                if factor.is_finite()
                    && (settings::MIN_ZOOM..=settings::MAX_ZOOM).contains(&factor) =>
            {
                modal::set_zoom(ctx, id, factor);
            }
            _ => {
                return no(
                    request,
                    code::USAGE,
                    format!(
                        "`{said}` is not a zoom: say a number between {:.1} and {:.1}, or `reset`.",
                        settings::MIN_ZOOM,
                        settings::MAX_ZOOM
                    ),
                )
            }
        },
    }
    let zoom = modal::zoom_of(ctx, id);
    ok(request, format!("The modal is at {zoom:.2}x"), json!({ "zoom": zoom }))
}

/// The modals `modal open` knows, and what each one is.
const MODALS: &[(&str, &str)] = &[
    ("command-palette", "Find Action: find a menu entry by part of its wording and run it."),
    (
        "terminal-appearance",
        "The terminal's Termoil theme, shader and cursor effect in three lists, each previewed in every terminal as it is chosen. `modal type` filters and `modal choose` picks in the list that has the keys; `action run termoil-choose-theme`, `termoil-choose-shader` or `termoil-choose-cursor-effect` gives a list the keys; `modal accept` keeps all three and `modal cancel` puts them back.",
    ),
    ("go-to-file", "Find a file in the project by part of its name and open it."),
    ("find-in-files", "Search every file's text, with the chosen file shown underneath."),
    (
        "settings",
        "Edit -> Settings: the font, the background, the gutter, the plugins, the terminal.",
    ),
    ("about", "Who wrote Unluminous, what version this is and when it was built."),
    ("report", "Report an issue or ask for a feature on GitHub. The `report` commands drive it in full."),
    ("pair-phone", "Pair a Phone: a QR code and a typed code for the phone app, the addresses it can use with a test of each, and how to set up Tailscale. The `pair` commands drive it in full."),
    ("setup", "Set Up Unluminous: the command line tool, the coding agents, the speech model and the microphone. The `setup` commands drive it in full."),
    ("new-file", "Make an empty file in a folder. Takes --path."),
    (
        "background",
        "Settings -> Appearance -> Behind: the grid of backgrounds. `background list`, `background use` and `background remove` do the same things with no dialog.",
    ),
    (
        "create-project",
        "File -> Create Project: a name, a location and whether to start a git repository. Takes --query for the name and --path for the location. `explorer new-project` does the whole thing with no dialog.",
    ),
    ("rename", "Rename a file or a folder. Takes --path."),
    (
        "templates",
        "The Templates manager: every file template and include, the person's and the project's. Takes --query for the one to choose. `explorer template-set` and `template-remove` change one with no dialog.",
    ),
    (
        "save",
        "The Save dialog for a tab with no file: a folder tree and a name. Opened by `tab save` or by closing such a tab; `modal type <name> --folder <folder>` fills it and `modal accept` saves, `--discard` closes without saving.",
    ),
];

/// The egui id a modal is drawn under, which is what its placement is remembered against.
fn modal_id(name: &str) -> Option<&'static str> {
    Some(match name {
        "command-palette" => "unluminous-command-palette",
        "terminal-appearance" => crate::components::terminal_appearance::ID,
        "go-to-file" => "unluminous-go-to-file",
        "find-in-files" => "unluminous-find-in-files",
        "settings" => "unluminous-settings",
        "about" => "unluminous-about",
        "report" => crate::components::report_dialog::ID,
        "pair-phone" => crate::components::pair_dialog::ID,
        "setup" => crate::components::setup_dialog::ID,
        "new-file" | "rename" | "prompt" => "unluminous-prompt",
        "save" => crate::components::save_dialog::ID,
        "templates" => crate::components::templates_dialog::ID,
        "create-project" => "unluminous-new-project",
        "background" => "unluminous-background",
        "confirmation" => "unluminous-confirmation",
        "commit" => crate::components::git_panel::COMMIT,
        "git-dialog" => crate::components::git_dialogs::GIT_DIALOG,
        _ => return None,
    })
}

/// Which of the two prompts is open, by the name `modal open` takes.
fn prompt_name(prompt: &Prompt) -> &'static str {
    match prompt.purpose {
        Purpose::NewFile(_) => "new-file",
        Purpose::Rename(_) => "rename",
        _ => "prompt",
    }
}

fn settings_page(name: &str) -> Option<crate::settings::Page> {
    use crate::settings::Page;
    Some(match name.trim().to_lowercase().as_str() {
        "appearance" => Page::Appearance,
        "theme" => Page::Theme,
        "keymap" | "keyboard" | "shortcuts" | "keys" => Page::Keymap,
        "editor" => Page::Editor,
        "plugins" => Page::Plugins,
        "terminal" => Page::Terminal,
        "mcp" => Page::Mcp,
        "ai" | "ai-configuration" | "endpoints" => Page::Ai,
        "voice" | "speech" | "dictation" | "microphone" => Page::Voice,
        "phones" | "phone" | "pairing" | "pair" => Page::Phones,
        "tasks-board" | "board" | "tasks" => Page::TasksBoard,
        _ => return None,
    })
}

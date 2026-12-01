//! `explorer` -- the file tree: selecting, creating, deleting, moving and reading the project's
//! files.

use super::*;

impl UnluminousApp {
    pub(crate) fn cli_explorer(&mut self, request: &Request, verb: &str) -> Outcome {
        match verb {
            // **Through `show_a_panel`, which is where the two rules live** (`task-1984` A9). Writing
            // `explorer_visible` here left a pane maximised beside a showing explorer, which is a
            // state no pointer can produce, and `explorer hide` with the editing area already hidden
            // left a window with nothing in it. `terminal` and `space` have always gone this way.
            "show" | "hide" | "toggle" => {
                let wanted = match verb {
                    "show" => true,
                    "hide" => false,
                    _ => !self.explorer_visible,
                };
                self.show_a_panel(crate::app::dock::Panel::Explorer, wanted);
                ok(
                    request,
                    if self.explorer_visible {
                        "The explorer is showing."
                    } else {
                        "The explorer is hidden."
                    },
                    json!({ "visible": self.explorer_visible, "width": self.panes.explorer_width }),
                )
            }
            "width" => {
                if let Some(points) = request.number("points") {
                    self.panes.explorer_width =
                        (points as f32).clamp(settings::EXPLORER_MIN, settings::EXPLORER_MAX);
                    self.unsaved_settings = true;
                }
                ok(
                    request,
                    format!("The explorer is {} points wide", self.panes.explorer_width),
                    json!({ "width": self.panes.explorer_width }),
                )
            }
            "filter" => {
                self.filter = request.text("text").unwrap_or_default();
                let matched = self.tree.matching(&self.filter).len();
                ok(
                    request,
                    if self.filter.is_empty() {
                        "The filter box is empty.".to_owned()
                    } else {
                        format!("{matched} files match {}", self.filter)
                    },
                    json!({ "filter": self.filter, "matches": matched }),
                )
            }
            "select-open-file" => {
                self.select_the_open_file();
                match self.files.active().path() {
                    Some(path) => ok(
                        request,
                        format!("The explorer is showing {}", path.display()),
                        json!({ "path": path.to_string_lossy(), "visible": self.explorer_visible }),
                    ),
                    None => no(
                        request,
                        code::NOT_APPLICABLE,
                        "The tab that is showing has never been saved, so there is no row to select.",
                    ),
                }
            }
            "new-file" if request.has("template") => self.cli_explorer_new_from_template(request),
            "new-file" => self.cli_explorer_new(request, false),
            "templates" if request.has("name") => self.cli_explorer_template(request),
            "templates" => self.cli_explorer_templates(request),
            "template-set" => self.cli_explorer_template_set(request),
            "template-remove" => self.cli_explorer_template_remove(request),
            "save-template" => self.cli_explorer_save_template(request),
            "new-folder" => self.cli_explorer_new(request, true),
            "new-project" => self.cli_explorer_new_project(request),
            "reload" => {
                self.tree.reload();
                ok(
                    request,
                    format!("Read {} again", self.tree.root().display()),
                    json!({ "files": self.tree.file_count() }),
                )
            }
            "select" => self.cli_explorer_select(request),
            "choose" => self.cli_explorer_choose(request),
            "copy-in" => self.cli_explorer_copy_in(request),
            "delete" => self.cli_explorer_delete(request),
            "move" => self.cli_explorer_move(request),
            "expand" => self.cli_explorer_expand(request),
            "collapse" => self.cli_explorer_collapse(request),
            "tree" => self.cli_explorer_tree(request),
            "files" => self.cli_explorer_files(request),
            "reveal" => match self.cli_path_argument(request, "path") {
                Some(path) if path.exists() => {
                    crate::services::launcher::reveal(&path);
                    done(request, format!("Showing {} in the file manager", path.display()))
                }
                Some(path) => {
                    no(request, code::NOT_FOUND, format!("There is nothing at {}", path.display()))
                }
                None => no(request, code::USAGE, "Say which path to show."),
            },
            _ => unknown(request),
        }
    }

    /// `explorer select` — set the row the explorer's cursor is on, or read it.
    fn cli_explorer_select(&mut self, request: &Request) -> Outcome {
        if let Some(path) = self.cli_path_argument(request, "path") {
            if !path.exists() {
                return no(
                    request,
                    code::NOT_FOUND,
                    format!("There is nothing at {}", path.display()),
                );
            }
            self.explorer_visible = true;
            self.tree.expand(&path);
            self.pick_in_the_explorer(path, crate::components::explorer::Pick::Only);
            self.focus = crate::app::Focus::Explorer;
        }
        match &self.selected {
            Some(path) => ok(
                request,
                format!("Selected {}", path.display()),
                json!({ "selected": path.to_string_lossy(), "focused": self.focus == crate::app::Focus::Explorer }),
            ),
            None => ok(
                request,
                "Nothing is selected in the explorer.",
                json!({ "selected": null, "focused": self.focus == crate::app::Focus::Explorer }),
            ),
        }
    }

    /// `explorer choose` — pick a row the way a click with or without a modifier does, through the same
    /// `pick_in_the_explorer` a click goes through.
    fn cli_explorer_choose(&mut self, request: &Request) -> Outcome {
        let Some(path) = self.cli_path_argument(request, "path") else {
            return no(request, code::USAGE, "Say which row to choose.");
        };
        if !path.exists() {
            return no(request, code::NOT_FOUND, format!("There is nothing at {}", path.display()));
        }
        let pick = if request.switch("range") {
            crate::components::explorer::Pick::Range
        } else if request.switch("add") {
            crate::components::explorer::Pick::Toggle
        } else {
            crate::components::explorer::Pick::Only
        };
        self.explorer_visible = true;
        if let Some(folder) = path.parent() {
            self.tree.expand(folder);
        }
        self.pick_in_the_explorer(path, pick);
        self.focus = crate::app::Focus::Explorer;
        let chosen: Vec<String> =
            self.explorer_choice().iter().map(|path| path.to_string_lossy().to_string()).collect();
        ok(
            request,
            match chosen.len() {
                1 => format!("Chose {}", chosen[0]),
                count => format!("{count} rows are chosen"),
            },
            json!({ "chosen": chosen }),
        )
    }

    /// `explorer copy-in` — what dropping a file from another program on the explorer does.
    fn cli_explorer_copy_in(&mut self, request: &Request) -> Outcome {
        let (Some(path), Some(folder)) =
            (self.cli_path_argument(request, "path"), self.cli_path_argument(request, "folder"))
        else {
            return no(request, code::USAGE, "Say what to copy in and which folder it goes into.");
        };
        if !path.exists() {
            return no(request, code::NOT_FOUND, format!("There is nothing at {}", path.display()));
        }
        if !folder.is_dir() || !folder.starts_with(self.tree.root()) {
            return no(
                request,
                code::NOT_FOUND,
                format!("{} is not a folder of the project", folder.display()),
            );
        }
        self.copy_in(&[path], &folder);
        match &self.selected {
            Some(arrived) if arrived.starts_with(&folder) => ok(
                request,
                format!("Copied in {}", arrived.display()),
                json!({ "path": arrived.to_string_lossy() }),
            ),
            _ => no(
                request,
                code::FAILED,
                self.message.clone().unwrap_or_else(|| "Nothing was copied in.".to_owned()),
            ),
        }
    }

    /// `explorer new-project` — the whole of `File -> Create Project...` with no dialog in front of it.
    ///
    /// It goes through `UnluminousApp::make_the_project`, which is the one place a project is made, so a
    /// project an agent makes and one a person makes are the same thing — `run_cli`'s own rule.
    /// `new_project_dialog::NewProject::why_not` is the one set of refusals, so the command and the
    /// dialog cannot disagree about what a project name is either.
    fn cli_explorer_new_project(&mut self, request: &Request) -> Outcome {
        use crate::components::new_project_dialog::NewProject;
        let Some(name) = request.text("name") else {
            return no(request, code::USAGE, "Say what the project is called.");
        };
        // Beside the project that is open when no location is given, which is where the dialog starts.
        let location = match request.text("location") {
            Some(said) => std::path::PathBuf::from(said),
            None => self.tree.root().parent().unwrap_or(self.tree.root()).to_path_buf(),
        };
        let wanted = NewProject {
            name,
            location: location.display().to_string(),
            git: !request.switch("no-git"),
            problem: None,
            in_a_tab: request.switch("tab"),
        };
        if let Some(problem) = wanted.why_not() {
            return no(request, code::NOT_APPLICABLE, problem);
        }
        let folder = wanted.folder();
        match self.make_the_project(&folder, wanted.git, wanted.in_a_tab) {
            Ok(()) => ok(
                request,
                format!("Made {}", folder.display()),
                json!({ "folder": folder.to_string_lossy(), "git": wanted.git, "tab": wanted.in_a_tab }),
            ),
            Err(problem) => no(request, code::REFUSED, problem),
        }
    }

    /// `explorer new-file` and `explorer new-folder` — make one, with no dialog in front of it.
    ///
    /// The menu asks for a name in a prompt because a menu entry has nowhere else to get one; the
    /// command line has already been told. `task-1693` asks for the folder half, and the file half
    /// is here beside it because there was no way to make either from a script.
    ///
    /// The folders above are made too, which is what anybody typing a path with a slash in it means.
    /// A path that is already there is refused rather than emptied.
    /// `explorer new-file <path> --template <name> [--set KEY=VALUE]`: `New -> <type>` with no prompts.
    /// The template's extension is added to the path when it does not end with it. `task-2336`.
    fn cli_explorer_new_from_template(&mut self, request: &Request) -> Outcome {
        let Some(path) = self.cli_path_argument(request, "path") else {
            return no(request, code::USAGE, "Say where the file goes.");
        };
        let template = request.text("template").unwrap_or_default();
        let given = match super::cli_tab::template_values(request) {
            Ok(given) => given,
            Err(problem) => return no(request, code::USAGE, problem),
        };
        if let Some(missing) = self.a_template_variable_not_given(&template, &given) {
            return no(request, code::USAGE, missing);
        }
        let templates = self.file_templates();
        let path = match crate::services::file_templates::find(&templates, &template) {
            Some(found) => {
                let name =
                    path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                path.with_file_name(crate::services::file_templates::file_name_for(found, &name))
            }
            None => path,
        };
        match self.make_a_file_from_a_template(&path, &template, &given) {
            Ok(made) => ok(
                request,
                format!("Made {} from {template}", made.display()),
                json!({ "path": made.to_string_lossy(), "template": template }),
            ),
            Err(problem) => no(request, code::REFUSED, problem),
        }
    }

    /// `explorer templates`: every template, where it came from and what it asks for. `task-2336`.
    fn cli_explorer_templates(&mut self, request: &Request) -> Outcome {
        let project = self.tree.root().to_path_buf();
        let settings = self.templates_settings_folder();
        let templates = self.file_templates();
        let rows: Vec<Value> = templates
            .iter()
            .map(|template| {
                let includes = crate::services::file_templates::includes_for(template.scope, &project, settings.as_deref());
                json!({
                    "name": template.name,
                    "slug": template.slug(),
                    "extension": template.extension,
                    "scope": template.scope.name(),
                    "asks": crate::services::file_templates::variables_asked(&template.body, includes.as_deref()),
                })
            })
            .collect();
        let printed: Vec<String> = templates
            .iter()
            .map(|template| {
                format!(
                    "{}{}.{}",
                    column(&template.name, 24),
                    column(template.scope.name(), 10),
                    template.extension
                )
            })
            .collect();
        lines(
            request,
            format!("{} templates", templates.len()),
            printed,
            json!({
                "templates": rows,
                "user": settings.map(|folder| crate::services::file_templates::user_folder(&folder).to_string_lossy().into_owned()),
                "project": crate::services::file_templates::project_folder(&project).to_string_lossy(),
            }),
        )
    }

    /// The draft the Templates manager would hold for `name`, in the project's templates with `--project` and the
    /// person's otherwise, among the includes with `--include`, with its place in `drafts`.
    fn a_template_draft(
        &self,
        request: &Request,
        name: &str,
    ) -> (Vec<crate::services::file_templates::Draft>, Option<usize>) {
        use crate::services::file_templates::{self, Scope};
        let drafts =
            file_templates::drafts(self.tree.root(), self.templates_settings_folder().as_deref());
        let project = request.switch("project");
        let include = request.switch("include");
        let at = drafts.iter().position(|draft| {
            !draft.removed
                && draft.include == include
                && (draft.template.scope == Scope::Project) == project
                && (draft.template.name.eq_ignore_ascii_case(name.trim())
                    || draft.template.slug() == file_templates::slug(name))
        });
        (drafts, at)
    }

    /// `explorer templates <name> [--project] [--include]`: one template in full, as the manager shows it.
    /// `task-2336`.
    fn cli_explorer_template(&mut self, request: &Request) -> Outcome {
        let name = request.text("name").unwrap_or_default();
        let (drafts, at) = self.a_template_draft(request, &name);
        let Some(draft) = at.map(|at| &drafts[at]) else {
            return no(
                request,
                code::NOT_FOUND,
                format!("There is no template called {name} there."),
            );
        };
        let template = &draft.template;
        ok(
            request,
            template.body.clone(),
            json!({
                "name": template.name,
                "extension": template.extension,
                "fileName": template.file_name,
                "body": template.body,
                "scope": template.scope.name(),
                "include": draft.include,
                "builtIn": draft.is_built_in(),
                "changed": draft.differs_from_the_original(),
                "asks": crate::services::file_templates::variables_asked(&template.body, None),
            }),
        )
    }

    /// `explorer template-set <name> [--extension] [--body] [--file-name] [--rename] [--project] [--include]`: the
    /// manager's fields with no dialog. A template that is not there is made. `task-2336`.
    fn cli_explorer_template_set(&mut self, request: &Request) -> Outcome {
        use crate::services::file_templates::{self, Draft, Scope};
        let name = request.text("name").unwrap_or_default();
        let (mut drafts, at) = self.a_template_draft(request, &name);
        let at = match at {
            Some(at) => at,
            None => {
                let scope = if request.switch("project") { Scope::Project } else { Scope::User };
                drafts.push(Draft::new(name.trim(), scope, request.switch("include")));
                drafts.len() - 1
            }
        };
        let template = &mut drafts[at].template;
        if let Some(extension) = request.text("extension") {
            template.extension = extension.trim().trim_start_matches('.').to_owned();
        }
        if let Some(body) = request.text("body") {
            template.body = body;
        }
        if let Some(file) = request.text("body-file") {
            match std::fs::read_to_string(self.cli_path(&file)) {
                Ok(text) => template.body = text.replace("\r\n", "\n"),
                Err(problem) => {
                    return no(
                        request,
                        code::NOT_FOUND,
                        format!("Unluminous could not read {file}: {problem}"),
                    )
                }
            }
        }
        if let Some(pattern) = request.text("file-name") {
            template.file_name = pattern.trim().to_owned();
        }
        if let Some(renamed) = request.text("rename") {
            if drafts[at].is_built_in() {
                return no(
                    request,
                    code::REFUSED,
                    "A built in template keeps its name. Copy it to make one of your own.",
                );
            }
            drafts[at].template.name = renamed.trim().to_owned();
        }
        let named = drafts[at].template.name.clone();
        match file_templates::apply(
            &drafts,
            self.tree.root(),
            self.templates_settings_folder().as_deref(),
        ) {
            Ok(changed) => {
                self.tree.reload();
                ok(
                    request,
                    format!("Saved the template {named}"),
                    json!({ "name": named, "changed": changed }),
                )
            }
            Err(problem) => no(request, code::REFUSED, problem),
        }
    }

    /// `explorer template-remove <name> [--project] [--include]`: the manager's `Remove`, or `Reset` for a built in
    /// template, which is put back as Unluminous ships it. `task-2336`.
    fn cli_explorer_template_remove(&mut self, request: &Request) -> Outcome {
        use crate::services::file_templates;
        let name = request.text("name").unwrap_or_default();
        let (mut drafts, at) = self.a_template_draft(request, &name);
        let Some(at) = at else {
            return no(
                request,
                code::NOT_FOUND,
                format!("There is no template called {name} there."),
            );
        };
        let reset = drafts[at].is_built_in();
        match reset {
            true => match file_templates::original(&drafts[at].template.name) {
                Some(shipped) => drafts[at].template = shipped,
                None => {
                    return no(request, code::NOT_FOUND, format!("There is no built in {name}."))
                }
            },
            false => drafts[at].removed = true,
        }
        match file_templates::apply(
            &drafts,
            self.tree.root(),
            self.templates_settings_folder().as_deref(),
        ) {
            Ok(_) => {
                self.tree.reload();
                let said = match reset {
                    true => format!("Put {name} back as Unluminous ships it"),
                    false => format!("Removed the template {name}"),
                };
                ok(request, said, json!({ "name": name, "reset": reset }))
            }
            Err(problem) => no(request, code::REFUSED, problem),
        }
    }

    /// `explorer save-template <path> --name <name> [--project]`: `Save File as Template`. `task-2336`.
    fn cli_explorer_save_template(&mut self, request: &Request) -> Outcome {
        let Some(path) = self.cli_path_argument(request, "path") else {
            return no(request, code::USAGE, "Say which file the template is made from.");
        };
        let name = request.text("name").unwrap_or_else(|| {
            path.file_stem().map(|stem| stem.to_string_lossy().to_string()).unwrap_or_default()
        });
        match self.save_a_file_as_a_template(&path, &name, request.switch("project")) {
            Ok(saved) => ok(
                request,
                format!("Saved the template {}", saved.display()),
                json!({ "template": saved.to_string_lossy(), "name": name }),
            ),
            Err(problem) => no(request, code::REFUSED, problem),
        }
    }

    fn cli_explorer_new(&mut self, request: &Request, directory: bool) -> Outcome {
        let what = if directory { "folder" } else { "file" };
        let Some(path) = self.cli_path_argument(request, "path") else {
            return no(request, code::USAGE, format!("Say where the {what} goes."));
        };
        if path.exists() {
            return no(
                request,
                code::NOT_APPLICABLE,
                format!("There is already something at {}", path.display()),
            );
        }
        let above = match directory {
            true => Some(path.as_path()),
            false => path.parent(),
        };
        if let Some(above) = above {
            if let Err(problem) = std::fs::create_dir_all(above) {
                return no(
                    request,
                    code::REFUSED,
                    format!("Unluminous could not make {}: {problem}", above.display()),
                );
            }
        }
        if !directory {
            if let Err(problem) = std::fs::write(&path, "") {
                return no(
                    request,
                    code::REFUSED,
                    format!("Unluminous could not make {}: {problem}", path.display()),
                );
            }
        }
        self.tree.reload();
        self.tree.expand(&path);
        // The file was made whatever happens next, so this stays an `ok` -- but whether it also
        // *opened* is a second fact and the reply says which, rather than letting a caller infer a
        // tab that is not there. `task-1804` §7.2.
        let opened = if directory { None } else { self.open_path_permanently(&path).err() };
        self.selected = Some(path.clone());
        let said = match &opened {
            None => format!("Made {}", path.display()),
            Some(reason) => format!("Made {}, and it did not open: {reason}", path.display()),
        };
        ok(
            request,
            said,
            json!({
                "path": path.to_string_lossy(),
                "directory": directory,
                "opened": !directory && opened.is_none(),
            }),
        )
    }

    /// `explorer delete` — throw a file away, with no question in front of it.
    ///
    /// The question the menu asks exists so that a click cannot destroy something by accident.
    /// Typing this command is the deliberate act, so asking again would be asking twice.
    fn cli_explorer_delete(&mut self, request: &Request) -> Outcome {
        let Some(path) = self.cli_path_argument(request, "path") else {
            return no(request, code::USAGE, "Say which path to delete.");
        };
        if !path.exists() {
            return no(request, code::NOT_FOUND, format!("There is nothing at {}", path.display()));
        }
        if path == *self.tree.root() {
            return no(
                request,
                code::NOT_APPLICABLE,
                "The project folder itself cannot be deleted from here.",
            );
        }
        self.delete_path(&path);
        let message = self.message.clone().unwrap_or_default();
        ok(
            request,
            message,
            json!({
                "deleted": path.to_string_lossy(),
                "destination": crate::services::recycle::destination().name(),
                "gone": !path.exists(),
            }),
        )
    }

    /// `explorer move` — move a path and rewrite what names it.
    fn cli_explorer_move(&mut self, request: &Request) -> Outcome {
        let Some(path) = self.cli_path_argument(request, "path") else {
            return no(request, code::USAGE, "Say which path to move.");
        };
        let Some(folder) = self.cli_path_argument(request, "folder") else {
            return no(request, code::USAGE, "Say which folder it goes into.");
        };
        if !path.exists() {
            return no(request, code::NOT_FOUND, format!("There is nothing at {}", path.display()));
        }
        if !folder.is_dir() {
            return no(request, code::NOT_FOUND, format!("{} is not a folder.", folder.display()));
        }
        if folder == path || folder.starts_with(&path) {
            return no(request, code::NOT_APPLICABLE, "A folder cannot be moved into itself.");
        }
        let name = path.file_name().map(|name| name.to_owned()).unwrap_or_default();
        let target = folder.join(&name);
        let refactor = !request.switch("no-refactor");
        if request.switch("dry-run") {
            let started = std::time::Instant::now();
            let plan = match refactor {
                true => self.plan_a_move(&path, &target),
                false => crate::services::file_move::Plan::default(),
            };
            let elapsed = started.elapsed().as_secs_f64() * 1000.0;
            let files: Vec<serde_json::Value> = plan
                .files
                .iter()
                .map(|file| {
                    json!({
                        "path": file.path.to_string_lossy(),
                        "edits": file.edits.len(),
                        "changes": file
                            .edits
                            .iter()
                            .map(|(range, text)| json!({ "from": range.start, "to": range.end, "text": text }))
                            .collect::<Vec<_>>(),
                    })
                })
                .collect();
            return ok(
                request,
                format!(
                    "Would move {} to {} \u{00B7} {} \u{00B7} worked out in {elapsed:.1} ms",
                    path.display(),
                    folder.display(),
                    plan.sentence()
                ),
                json!({
                    "from": path.to_string_lossy(),
                    "to": target.to_string_lossy(),
                    "moved": plan.moved.len(),
                    "references": plan.references(),
                    "files": files,
                    "notes": plan.notes,
                    "milliseconds": elapsed,
                    "applied": false,
                }),
            );
        }
        if !self.move_path(&path, &target, refactor) {
            return no(
                request,
                code::NOT_APPLICABLE,
                self.message.clone().unwrap_or_else(|| "The move did not happen.".to_owned()),
            );
        }
        let message = self.message.clone().unwrap_or_default();
        ok(
            request,
            message,
            json!({
                "from": path.to_string_lossy(),
                "to": target.to_string_lossy(),
                "applied": true,
            }),
        )
    }

    fn cli_explorer_expand(&mut self, request: &Request) -> Outcome {
        let Some(path) = self.cli_path_argument(request, "path") else {
            return no(request, code::USAGE, "Say which folder to open.");
        };
        if !path.is_dir() {
            return no(request, code::NOT_FOUND, format!("{} is not a folder.", path.display()));
        }
        self.tree.expand(&path);
        self.explorer_visible = true;
        ok(
            request,
            format!("Opened {} in the tree", path.display()),
            json!({ "rows": self.tree.rows().len() }),
        )
    }

    fn cli_explorer_collapse(&mut self, request: &Request) -> Outcome {
        match self.cli_path_argument(request, "path") {
            Some(path) => {
                if self.tree.find(&path).is_none() {
                    return no(
                        request,
                        code::NOT_FOUND,
                        format!("{} is not in the tree.", path.display()),
                    );
                }
                if self.tree.find(&path).is_some_and(|entry| entry.expanded) {
                    self.tree.toggle(&path);
                }
                ok(
                    request,
                    format!("Shut {}", path.display()),
                    json!({ "rows": self.tree.rows().len() }),
                )
            }
            None => {
                // Deepest first, so shutting one does not take the next out of the tree before it
                // has been shut.
                let mut open = self.tree.expanded_folders();
                open.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
                let shut = open.len();
                for path in open {
                    self.tree.toggle(&path);
                }
                ok(
                    request,
                    format!("Shut {shut} folders"),
                    json!({ "closed": shut, "rows": self.tree.rows().len() }),
                )
            }
        }
    }

    fn cli_explorer_tree(&mut self, request: &Request) -> Outcome {
        let limit = request.whole("limit").unwrap_or(200);
        self.tree.reload();
        let rows = self.tree.rows();
        let shown: Vec<Value> = rows
            .iter()
            .take(limit)
            .map(|row| {
                json!({
                    "name": row.entry.name,
                    "path": row.entry.path.to_string_lossy(),
                    "depth": row.depth,
                    "folder": row.entry.is_directory,
                    "expanded": row.entry.expanded,
                    "openable": row.entry.openable,
                    "link": row.entry.link.as_ref().map(|link| link.to_string_lossy()),
                    "broken": row.entry.refusal == Some(crate::services::file_kind::Refusal::BrokenLink),
                })
            })
            .collect();
        let printed: Vec<String> = rows
            .iter()
            .take(limit)
            .map(|row| {
                format!(
                    "{:indent$}{}{}",
                    "",
                    row.entry.name,
                    if row.entry.is_directory { "/" } else { "" },
                    indent = row.depth * 2
                )
            })
            .collect();
        lines(
            request,
            format!("{} rows, {} shown", rows.len(), shown.len()),
            printed,
            json!({ "rows": shown, "total": rows.len() }),
        )
    }

    /// Every file in the project, read from the folder rather than from what the tree last held.
    ///
    /// The folder is walked again first, because the caller is very often the thing that just wrote
    /// the file it is asking about. Unluminous reloads the tree after each of its own file operations, and
    /// nothing told it about anybody else's — so a file written a moment ago by an agent, a build or a
    /// `git checkout` was missing from the answer and from `Go to File` with it. It is the rule the
    /// index already follows for a closed file: **the disk-owned side is re-checked at the moment of
    /// use.** Measured at 20 ms over Unluminous's own repository, which is what a read from a command line
    /// can afford where a walk on every frame could not.
    fn cli_explorer_files(&mut self, request: &Request) -> Outcome {
        let limit = request.whole("limit").unwrap_or(500);
        self.tree.reload();
        let all = self.tree.all_files();
        let shown: Vec<String> =
            all.iter().take(limit).map(|path| path.to_string_lossy().to_string()).collect();
        lines(
            request,
            format!("{} files, {} shown", all.len(), shown.len()),
            shown.clone(),
            json!({ "files": shown, "total": all.len() }),
        )
    }
}

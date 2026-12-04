# Unluminous Lean 4 kernel.
#
# A Jupyter wrapper kernel on ipykernel that runs each cell through the Lean community's REPL
# (https://github.com/leanprover-community/repl). Each cell runs in the environment the cell before
# it left, and running a cell again runs it on the environment before its last run, so a changed
# definition replaces the old one. task-3224, design in tasks/task-3224-lean-support-tdd.md.
#
# Unluminous embeds this file in its binary and installs it as the kernelspec `lean4`. Run with
# `--prepare <folder>` it only builds the REPL for the Lean that folder uses.
import json
import os
import re
import shutil
import subprocess
import sys
import threading

REPL_GIT = "https://github.com/leanprover-community/repl"
PROJECT_FILES = ("lakefile.lean", "lakefile.toml", "lean-toolchain")
EXE = ".exe" if os.name == "nt" else ""

KEYWORDS = [
    "def", "theorem", "lemma", "example", "abbrev", "structure", "inductive", "class", "instance",
    "axiom", "namespace", "section", "end", "open", "variable", "universe", "where", "deriving",
    "fun", "let", "have", "show", "from", "match", "with", "if", "then", "else", "do", "return",
    "for", "in", "mut", "by", "at", "calc", "termination_by", "decreasing_by", "private",
    "protected", "noncomputable", "partial", "unsafe", "mutual", "import", "export", "set_option",
    "attribute", "macro", "syntax", "notation", "infix", "infixl", "infixr", "prefix", "postfix",
    "#eval", "#check", "#print", "#reduce", "#synth", "#exit", "Type", "Prop", "Sort",
]
TACTICS = [
    "intro", "intros", "exact", "apply", "refine", "rfl", "simp", "simp_all", "omega", "decide",
    "rw", "rewrite", "induction", "cases", "rcases", "obtain", "constructor", "exists", "use",
    "left", "right", "contradiction", "exfalso", "assumption", "trivial", "unfold", "show",
    "calc", "conv", "funext", "ext", "congr", "specialize", "generalize", "subst", "injection",
    "linarith", "nlinarith", "norm_num", "ring", "positivity", "aesop", "tauto", "gcongr",
    "split", "split_ifs", "by_cases", "by_contra", "push_neg", "next", "repeat", "first", "try",
    "all_goals", "any_goals", "focus", "case", "sorry", "native_decide", "grind",
]
DEFINER = re.compile(
    r"^\s*(?:@\[[^\]]*\]\s*)?(?:(?:private|protected|noncomputable|partial|unsafe)\s+)*"
    r"(?:def|theorem|lemma|abbrev|structure|inductive|class|instance|axiom|opaque)\s+"
    r"(?!:)([^\s:({\[]+)",
    re.MULTILINE,
)
NAMESPACE = re.compile(r"^\s*namespace\s+(\S+)", re.MULTILINE)
IMPORT_LINE = re.compile(r"^\s*import\s+\S", re.MULTILINE)
WORD = re.compile(r"[A-Za-z0-9_.'!?\u03b1-\u03c9\u0391-\u03a9#]*$")


def find_tool(name):
    """The path of a Lean program (`lake` or `lean`), from PATH or elan's own folder, or None."""
    found = shutil.which(name)
    if found:
        return found
    candidate = os.path.join(os.path.expanduser("~"), ".elan", "bin", name + EXE)
    return candidate if os.path.isfile(candidate) else None


def project_root(folder):
    """The nearest folder at or above `folder` that holds a Lake project or a lean-toolchain, or None."""
    folder = os.path.abspath(folder)
    while True:
        if any(os.path.isfile(os.path.join(folder, name)) for name in PROJECT_FILES):
            return folder
        parent = os.path.dirname(folder)
        if parent == folder:
            return None
        folder = parent


def is_lake_project(folder):
    """Whether `folder` holds a lakefile, so the REPL should run under `lake env`."""
    return bool(folder) and any(os.path.isfile(os.path.join(folder, n)) for n in PROJECT_FILES[:2])


def tool_environment(lean, where=None):
    """The environment the REPL and lake run with: elan's folder first on PATH, since the REPL runs `lean`.

    On Windows the toolchain's own `bin` folder goes in front of it, because the REPL links Lean's DLLs
    (`libInit_shared.dll` and the rest) and Windows finds a DLL through PATH. elan's folder holds only
    shims, so without it the REPL could not start: task-3234 found it waiting behind a `repl.exe - System
    Error` dialog. On macOS and Linux the REPL finds its libraries through its rpath. `where` is the folder
    whose lean-toolchain decides which toolchain that is.
    """
    env = dict(os.environ)
    folders = [os.path.dirname(lean)]
    if os.name == "nt" and where:
        own = toolchain_bin(lean, where)
        if own:
            folders.insert(0, own)
    env["PATH"] = os.pathsep.join(folders + [env.get("PATH", "")])
    return env


def toolchain_bin(lean, where):
    """The `bin` folder of the toolchain `lean` runs in `where`, from `lean --print-prefix`, or None."""
    try:
        out = subprocess.run([lean, "--print-prefix"], cwd=where, capture_output=True, text=True, timeout=600)
    except (OSError, subprocess.SubprocessError):
        return None
    folder = os.path.join(out.stdout.strip(), "bin")
    return folder if out.returncode == 0 and out.stdout.strip() and os.path.isdir(folder) else None


def fail_rather_than_ask():
    """On Windows, make a program this process starts fail instead of opening an error dialog.

    The error mode is inherited, and without this a REPL missing a DLL waits for somebody to press OK on a
    dialog while the cell runs for ever.
    """
    if os.name == "nt":
        import ctypes
        SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SEM_NOOPENFILEERRORBOX = 0x0001, 0x0002, 0x8000
        ctypes.windll.kernel32.SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX)


def lean_version(lean, folder):
    """The Lean version the toolchain of `folder` runs, such as `4.36.0`, from `lean --version`."""
    out = subprocess.run([lean, "--version"], cwd=folder, capture_output=True, text=True, env=tool_environment(lean), timeout=600)
    match = re.search(r"version (\d+\.\d+\.\d+(?:-rc\d+)?)", out.stdout + out.stderr)
    if not match:
        raise RuntimeError("could not read the Lean version from `lean --version`: " + (out.stdout + out.stderr).strip())
    return match.group(1)


def repl_folder(version):
    """Where the REPL for a Lean version is kept."""
    return os.path.join(os.path.expanduser("~"), ".unluminous", "lean-repl", "v" + version)


def repl_binary(version):
    """The REPL program built for a Lean version."""
    return os.path.join(repl_folder(version), ".lake", "build", "bin", "repl" + EXE)


def build_repl(version, lean, say):
    """Clone the REPL's tag for `version` and build it, reporting each step through `say`."""
    folder = repl_folder(version)
    git = shutil.which("git")
    if not git:
        raise RuntimeError("git is not installed, and the Lean REPL is fetched with git.")
    lake = os.path.join(os.path.dirname(lean), "lake" + EXE)
    env = tool_environment(lean)
    if not os.path.isdir(os.path.join(folder, ".git")):
        if os.path.isdir(folder):
            shutil.rmtree(folder, ignore_errors=True)
        os.makedirs(os.path.dirname(folder), exist_ok=True)
        say("Fetching the Lean REPL for Lean %s into %s\n" % (version, folder))
        cloned = subprocess.run([git, "clone", "--quiet", "--depth", "1", "--branch", "v" + version, REPL_GIT, folder], capture_output=True, text=True)
        if cloned.returncode != 0:
            raise RuntimeError("the Lean REPL has no release for Lean %s (git said: %s). Use a released Lean version in lean-toolchain." % (version, cloned.stderr.strip()))
    say("Building the Lean REPL for Lean %s. This happens once for each Lean version.\n" % version)
    built = subprocess.run([lake, "build"], cwd=folder, capture_output=True, text=True, env=env)
    if built.returncode != 0:
        raise RuntimeError("building the Lean REPL failed:\n" + (built.stdout + built.stderr)[-3000:])
    return repl_binary(version)


def ensure_repl(folder, say):
    """The REPL program and the folder to run it in for a notebook in `folder`, building it if needed.
    Answers (command, cwd, env, version)."""
    lean = find_tool("lean")
    if not lean:
        raise RuntimeError("Lean is not installed. Install elan from https://lean-lang.org/install, or choose Install the Lean kernel in the kernel picker.")
    root = project_root(folder)
    where = root or folder
    version = lean_version(lean, where)
    binary = repl_binary(version)
    if not os.path.isfile(binary):
        binary = build_repl(version, lean, say)
    if is_lake_project(root):
        lake = os.path.join(os.path.dirname(lean), "lake" + EXE)
        return [lake, "env", binary], root, tool_environment(lean, root), version
    return [binary], where, tool_environment(lean, where), version


def repl_ended(code, errors):
    """The words for a REPL that stopped answering: its exit code, what it last wrote, and on Windows a
    missing DLL named as one, since that is the commonest way it fails to start there."""
    text = "the Lean REPL ended"
    if code is not None:
        text += " with exit code %s" % (hex(code & 0xFFFFFFFF) if code < 0 or code > 255 else code)
        if os.name == "nt" and code & 0xFFFFFFFF == 0xC0000135:
            text += ": a DLL it needs was not found. Lean's toolchain bin folder must be on PATH"
    said = "".join(errors[-10:]).strip()
    return text + (": " + said if said else "")


class Repl:
    """One running REPL process, spoken to one JSON command at a time."""

    def __init__(self, command, cwd, env):
        self.process = subprocess.Popen(command, cwd=cwd, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, encoding="utf-8", bufsize=1)
        self.errors = []
        threading.Thread(target=self._drain_errors, daemon=True).start()

    def _drain_errors(self):
        """Keep the last lines the REPL writes to standard error, for when it dies."""
        for line in self.process.stderr:
            self.errors.append(line)
            del self.errors[:-40]

    def ask(self, request):
        """Send one command and answer the JSON object the REPL prints for it."""
        self.process.stdin.write(json.dumps(request, ensure_ascii=False) + "\n\n")
        self.process.stdin.flush()
        lines = []
        while True:
            line = self.process.stdout.readline()
            if line == "":
                raise RuntimeError(repl_ended(self.process.poll(), self.errors))
            if line.strip() == "":
                if lines:
                    break
                continue
            lines.append(line)
        return json.loads("".join(lines))

    def stop(self):
        """Stop the process and everything it started."""
        try:
            self.process.kill()
        except Exception:
            pass


def message_place(message):
    """A message's position in its cell as `line:column`, one based for both."""
    pos = message.get("pos") or {}
    return "%s:%s" % (pos.get("line", 0), (pos.get("column", 0) or 0) + 1)


def defined_names(code):
    """The names a cell defines, with any `namespace` it opens put in front of each."""
    names = []
    spaces = NAMESPACE.findall(code)
    prefix = spaces[-1] + "." if len(spaces) == 1 else ""
    for name in DEFINER.findall(code):
        if name.startswith("_root_."):
            names.append(name[len("_root_."):])
        else:
            names.append(name if not prefix or name.startswith(prefix) else prefix + name)
    return names


def flatten(text):
    """One line of text with its runs of white space made single spaces."""
    return " ".join((text or "").split())


def completion_query(prefix, limit):
    """A Lean command that prints up to `limit` constants whose names start with `prefix`."""
    quoted = json.dumps(prefix)
    return (
        "open Lean Elab Command in\n"
        "#eval show CommandElabM Unit from do\n"
        "  let env ← getEnv\n"
        "  let mut out : Array String := #[]\n"
        "  for (n, _) in env.constants.map₂.toList ++ env.constants.map₁.toList do\n"
        "    if out.size ≥ %d then break\n"
        "    let s := n.toString\n"
        "    if !n.isInternal && s.startsWith %s then\n"
        "      out := out.push s\n"
        "  logInfo (String.intercalate \"\\n\" out.toList)" % (limit, quoted)
    )


def load_kernel_class():
    """The kernel class, built only when ipykernel is there, so `--prepare` needs no ipykernel."""
    from ipykernel.kernelbase import Kernel

    class LeanKernel(Kernel):
        """Runs Lean 4 cells through the REPL, keeping each cell's environment."""

        implementation = "unluminous-lean"
        implementation_version = "1.0"
        language = "lean"
        language_version = "4"
        language_info = {
            "name": "lean",
            "mimetype": "text/x-lean",
            "file_extension": ".lean",
            "pygments_lexer": "lean4",
            "codemirror_mode": "lean4",
        }
        banner = "Lean 4, run through the Lean REPL by Unluminous"

        def __init__(self, **kwargs):
            super().__init__(**kwargs)
            self.repl = None
            self.version = None
            self.reset_state()

        def reset_state(self):
            """Forget every environment: what each cell ran on and made, and what each defined."""
            self.current = None  # the environment the next cell runs on
            self.parents = {}  # environment -> the environment its command ran on
            self.cells = {}  # cell id -> (environment it ran on, environment it made)
            self.defined = {}  # environment -> the names the command that made it defined

        def say(self, text, stream="stdout"):
            """Print words under the running cell."""
            self.send_response(self.iopub_socket, "stream", {"name": stream, "text": text})

        def start_repl(self):
            """Start the REPL for the Lean the notebook's folder uses, building it first if needed."""
            command, cwd, env, self.version = ensure_repl(os.getcwd(), lambda text: self.say(text, "stderr"))
            self.repl = Repl(command, cwd, env)

        def stop_repl(self):
            """Stop the REPL and forget the environments it held."""
            if self.repl:
                self.repl.stop()
            self.repl = None
            self.reset_state()

        def lineage(self, env):
            """The environments from `env` back to the start, newest first."""
            line = []
            while env is not None and env not in line:
                line.append(env)
                env = self.parents.get(env)
            return line

        def base_for(self, cell_id, code):
            """The environment a cell runs on, and how many later cells that leaves out of scope."""
            if IMPORT_LINE.search(code):
                return None, len(self.lineage(self.current))
            previous = self.cells.get(cell_id) if cell_id else None
            line = self.lineage(self.current)
            if previous and previous[1] in line:
                dropped = line.index(previous[1])
                return previous[0], dropped
            return self.current, 0

        def run_command(self, code, env):
            """Run `code` on `env` and answer the REPL's reply, starting the REPL when there is none."""
            if self.repl is None:
                self.start_repl()
            request = {"cmd": code}
            if env is not None:
                request["env"] = env
            return self.repl.ask(request)

        def do_execute(self, code, silent, store_history=True, user_expressions=None, allow_stdin=False, *, cell_meta=None, cell_id=None):
            """Run one cell, or answer `:vars` with the names the cells defined."""
            if code.strip() == ":vars":
                return self.answer_variables()
            if not code.strip():
                return self.ok()
            cell_id = cell_id or (self.get_parent().get("metadata") or {}).get("cellId")
            base, dropped = self.base_for(cell_id, code)
            try:
                reply = self.run_command(code, base)
            except KeyboardInterrupt:
                self.stop_repl()
                return self.failed("KeyboardInterrupt", "The cell was interrupted. Lean cannot stop a running command, so the REPL was stopped and every earlier definition is gone; run the cells again.", [])
            except Exception as problem:
                self.stop_repl()
                return self.failed("Lean error", str(problem), [str(problem)])
            if "message" in reply and "env" not in reply:
                return self.failed("Lean error", reply["message"], [reply["message"]])
            env = reply.get("env")
            self.parents[env] = base
            self.defined[env] = defined_names(code)
            if cell_id:
                self.cells[cell_id] = (base, env)
            self.current = env
            if dropped and not silent and not IMPORT_LINE.search(code):
                self.say("Ran on the state before this cell's last run. %d cell%s run after it %s no longer in scope; run %s again.\n" % (dropped, "" if dropped == 1 else "s", "is" if dropped == 1 else "are", "it" if dropped == 1 else "them"), "stderr")
            return self.report(reply, silent)

        def report(self, reply, silent):
            """Print a reply's messages and goals under the cell, and fail the cell on any error."""
            messages = sorted(reply.get("messages") or [], key=lambda m: ((m.get("pos") or {}).get("line", 0), (m.get("pos") or {}).get("column", 0)))
            errors = []
            for message in messages:
                severity = message.get("severity")
                data = message.get("data", "")
                if severity == "error":
                    errors.append("%s: error: %s" % (message_place(message), data))
                elif not silent and severity == "warning":
                    self.say("%s: warning: %s\n" % (message_place(message), data), "stderr")
                elif not silent:
                    self.say(data if data.endswith("\n") else data + "\n")
            for sorry in reply.get("sorries") or []:
                if not silent and sorry.get("goal"):
                    self.say("sorry at %s, goal:\n%s\n" % (message_place(sorry), sorry["goal"]), "stderr")
            if errors:
                first = errors[0].split(": error: ", 1)[-1]
                return self.failed("Lean error", first, errors)
            return self.ok()

        def ok(self):
            """The reply to a cell that succeeded."""
            return {"status": "ok", "execution_count": self.execution_count, "payload": [], "user_expressions": {}}

        def failed(self, name, value, trace):
            """Send an error output and answer the reply to a cell that failed."""
            content = {"ename": name, "evalue": value, "traceback": trace}
            self.send_response(self.iopub_socket, "error", content)
            return dict(content, status="error", execution_count=self.execution_count)

        def names_in_scope(self):
            """The names defined by the cells in the current line of environments, oldest first."""
            names = []
            for env in reversed(self.lineage(self.current)):
                for name in self.defined.get(env, []):
                    if name not in names:
                        names.append(name)
            return names

        def check_types(self, names):
            """Each name's type from `#check @name`, run on the current environment and thrown away."""
            if not names or self.repl is None:
                return {}
            code = "\n".join("#check @%s" % name for name in names)
            try:
                reply = self.run_command(code, self.current)
            except Exception:
                return {}
            types = {}
            for message in reply.get("messages") or []:
                line = (message.get("pos") or {}).get("line", 0)
                if message.get("severity") == "info" and 1 <= line <= len(names):
                    _, _, type_text = message.get("data", "").partition(" : ")
                    types[names[line - 1]] = flatten(type_text)
            return types

        def answer_variables(self):
            """Answer `:vars` with one `name: type` line for every name in scope."""
            names = self.names_in_scope()
            types = self.check_types(names)
            text = "\n".join("%s: %s" % (name, types.get(name, "")) for name in names)
            self.send_response(self.iopub_socket, "execute_result", {"execution_count": self.execution_count, "data": {"text/plain": text}, "metadata": {}})
            return self.ok()

        def constants_with_prefix(self, prefix):
            """Constants whose names start with `prefix`, when the notebook has imported `Lean`."""
            if self.repl is None or self.current is None or len(prefix) < 2:
                return []
            try:
                reply = self.run_command(completion_query(prefix, 200), self.current)
            except Exception:
                return []
            for message in reply.get("messages") or []:
                if message.get("severity") == "error":
                    return []
                if message.get("severity") == "info":
                    return [line for line in message.get("data", "").splitlines() if line]
            return []

        def do_complete(self, code, cursor_pos):
            """Complete the word before the caret from the environment, the keywords, the tactics and the notebook's names."""
            before = code[:cursor_pos]
            prefix = WORD.search(before).group(0)
            start = cursor_pos - len(prefix)
            found = []
            for name in self.constants_with_prefix(prefix) + self.names_in_scope() + KEYWORDS + TACTICS:
                if name.startswith(prefix) and name != prefix and name not in found:
                    found.append(name)
            return {"status": "ok", "matches": found[:300], "cursor_start": start, "cursor_end": cursor_pos, "metadata": {}}

        def do_inspect(self, code, cursor_pos, detail_level=0, omit_sections=()):
            """Answer `#check @name` for the name under the caret."""
            left = WORD.search(code[:cursor_pos]).group(0)
            right = re.match(r"[A-Za-z0-9_.'!?]*", code[cursor_pos:]).group(0)
            name = (left + right).strip(".")
            types = self.check_types([name]) if name else {}
            if name not in types:
                return {"status": "ok", "found": False, "data": {}, "metadata": {}}
            return {"status": "ok", "found": True, "data": {"text/plain": "%s : %s" % (name, types[name])}, "metadata": {}}

        def do_is_complete(self, code):
            """Every cell is complete: Lean has no statement that continues onto a next input."""
            return {"status": "complete"}

        def do_shutdown(self, restart):
            """Stop the REPL with the kernel."""
            self.stop_repl()
            return {"status": "ok", "restart": restart}

    return LeanKernel


def main():
    """Run as a kernel, or with `--prepare <folder>` build the REPL that folder's Lean needs."""
    fail_rather_than_ask()
    if len(sys.argv) >= 2 and sys.argv[1] == "--prepare":
        folder = sys.argv[2] if len(sys.argv) > 2 else os.getcwd()
        command, cwd, _, version = ensure_repl(folder, lambda text: print(text, end="", flush=True))
        print("The Lean REPL for Lean %s is ready: %s" % (version, command[-1]), flush=True)
        return
    from ipykernel.kernelapp import IPKernelApp
    IPKernelApp.launch_instance(kernel_class=load_kernel_class())


if __name__ == "__main__":
    main()

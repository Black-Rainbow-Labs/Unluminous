# Unluminous kernel bridge.
#
# Starts one Jupyter kernel through jupyter_client and relays between it and the editor.
# Commands arrive on standard input as JSON, one object per line. Events leave on standard
# output as JSON, one object per line. Standard error is free text for diagnostics.
# The editor embeds this file in its binary and runs it with the machine's own Python.
import collections
import sys, os

# The notebook's folder is the working directory, and a file there called json.py or queue.py would
# replace the library of that name. Take the working directory off the module search path first.
sys.path[:] = [p for p in sys.path if p not in ("", ".", os.getcwd())]
import json, threading, time, ast, traceback, queue

# Keep the protocol on a private copy of standard output, and point the real one at the null
# device, so nothing the kernel or a library prints can corrupt the stream.
_proto = os.fdopen(os.dup(1), "w", encoding="utf-8", newline="\n")
_null = open(os.devnull, "w")
os.dup2(_null.fileno(), 1)
sys.stdout = _null

_lock = threading.Lock()


def emit(**event):
    """Write one event as a line of JSON."""
    line = json.dumps(event, ensure_ascii=False, default=str)
    with _lock:
        try:
            _proto.write(line + "\n")
            _proto.flush()
        except Exception:
            pass


try:
    import jupyter_client  # noqa: F401
    from jupyter_client.manager import KernelManager
    from jupyter_client.kernelspec import KernelSpecManager
except Exception as problem:
    emit(event="failed", message="jupyter_client could not be imported: %s" % problem, missing="jupyter_client")
    os._exit(1)

HELPER = r'''
def f(ns):
    import json, types
    skip = {"In", "Out", "exit", "quit", "get_ipython", "open"}
    rows = []
    for name, value in list(ns.items()):
        if name.startswith("_") or name in skip or isinstance(value, types.ModuleType):
            continue
        row = {"name": name, "type": type(value).__name__, "value": "", "shape": None, "size": None}
        try:
            text = repr(value)
        except BaseException:
            text = "<repr failed>"
        row["value"] = text if len(text) <= 200 else text[:200] + "..."
        try:
            row["shape"] = str(tuple(value.shape))
        except BaseException:
            pass
        try:
            row["size"] = int(len(value))
        except BaseException:
            pass
        rows.append(row)
    return json.dumps(rows)
'''
VARIABLES_EXPRESSION = "(lambda g: (exec(%r, g), g['f'](get_ipython().user_ns))[1])({})" % HELPER

km = None
kc = None
pending = collections.OrderedDict()  # jupyter msg_id -> (our id, kind), oldest first
PENDING_LIMIT = 2000  # requests remembered; a message about an older one has long since arrived
pending_lock = threading.Lock()
expected_end = False  # true while a restart or shutdown is requested, so the watchdog stays quiet
stopping = threading.Event()
waiting_ready = threading.Event()
# After a restart the kernel is ready only once both channels have answered one of our kernel_info
# requests: the shell with its reply, and IOPub with the status messages around it. The IOPub
# subscription reconnects on its own, and a status published before it has reconnected is lost, so
# a kernel declared ready on the shell reply alone could run the next cell with nobody hearing it
# finish. jupyter_client's own wait_for_ready waits for both for the same reason.
restart_shell = threading.Event()
restart_iopub = threading.Event()
restart_info = {}
died_sent = False
# The language the kernel runs, lower case, from its kernel_info_reply: what decides how its variables
# are asked for. A Python kernel answers a user expression; a Rust kernel (evcxr) and the Lean kernel
# Unluminous ships answer `:vars`.
kernel_language = "python"
# What the `:vars` answer of each variables request held, by our request id, until the kernel says it
# is idle for that request. IOPub is ordered, so idle comes after every output the request made, which
# the shell reply does not promise.
rust_variables = {}


def kernel_pid():
    """The operating system process id of the kernel, when the provisioner knows it."""
    try:
        return km.provisioner.process.pid
    except Exception:
        try:
            return km.provisioner.pid
        except Exception:
            return None


def remember(msg_id, request, kind):
    """Record which of our requests a jupyter message id belongs to, forgetting the oldest beyond
    PENDING_LIMIT so a long session does not keep every request it ever made."""
    with pending_lock:
        pending[msg_id] = (request, kind)
        while len(pending) > PENDING_LIMIT:
            pending.popitem(last=False)


def send_shell(request, kind, msg_type, content, metadata=None):
    """Build a shell request, record which of our requests it is, and only then send it. Sent first
    and recorded after, a status or execute_input message about it could reach the reader thread
    before it was known, and be reported as belonging to no request."""
    msg = kc.session.msg(msg_type, content, metadata=metadata or {})
    msg_id = msg["header"]["msg_id"]
    remember(msg_id, request, kind)
    kc.shell_channel.send(msg)
    return msg_id


def lookup(msg):
    """The (our id, kind) for the request a message answers, or (None, None)."""
    parent = (msg.get("parent_header") or {}).get("msg_id")
    with pending_lock:
        return pending.get(parent, (None, None))


def parse_rust_variables(text):
    """The rows of evcxr's `:vars` answer, whose plain text is one `name: type` line per variable."""
    rows = []
    for line in (text or "").splitlines():
        name, sep, type_name = line.partition(":")
        if not sep or not name.strip():
            continue
        rows.append({"name": name.strip(), "type": type_name.strip(), "value": "", "shape": None, "size": None})
    return rows


def relay_rust_variables(request, kind, c):
    """Collect what a `:vars` request printed, and answer once the kernel is idle for it."""
    held = rust_variables.setdefault(request, {"rows": [], "error": None})
    if kind == "execute_result":
        held["rows"] = parse_rust_variables((c.get("data") or {}).get("text/plain", ""))
    elif kind == "error":
        held["error"] = c.get("evalue") or c.get("ename") or "the kernel could not list its variables"
    elif kind == "status" and c.get("execution_state") == "idle":
        rust_variables.pop(request, None)
        if held["error"]:
            emit(event="error", request=request, ename="VariablesUnavailable", evalue=held["error"], traceback=[])
        else:
            emit(event="variables", request=request, rows=held["rows"])


def relay_iopub(msg):
    """Turn one iopub message into an event."""
    kind = msg["header"]["msg_type"]
    c = msg["content"]
    request, origin = lookup(msg)
    if origin == "rust_variables":
        relay_rust_variables(request, kind, c)
        return
    if kind == "status":
        if origin in (None, "execute"):
            emit(event="status", state=c.get("execution_state"), request=request)
        elif origin == "restart":
            restart_iopub.set()
    elif kind == "execute_input":
        emit(event="execute_input", request=request, execution_count=c.get("execution_count"))
    elif kind == "stream":
        emit(event="stream", request=request, name=c.get("name"), text=c.get("text"))
    elif kind in ("display_data", "update_display_data"):
        display_id = (c.get("transient") or {}).get("display_id")
        emit(event=kind, request=request, data=c.get("data", {}), metadata=c.get("metadata", {}), display_id=display_id)
    elif kind == "execute_result":
        emit(event=kind, request=request, execution_count=c.get("execution_count"), data=c.get("data", {}), metadata=c.get("metadata", {}))
    elif kind == "error":
        emit(event=kind, request=request, ename=c.get("ename"), evalue=c.get("evalue"), traceback=c.get("traceback", []))
    elif kind == "clear_output":
        emit(event=kind, request=request, wait=bool(c.get("wait")))


def relay_variables(request, c):
    """Turn the reply to the variables expression into an event."""
    try:
        result = (c.get("user_expressions") or {}).get("vars") or {}
        if result.get("status") != "ok":
            raise ValueError(result.get("evalue") or c.get("evalue") or "the kernel does not support variables")
        text = result["data"]["text/plain"]
        rows = json.loads(ast.literal_eval(text))
        emit(event="variables", request=request, rows=rows)
    except Exception as problem:
        emit(event="error", request=request, ename="VariablesUnavailable", evalue=str(problem), traceback=[])


def relay_pages(request, c):
    """Turn the pages an execute reply carries into outputs of the cell. `?name` and `name??` answer
    with a page rather than printing, because Jupyter shows a page in a pager; a notebook shows it
    under the cell, as the reference editor does."""
    for payload in c.get("payload") or []:
        if payload.get("source") == "page" and payload.get("data"):
            emit(event="display_data", request=request, data=payload["data"], metadata={}, display_id=None)


def relay_shell(msg):
    """Turn one shell reply into an event."""
    kind = msg["header"]["msg_type"]
    c = msg["content"]
    request, origin = lookup(msg)
    if kind == "execute_reply":
        if origin == "rust_variables":
            return
        if origin == "variables":
            relay_variables(request, c)
        else:
            relay_pages(request, c)
            emit(event=kind, request=request, status=c.get("status"), execution_count=c.get("execution_count"))
    elif kind == "complete_reply":
        emit(event=kind, request=request, matches=c.get("matches", []), cursor_start=c.get("cursor_start", 0), cursor_end=c.get("cursor_end", 0), metadata=c.get("metadata", {}))
    elif kind == "inspect_reply":
        emit(event=kind, request=request, found=bool(c.get("found")), data=c.get("data", {}))
    elif kind == "is_complete_reply":
        emit(event=kind, request=request, status=c.get("status"), indent=c.get("indent", ""))
    elif kind == "kernel_info_reply":
        if origin == "restart" and waiting_ready.is_set():
            restart_info["content"] = c
            restart_shell.set()


def relay_stdin(msg):
    """Turn an input request from the kernel into an event."""
    if msg["header"]["msg_type"] == "input_request":
        request, _ = lookup(msg)
        c = msg["content"]
        emit(event="input_request", request=request, prompt=c.get("prompt", ""), password=bool(c.get("password")))


def reader(getter, relay):
    """Read one channel until the bridge ends, relaying each message."""
    while not stopping.is_set():
        try:
            msg = getter(timeout=0.3)
        except queue.Empty:
            continue
        except Exception:
            if stopping.is_set():
                return
            time.sleep(0.2)
            continue
        try:
            relay(msg)
        except Exception:
            sys.stderr.write(traceback.format_exc())


def watchdog():
    """Report once when the kernel process dies without being asked to."""
    global died_sent
    while not stopping.is_set():
        time.sleep(1)
        try:
            alive = km.is_alive()
        except Exception:
            alive = True
        if not alive and not expected_end and not died_sent:
            died_sent = True
            emit(event="died", reason="the kernel process ended")


def fetch_info():
    """Ask the kernel for its kernel_info and return the reply content."""
    msg_id = kc.kernel_info()
    deadline = time.time() + 30
    while time.time() < deadline:
        try:
            reply = kc.get_shell_msg(timeout=1)
        except queue.Empty:
            continue
        if reply["parent_header"].get("msg_id") == msg_id:
            return reply["content"]
    return {}


def remember_the_language(info):
    """Keep the kernel's language, lower case, from its kernel_info_reply."""
    global kernel_language
    try:
        kernel_language = ((info or {}).get("language_info") or {}).get("name", "python").lower() or "python"
    except Exception:
        kernel_language = "python"


def note(text):
    """Write a progress line to standard error, which the editor keeps for diagnostics."""
    print("bridge: " + text, file=sys.stderr, flush=True)


def refresh_lean_kernel(source):
    """Write the Lean kernel script the editor carries over the installed one when they differ, but only
    in a `lean4` kernelspec Unluminous installed, which its marker file says. task-3224."""
    try:
        folder = KernelSpecManager().get_kernel_spec("lean4").resource_dir
        if not os.path.isfile(os.path.join(folder, "unluminous-lean-kernel")):
            return
        target = os.path.join(folder, "lean_kernel.py")
        try:
            with open(target, encoding="utf-8") as current:
                if current.read() == source:
                    return
        except OSError:
            pass
        with open(target, "w", encoding="utf-8", newline="\n") as out:
            out.write(source)
        note("updated the Lean kernel in " + folder)
    except Exception as problem:
        note("could not update the Lean kernel: %s" % problem)


def start(cmd):
    """Start the kernel and report the result."""
    global km, kc
    name = cmd.get("kernel")
    if name == "lean4" and cmd.get("lean_kernel"):
        refresh_lean_kernel(cmd["lean_kernel"])
    if name in (None, "python3", "python"):
        import importlib.util
        if importlib.util.find_spec("ipykernel") is None:
            emit(event="failed", message="ipykernel is not installed for this Python", missing="ipykernel")
            os._exit(1)
    try:
        note("starting the kernel process")
        km = KernelManager(kernel_name=name) if name else KernelManager()
        km.start_kernel(cwd=cmd.get("cwd") or None, stdout=_null, stderr=sys.stderr)
        note("kernel process started, connecting")
        kc = km.client()
        kc.start_channels()
        note("waiting for the kernel to answer")
        # A kernel that dies stops this wait at once, so the limit only ever applies to one that is
        # alive and slow. On a busy machine a first start took 90 seconds, so the limit is generous.
        kc.wait_for_ready(timeout=180)
        info = fetch_info()
    except BaseException as problem:
        missing = None
        if type(problem).__name__ == "NoSuchKernel" and name == "rust":
            # The notebook asks for evcxr's kernelspec, and it is not installed for this Python's Jupyter.
            missing = "evcxr"
        elif type(problem).__name__ == "NoSuchKernel" and name == "lean4":
            # The notebook asks for the Lean kernel Unluminous installs, and it is not installed. task-3224.
            missing = "lean"
        emit(event="failed", message="%s: %s" % (type(problem).__name__, problem), missing=missing)
        try:
            km.shutdown_kernel(now=True)
        except Exception:
            pass
        os._exit(1)
    remember_the_language(info)
    emit(event="started", info=info, pid=kernel_pid())
    for getter, relay in ((kc.get_iopub_msg, relay_iopub), (kc.get_shell_msg, relay_shell), (kc.get_stdin_msg, relay_stdin)):
        threading.Thread(target=reader, args=(getter, relay), daemon=True).start()
    threading.Thread(target=watchdog, daemon=True).start()


def restart(cmd):
    """Restart the kernel and report when both its channels answer kernel_info."""
    global expected_end, died_sent
    expected_end = True
    try:
        km.restart_kernel(now=False)
    except Exception as problem:
        expected_end = False
        emit(event="failed", message="restart failed: %s" % problem, missing=None)
        return
    died_sent = False
    restart_shell.clear()
    restart_iopub.clear()
    waiting_ready.set()
    deadline = time.time() + 60
    while not (restart_shell.is_set() and restart_iopub.is_set()) and time.time() < deadline:
        send_shell(cmd.get("id"), "restart", "kernel_info_request", {})
        for _ in range(20):
            if restart_shell.is_set() and restart_iopub.is_set():
                break
            time.sleep(0.1)
    waiting_ready.clear()
    if restart_shell.is_set() and restart_iopub.is_set():
        remember_the_language(restart_info.get("content", {}))
        emit(event="restarted", info=restart_info.get("content", {}), pid=kernel_pid())
    else:
        emit(event="died", reason="the kernel did not answer after a restart")
    expected_end = False


def shutdown(cmd):
    """Stop the kernel, report it, and end the bridge."""
    global expected_end
    expected_end = True
    stopping.set()
    pid = kernel_pid()
    try:
        kc.stop_channels()
    except Exception:
        pass
    try:
        km.shutdown_kernel(now=False)
    except Exception:
        try:
            km.shutdown_kernel(now=True)
        except Exception:
            pass
    kill_tree(pid)
    emit(event="stopped", request=cmd.get("id"))
    os._exit(0)


def kill_tree(pid):
    """Stop whatever is left of the kernel and the processes it started. ipykernel exits by itself once
    it has been asked to, but evcxr, the Rust kernel, runs each cell in a child process and does not
    watch for its parent going, so a kernel jupyter_client gave up waiting for could be left running
    with nobody to stop it."""
    if not pid:
        return
    try:
        if os.name == "nt":
            import subprocess
            subprocess.run(["taskkill", "/PID", str(pid), "/T", "/F"], capture_output=True, creationflags=0x08000000)
        else:
            import signal
            os.kill(pid, signal.SIGKILL)
    except Exception:
        pass


def handle(cmd):
    """Run one command from the editor."""
    name = cmd.get("cmd")
    rid = cmd.get("id")
    if name == "start":
        start(cmd)
    elif name == "kernelspecs":
        specs = KernelSpecManager().get_all_specs()
        rows = [{"name": n, "display_name": s["spec"].get("display_name", n), "language": s["spec"].get("language", "")} for n, s in specs.items()]
        emit(event="kernelspecs", request=rid, specs=rows)
    elif kc is None:
        emit(event="error", request=rid, ename="NoKernel", evalue="the kernel has not started", traceback=[])
    elif name == "execute":
        # The cell's id goes in the metadata as `cellId`, where JupyterLab puts it and ipykernel reads it.
        metadata = {"cellId": cmd["cell_id"]} if cmd.get("cell_id") else None
        send_shell(rid, "execute", "execute_request", {
            "code": cmd.get("code", ""),
            "silent": bool(cmd.get("silent")),
            "store_history": bool(cmd.get("store_history", True)),
            "user_expressions": cmd.get("user_expressions") or {},
            "allow_stdin": bool(cmd.get("allow_stdin", True)),
            "stop_on_error": True,
        }, metadata)
    elif name == "complete":
        send_shell(rid, "complete", "complete_request", {"code": cmd.get("code", ""), "cursor_pos": cmd.get("cursor", 0)})
    elif name == "inspect":
        send_shell(rid, "inspect", "inspect_request", {"code": cmd.get("code", ""), "cursor_pos": cmd.get("cursor", 0), "detail_level": cmd.get("detail", 0)})
    elif name == "is_complete":
        send_shell(rid, "is_complete", "is_complete_request", {"code": cmd.get("code", "")})
    elif name == "input_reply":
        kc.input(cmd.get("value", ""))
    elif name == "interrupt":
        km.interrupt_kernel()
    elif name == "restart":
        restart(cmd)
    elif name == "shutdown":
        shutdown(cmd)
    elif name == "variables" and kernel_language in ("rust", "lean"):
        send_shell(rid, "rust_variables", "execute_request", {
            "code": ":vars",
            "silent": False,
            "store_history": False,
            "user_expressions": {},
            "allow_stdin": False,
            "stop_on_error": False,
        })
    elif name == "variables":
        send_shell(rid, "variables", "execute_request", {
            "code": "",
            "silent": True,
            "store_history": False,
            "user_expressions": {"vars": VARIABLES_EXPRESSION},
            "allow_stdin": False,
            "stop_on_error": True,
        })


def main():
    """Serve commands until told to stop or until the editor closes our standard input."""
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        cmd = None
        try:
            cmd = json.loads(line)
            handle(cmd)
        except BaseException as problem:
            sys.stderr.write(traceback.format_exc())
            rid = cmd.get("id") if isinstance(cmd, dict) else None
            emit(event="error", request=rid, ename=type(problem).__name__, evalue=str(problem), traceback=[])
    # The editor has gone. Do not leave a kernel behind.
    if kc is not None:
        shutdown({})
    os._exit(0)


main()

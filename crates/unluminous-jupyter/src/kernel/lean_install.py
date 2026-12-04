# Unluminous Lean kernel installer. task-3224.
#
# Run by the Python a notebook uses, in Unluminous's run tile, with `lean_kernel.py` beside it:
#   1. installs ipykernel into this Python if it has none,
#   2. installs elan, Lean's toolchain manager, with the stable Lean if there is no Lean,
#   3. registers the kernelspec `lean4` in the user's Jupyter folder,
#   4. builds the Lean REPL for the default Lean, so the first cell does not wait for it.
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
KERNEL_SOURCE = os.path.join(HERE, "lean_kernel.py")
MARKER = "unluminous-lean-kernel"
ELAN_BIN = os.path.join(os.path.expanduser("~"), ".elan", "bin")
EXE = ".exe" if os.name == "nt" else ""


def say(text):
    """Print a line the run tile shows at once."""
    print(text, flush=True)


def ensure_ipykernel():
    """Install ipykernel into this Python when it has none."""
    if importlib.util.find_spec("ipykernel") is not None:
        return
    say("Installing ipykernel into " + sys.executable)
    subprocess.check_call([sys.executable, "-m", "pip", "install", "ipykernel"])


def find_lean():
    """The `lean` program on PATH or in elan's folder, or None."""
    return shutil.which("lean") or next((p for p in [os.path.join(ELAN_BIN, "lean" + EXE)] if os.path.isfile(p)), None)


def install_elan():
    """Install elan and the stable Lean with the official installer."""
    folder = tempfile.mkdtemp(prefix="unluminous-elan-")
    if os.name == "nt":
        script = os.path.join(folder, "elan-init.ps1")
        urllib.request.urlretrieve("https://elan.lean-lang.org/elan-init.ps1", script)
        # Through -Command rather than -File, because -File passes `1` to a [bool] parameter as text.
        command = ["powershell", "-ExecutionPolicy", "Bypass", "-Command", "& '%s' -NoPrompt 1 -DefaultToolchain stable" % script]
    else:
        script = os.path.join(folder, "elan-init.sh")
        urllib.request.urlretrieve("https://elan.lean-lang.org/elan-init.sh", script)
        command = ["sh", script, "-y", "--default-toolchain", "stable"]
    say("Lean is not installed. Installing elan and the stable Lean from https://lean-lang.org")
    subprocess.check_call(command, env=environment_for_windows_powershell())
    # elan-init.ps1 run through -Command exits 0 when it failed, so whether Lean is there now is the answer.
    if not find_lean():
        raise SystemExit("elan's installer did not install Lean; its own output above says why. Install elan from https://lean-lang.org/install and choose Install the Lean 4 kernel again.")


def environment_for_windows_powershell():
    """This environment without PSModulePath, so Windows PowerShell finds its own modules.

    A window started from a PowerShell 7 prompt inherits PowerShell 7's module folders in PSModulePath, and
    Windows PowerShell then loads PowerShell 7's Archive module, whose Expand-Archive fails on .NET Framework
    with `Cannot find an overload for "ExtractToDirectory"`. That is how elan's installer failed on Windows
    in task-3234. With the variable gone, Windows PowerShell builds its default module path.
    """
    env = dict(os.environ)
    for name in [key for key in env if key.upper() == "PSMODULEPATH"]:
        del env[name]
    return env


def register_kernelspec():
    """Write the `lean4` kernelspec, with this Python and the kernel script, into the user's Jupyter folder."""
    from jupyter_client.kernelspec import KernelSpecManager
    folder = tempfile.mkdtemp(prefix="unluminous-lean4-")
    shutil.copyfile(KERNEL_SOURCE, os.path.join(folder, "lean_kernel.py"))
    with open(os.path.join(folder, MARKER), "w") as marker:
        marker.write("This kernelspec was installed by Unluminous, which keeps lean_kernel.py current.\n")
    spec = {
        "argv": [sys.executable, "-u", "{resource_dir}" + os.sep + "lean_kernel.py", "-f", "{connection_file}"],
        "display_name": "Lean 4",
        "language": "lean",
        "interrupt_mode": "signal",
        "metadata": {"debugger": False},
    }
    with open(os.path.join(folder, "kernel.json"), "w") as out:
        json.dump(spec, out, indent=1)
    where = KernelSpecManager().install_kernel_spec(folder, kernel_name="lean4", user=True)
    shutil.rmtree(folder, ignore_errors=True)
    say("Registered the Lean 4 kernel in " + where)
    return where


def prepare_repl(spec_folder):
    """Build the Lean REPL for the default Lean, from the home folder, through the installed kernel script."""
    env = dict(os.environ)
    env["PATH"] = ELAN_BIN + os.pathsep + env.get("PATH", "")
    subprocess.check_call([sys.executable, os.path.join(spec_folder, "lean_kernel.py"), "--prepare", os.path.expanduser("~")], env=env)


def main():
    """Install everything a Lean notebook needs, and say what was done."""
    ensure_ipykernel()
    if importlib.util.find_spec("jupyter_client") is None:
        say("Installing jupyter_client into " + sys.executable)
        subprocess.check_call([sys.executable, "-m", "pip", "install", "jupyter_client"])
    if not find_lean():
        install_elan()
    spec_folder = register_kernelspec()
    prepare_repl(spec_folder)
    say("The Lean kernel is installed. Choose Lean 4 under Kernel in the kernel picker.")


if __name__ == "__main__":
    main()

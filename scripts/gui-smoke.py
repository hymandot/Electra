import argparse
import json
import os
import re
import statistics
import subprocess
import tempfile
import threading
import time
from pathlib import Path

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, GLib

ROOT = Path(__file__).resolve().parent.parent


def wait_for(condition, description, timeout=8):
    deadline = time.perf_counter() + timeout
    while time.perf_counter() < deadline:
        try:
            context = GLib.MainContext.default()
            while context.pending():
                context.iteration(False)
            result = condition()
            if result:
                return result
        except GLib.Error:
            pass
        time.sleep(0.01)
    raise RuntimeError(f"Timed out waiting for {description}")


def descendants(node, depth=0):
    yield node
    if depth < 15:
        for index in range(node.get_child_count()):
            child = node.get_child_at_index(index)
            if child:
                yield from descendants(child, depth + 1)


def find(root, name, role=None):
    return next(
        (node for node in descendants(root) if node.get_name() == name and (role is None or node.get_role() == role)),
        None,
    )


def app_for(process):
    return next(
        (child for child in descendants(Atspi.get_desktop(0), 14) if child.get_role() == Atspi.Role.APPLICATION and child.get_process_id() == process.pid),
        None,
    )


def text_of(node):
    return Atspi.Text.get_text(node, 0, Atspi.Text.get_character_count(node))


def select_text_fields(frame):
    return [node for node in descendants(frame) if node.get_role() == Atspi.Role.TEXT and "Text" in node.get_interfaces()]


def click(root, label):
    button = wait_for(lambda: find(root, label, Atspi.Role.PUSH_BUTTON), label)
    if not Atspi.Action.do_action(button, 0):
        raise RuntimeError(f"Could not activate {label}")


def dialog_path(label, path, save):
    def locate():
        found = subprocess.run(
            ["xdotool", "search", "--onlyvisible", "--name", f"^{re.escape(label)}$"],
            capture_output=True, text=True, check=False,
        )
        return found.stdout.splitlines()[0] if found.returncode == 0 else None
    window = wait_for(locate, label)
    time.sleep(0.65)
    if not save:
        subprocess.run(["xdotool", "mousemove", "--window", window, "220", "86", "click", "--repeat", "2", "1"], check=True)
        return
    subprocess.run(["xdotool", "windowfocus", window, "key", "--clearmodifiers", "ctrl+a"], check=True)
    subprocess.run(["xdotool", "type", "--clearmodifiers", str(path)], check=True)
    subprocess.run(["xdotool", "key", "--clearmodifiers", "Return"], check=True)


def peak_kib(pid):
    fields = Path(f"/proc/{pid}/status").read_text().splitlines()
    return int(next(line.split()[1] for line in fields if line.startswith("VmHWM:")))


def current_kib(pid):
    fields = Path(f"/proc/{pid}/status").read_text().splitlines()
    return int(next(line.split()[1] for line in fields if line.startswith("VmRSS:")))


def sample_tree(process, stop, metrics):
    while not stop.is_set():
        rss, pids, seen = 0, [process.pid], set()
        while pids:
            pid = pids.pop()
            if pid in seen:
                continue
            seen.add(pid)
            try:
                rss += current_kib(pid)
                task_dir = Path(f"/proc/{pid}/task")
                for task in task_dir.iterdir():
                    pids.extend(int(child) for child in (task / "children").read_text().split())
            except (OSError, StopIteration):
                continue
        metrics["gui_sampled_tree_peak_kib"] = max(metrics.get("gui_sampled_tree_peak_kib", 0), rss)
        metrics["gui_sampled_tree_max_processes"] = max(metrics.get("gui_sampled_tree_max_processes", 0), len(seen))
        stop.wait(0.01)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=ROOT / "target/release/electra-gui")
    parser.add_argument("--startup-repeats", type=int, default=3)
    options = parser.parse_args()
    Atspi.init()
    launch_env = {**os.environ, "GTK_MODULES": "atk-bridge", "GIO_USE_VFS": "local", "GIO_USE_VOLUME_MONITOR": "unix", "GSETTINGS_BACKEND": "memory"}
    startup = []
    idle = []
    metrics = {}
    with tempfile.TemporaryDirectory(prefix="electra-gui-test-") as temporary:
        launch_env["XDG_DATA_HOME"] = str(Path(temporary) / "data")
        launch_env["XDG_CACHE_HOME"] = str(Path(temporary) / "cache")
        launch_env["GTK_THEME"] = "Adwaita"
        for attempt in range(options.startup_repeats):
            started = time.perf_counter()
            process = subprocess.Popen(
                [str(options.binary.resolve()), str(ROOT / "examples/rc-step.cir")],
                env=launch_env,
            )
            stop = threading.Event()
            sampler = threading.Thread(target=sample_tree, args=(process, stop, metrics))
            sampler.start()
            try:
                app = wait_for(lambda: app_for(process), "Electra application")
                frame = wait_for(lambda: find(app, "Electra", Atspi.Role.FRAME), "Electra window")
                wait_for(lambda: find(frame, "Ready", Atspi.Role.LABEL), "ready status")
                startup.append(time.perf_counter() - started)
                idle.append(current_kib(process.pid))
                if attempt + 1 != options.startup_repeats:
                    continue
                command, editor, output = select_text_fields(frame)
                assert "C1 out 0 1u" in text_of(editor)
                Atspi.EditableText.set_text_contents(command, "tran 10u 5m --trace v(out)")
                started = time.perf_counter()
                click(frame, "Run")
                wait_for(lambda: "501 points" in text_of(output), "transient results")
                metrics["transient_click_to_result_seconds"] = time.perf_counter() - started
                assert "v(out)" in text_of(output)
                assert find(frame, "Result plot", Atspi.Role.DRAWING_AREA)
                click(frame, "Next trace")
                click(frame, "Phase / magnitude")
                output_path = Path(temporary) / "transient.json"
                click(frame, "Export…")
                dialog_path("Export results (.html, .csv or .json)", output_path, True)
                wait_for(output_path.is_file, "exported JSON")
                report = json.loads(output_path.read_text())
                assert len(report["axis"]) == 501 and report["axis"][-1] == 0.005
                assert abs(report["traces"][0]["values"][-1] - (1 - 1.01 ** -500)) < 1e-10
                projects = Path(temporary) / "projects"
                projects.mkdir()
                path = projects / "rc.electra"
                click(frame, "Save project…")
                dialog_path("Save Electra project", path, True)
                wait_for(path.is_file, "saved project")
                assert path.read_text().startswith("ELECTRA-PROJECT 1\ntran ")
                wait_for(lambda: find(frame, "Project saved", Atspi.Role.LABEL), "save status")
                click(frame, "Open…")
                dialog_path("Open netlist or Electra project", path, False)
                wait_for(lambda: find(frame, "Opened", Atspi.Role.LABEL), "project reopened through file chooser")
                assert text_of(command).startswith("tran ")
                assert "C1 out 0 1u" in text_of(editor)
                process_reload = subprocess.Popen([str(options.binary.resolve()), str(path)], env=launch_env)
                try:
                    other_app = wait_for(lambda: app_for(process_reload), "reopened project")
                    other_frame = wait_for(lambda: find(other_app, "Electra", Atspi.Role.FRAME), "reopened window")
                    fields = wait_for(lambda: select_text_fields(other_frame) if len(select_text_fields(other_frame)) == 3 else None, "reopened editor fields")
                    assert text_of(fields[0]).startswith("tran ")
                    assert "C1 out 0 1u" in text_of(fields[1])
                finally:
                    process_reload.terminate()
                    process_reload.wait(timeout=5)
                Atspi.EditableText.set_text_contents(command, "ac 10 100k 201 log --trace v(out)")
                click(frame, "Run")
                wait_for(lambda: "201 points" in text_of(output), "frequency results")
                click(frame, "Phase / magnitude")
                Atspi.EditableText.set_text_contents(command, "diagnose")
                click(frame, "Run")
                wait_for(lambda: "No operating-point issues" in text_of(output), "diagnostic results")
                Atspi.EditableText.set_text_contents(command, "tran 1u 0.1")
                click(frame, "Run")
                wait_for(lambda: "100001 points" in text_of(output), "large transient")
                large = ["V1 n0 0 5"]
                for index in range(1, 17):
                    large.extend((f"R{index} n{index - 1} n{index} 1k", f"Rd{index} n{index} 0 500k", f".tol R{index} 5%"))
                Atspi.EditableText.set_text_contents(editor, "\n".join(large))
                Atspi.EditableText.set_text_contents(command, "mc v(n16) 0 5 50000 42")
                click(frame, "Run")
                wait_for(lambda: find(frame, "Running analysis…", Atspi.Role.LABEL), "worker started")
                started = time.perf_counter()
                click(frame, "Cancel")
                wait_for(lambda: "cancelled" in text_of(output), "cooperative cancellation")
                metrics["cancel_click_to_result_seconds"] = time.perf_counter() - started
                metrics["gui_workflow_peak_rss_kib"] = peak_kib(process.pid)
            finally:
                stop.set()
                sampler.join()
                process.terminate()
                process.wait(timeout=5)
    metrics["gui_accessible_ready_median_seconds"] = statistics.median(startup)
    metrics["gui_accessible_ready_max_seconds"] = max(startup)
    metrics["gui_idle_max_rss_kib"] = max(idle)
    print(json.dumps(metrics, indent=2))


if __name__ == "__main__":
    main()

import argparse
import json
import os
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def ladder(size, with_tolerances):
    rows = [".title Reproducible loaded ladder", "V1 n0 0 DC 5 AC 1 0"]
    for index in range(1, size + 1):
        rows.extend((f"R{index} n{index - 1} n{index} 1k", f"Rload{index} n{index} 0 500k"))
        if with_tolerances:
            rows.append(f".tol R{index} 5%")
        else:
            rows.append(f"C{index} n{index} 0 5n")
    return "\n".join(rows)


def run(tool, binary, args, expected, resource_path):
    started = time.perf_counter()
    result = subprocess.run(
        [tool, "-q", "-o", resource_path, "-f", "%U %S %M", binary, *args],
        stdout=subprocess.DEVNULL,
        check=False,
    )
    elapsed = time.perf_counter() - started
    if result.returncode != expected:
        raise RuntimeError(f"{args} returned {result.returncode}, expected {expected}")
    user, system, rss = resource_path.read_text().split()
    return dict(wall_seconds=elapsed, cpu_seconds=float(user) + float(system), peak_rss_kib=int(rss))


def aggregate(results, points=None):
    report = {
        "repetitions": len(results),
        "wall_median_seconds": statistics.median(row["wall_seconds"] for row in results),
        "wall_max_seconds": max(row["wall_seconds"] for row in results),
        "cpu_median_seconds": statistics.median(row["cpu_seconds"] for row in results),
        "rss_peak_kib": max(row["peak_rss_kib"] for row in results),
    }
    if points:
        report["points_per_second"] = points / report["wall_median_seconds"]
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=ROOT / "target/release/electra")
    parser.add_argument("--gui-binary", type=Path, default=ROOT / "target/release/electra-gui")
    parser.add_argument("--time-tool", default="/usr/bin/time")
    options = parser.parse_args()
    if not os.uname().sysname == "Linux":
        raise SystemExit("This benchmark uses GNU time RSS reporting on Linux")
    binary = options.binary.resolve()
    gui_binary = options.gui_binary.resolve()
    divider = ROOT / "examples/divider.cir"
    with tempfile.TemporaryDirectory(prefix="electra-bench-") as temporary:
        work = Path(temporary)
        ac_ladder = work / "ac-ladder.cir"
        ac_ladder.write_text(ladder(60, False), encoding="utf-8")
        stat_ladder = work / "stat-ladder.cir"
        stat_ladder.write_text(ladder(16, True), encoding="utf-8")
        workloads = {
            "startup": (["--version"], 25, 0, None),
            "divider": (["dc", divider], 15, 0, None),
            "typical_ac_62_unknowns": (["ac", ac_ladder, "10", "1Meg", "401", "--trace", "v(n60)"], 5, 0, 401),
            "transient_50001_points": (["tran", ROOT / "examples/rc-step.cir", "1u", "50m", "--trace", "v(out)"], 3, 0, 50001),
            "monte_carlo_18_unknowns": (["mc", stat_ladder, "v(n16)", "-100", "100", "20000", "42"], 5, 4, 20000),
        }
        results = {
            name: aggregate([run(options.time_tool, binary, args, exit_code, work / "usage") for _ in range(times)], points)
            for name, (args, times, exit_code, points) in workloads.items()
        }
    results["binary_bytes"] = {"cli": binary.stat().st_size, "gui": gui_binary.stat().st_size if gui_binary.is_file() else None}
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()

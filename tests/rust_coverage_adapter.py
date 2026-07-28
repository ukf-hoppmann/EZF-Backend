#!/usr/bin/env python3
"""Run Rust tests with coverage and export deterministic Harness evidence."""

from __future__ import annotations

import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
import xml.etree.ElementTree as ET


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--package", required=True)
    parser.add_argument("--source-prefix", required=True)
    parser.add_argument("--minimum-lines", type=float, required=True)
    parser.add_argument("--junit-path", type=Path, required=True)
    parser.add_argument("--coverage-path", type=Path, required=True)
    return parser.parse_args()


def normalized_path(value: str) -> str:
    return value.replace("\\", "/").lstrip("./")


def filter_coverage(source: Path, destination: Path, source_prefix: str) -> tuple[int, int]:
    tree = ET.parse(source)
    root = tree.getroot()
    prefix = normalized_path(source_prefix).rstrip("/") + "/"

    covered = 0
    valid = 0
    packages = root.find("packages")
    if packages is None:
        raise ValueError("Cobertura report does not contain packages")

    for package in list(packages):
        classes = package.find("classes")
        if classes is None:
            packages.remove(package)
            continue
        for class_node in list(classes):
            filename = normalized_path(class_node.attrib.get("filename", ""))
            if prefix not in filename and not filename.startswith(prefix):
                classes.remove(class_node)
                continue
            lines = class_node.find("lines")
            if lines is None:
                continue
            for line in lines:
                valid += 1
                if int(line.attrib.get("hits", "0")) > 0:
                    covered += 1
        if not list(classes):
            packages.remove(package)

    if valid == 0:
        raise ValueError(f"Coverage report contains no lines below {source_prefix}")

    line_rate = covered / valid
    root.attrib["line-rate"] = f"{line_rate:.6f}"
    root.attrib["lines-covered"] = str(covered)
    root.attrib["lines-valid"] = str(valid)
    destination.parent.mkdir(parents=True, exist_ok=True)
    tree.write(destination, encoding="utf-8", xml_declaration=True)
    return covered, valid


def write_junit(
    path: Path,
    *,
    duration: float,
    command_output: str,
    failure: str | None,
) -> None:
    suite = ET.Element(
        "testsuite",
        {
            "name": "rust-coverage",
            "tests": "1",
            "failures": "1" if failure else "0",
            "errors": "0",
            "skipped": "0",
            "time": f"{duration:.6f}",
        },
    )
    case = ET.SubElement(
        suite,
        "testcase",
        {
            "classname": "harness.rust",
            "name": "tests_and_line_coverage",
            "time": f"{duration:.6f}",
        },
    )
    if failure:
        ET.SubElement(case, "failure", {"message": failure}).text = failure
    ET.SubElement(case, "system-out").text = command_output[-16000:]
    path.parent.mkdir(parents=True, exist_ok=True)
    ET.ElementTree(suite).write(path, encoding="utf-8", xml_declaration=True)


def main() -> int:
    args = parse_args()
    temporary_coverage = args.coverage_path.with_suffix(".unfiltered.xml")
    cargo_target = Path(os.environ.get("XDG_CACHE_HOME", args.coverage_path.parent)) / "target"
    command = [
        "cargo",
        "llvm-cov",
        "--package",
        args.package,
        "--tests",
        "--cobertura",
        "--output-path",
        str(temporary_coverage),
    ]
    environment = os.environ.copy()
    environment["CARGO_TARGET_DIR"] = str(cargo_target)

    started = time.monotonic()
    completed = subprocess.run(
        command,
        check=False,
        capture_output=True,
        cwd=Path.cwd(),
        env=environment,
        text=True,
    )
    duration = time.monotonic() - started
    output = "\n".join(part for part in (completed.stdout, completed.stderr) if part)

    failure: str | None = None
    if completed.returncode != 0:
        failure = f"cargo llvm-cov exited with status {completed.returncode}"
    else:
        try:
            covered, valid = filter_coverage(
                temporary_coverage,
                args.coverage_path,
                args.source_prefix,
            )
            line_percent = covered / valid * 100
            output = f"{output}\nfiltered line coverage: {covered}/{valid} ({line_percent:.2f}%)"
            if line_percent < args.minimum_lines:
                failure = (
                    f"line coverage {line_percent:.2f}% is below "
                    f"{args.minimum_lines:.2f}%"
                )
        except (ET.ParseError, OSError, ValueError) as error:
            failure = str(error)
    temporary_coverage.unlink(missing_ok=True)
    try:
        shutil.rmtree(cargo_target)
    except OSError as error:
        failure = failure or f"could not remove temporary Cargo target: {error}"

    write_junit(
        args.junit_path,
        duration=duration,
        command_output=output,
        failure=failure,
    )
    if failure:
        print(failure, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

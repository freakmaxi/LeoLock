"""Prints the license texts of everything linked into the packaged binaries."""

import html
import json
import pathlib
import re
import subprocess

TARGETS = ("aarch64-unknown-linux-gnu", "aarch64-unknown-linux-musl")
MUSL = """Copyright (c) 2005-2020 Rich Felker, et al.

Permission is hereby granted, free of charge, to any person obtaining
a copy of this software and associated documentation files (the
"Software"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so, subject to
the following conditions:

The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT,
TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""


def run(*command):
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def packages():
    found = {}
    for target in TARGETS:
        data = json.loads(
            run("cargo", "metadata", "--locked", "--offline", "--format-version", "1",
                "--features", "panel", "--filter-platform", target))
        used = {node["id"] for node in data["resolve"]["nodes"]}
        for package in data["packages"]:
            if package["id"] in used and package["source"]:
                found[package["name"], package["version"]] = package
    return [found[key] for key in sorted(found)]


def texts(package):
    root = pathlib.Path(package["manifest_path"]).parent
    files = sorted(f for f in root.iterdir()
                   if f.is_file() and re.match(r"(?i)(licen[cs]e|copying|copyright|notice)", f.name))
    # Most crates offer a choice. MIT is used where it is offered.
    mit = [f for f in files if "MIT" in f.name.upper()]
    if mit and " AND " not in package["license"]:
        files = mit
    if package["name"] == "sdl2-sys":
        files = [root / "SDL" / "LICENSE.txt"]
    if not files:
        raise SystemExit(f"no license file for {package['name']}")
    return [f.read_text(encoding="utf-8").strip() for f in files]


def standard_library():
    path = pathlib.Path(run("rustc", "--print", "sysroot").strip())
    page = (path / "share/doc/rust/COPYRIGHT-library.html").read_text(encoding="utf-8")
    page = re.sub(r"(?s)<(style|script|head)\b.*?</\1>", "", page)
    text = html.unescape(re.sub(r"<[^>]+>", "", page))
    return re.sub(r"\n\s*\n+", "\n\n", text).strip()


def main():
    line = "=" * 72
    print("LeoLock includes the following software.")
    for package in packages():
        print(f"\n{line}\n{package['name']} {package['version']} ({package['license']})\n{line}\n")
        print("\n\n".join(texts(package)))
    print(f"\n{line}\nmusl libc (MIT)\n{line}\n\n{MUSL}")
    print(f"\n{line}\nRust standard library\n{line}\n\n{standard_library()}")


main()

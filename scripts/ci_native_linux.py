# SPDX-License-Identifier: AGPL-3.0-or-later
"""Build one Linux native slice before publishing, without signing or network writes."""
import argparse
import json
import platform
from pathlib import Path

import native_artifact
from release_engine_lib import linux_library


def default_arch() -> str:
    machine = platform.machine().lower()
    return "aarch64" if machine in ("arm64", "aarch64") else "x86_64"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--arch", choices=("x86_64", "aarch64"), default=default_arch())
    args = parser.parse_args()
    body = linux_library(args.arch, prebuilt=False)
    if body is None:
        raise SystemExit(f"Linux native build failed for {args.arch}")
    library = Path("out/linux") / args.arch / "libwfsim_native.so"
    library.parent.mkdir(parents=True, exist_ok=True)
    library.write_bytes(body)
    native_artifact.stamp(library, json.loads(Path("site/release.json").read_text(encoding="utf-8")))


if __name__ == "__main__":
    main()

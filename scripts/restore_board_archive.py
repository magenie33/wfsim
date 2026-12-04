#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Restore the pinned historical board into a new directory."""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import tarfile
import tempfile
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[1]
PIN = ROOT / "deploy/board-archive.json"


def download(url, target, digest, maximum):
    checksum = hashlib.sha256()
    size = 0
    request = Request(url, headers={"User-Agent": "WFSim-archive-restore/1"})
    with urlopen(request, timeout=120) as response, target.open("xb") as output:
        while chunk := response.read(1 << 20):
            size += len(chunk)
            if size > maximum:
                raise ValueError("download exceeds the archive pin")
            checksum.update(chunk)
            output.write(chunk)
    if checksum.hexdigest() != digest:
        raise ValueError(f"digest mismatch for {target.name}")
    return size


def unpack(archive, files, stage):
    pending = dict(files)
    with tarfile.open(archive, mode="r|gz") as source:
        for member in source:
            if member.isdir():
                continue
            name = PurePosixPath(member.name)
            if (not member.isfile() or not name.parts or name.parts[0] != "site"
                    or not re.fullmatch(r"site/(board/([a-z0-9_]+/)*[a-z0-9_]+\.json|board\.meta\.json)", member.name)):
                raise ValueError(f"invalid archive member: {member.name}")
            entry = pending.pop(member.name, None)
            if entry is None or member.size != entry["bytes"]:
                raise ValueError(f"unexpected archive member or length: {member.name}")
            path = stage / name.relative_to("site")
            path.parent.mkdir(parents=True, exist_ok=True)
            checksum = hashlib.sha256()
            with source.extractfile(member) as stream, path.open("xb") as output:
                while chunk := stream.read(1 << 20):
                    checksum.update(chunk)
                    output.write(chunk)
            if checksum.hexdigest() != entry["sha256"]:
                raise ValueError(f"invalid file digest: {member.name}")
    if pending or not (stage / "board.meta.json").is_file() or not (stage / "board/index.json").is_file():
        raise ValueError("incomplete historical board")


def restore(destination):
    if destination.exists():
        raise FileExistsError(f"restore destination already exists: {destination}")
    pin = json.loads(PIN.read_text())
    digest = pin["archive_sha256"]
    if not re.fullmatch(r"[0-9a-f]{64}", digest):
        raise ValueError("invalid archive pin")
    base = f"https://cdn.wfsim.app/archives/board/{digest}"
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as scratch:
        temp = Path(scratch)
        manifest, archive = temp / "manifest.json", temp / "snapshot.tar.gz"
        download(base + "/manifest.json", manifest, pin["manifest_sha256"], 8 << 20)
        metadata = json.loads(manifest.read_bytes())
        if metadata["archive_sha256"] != digest:
            raise ValueError("manifest names another archive")
        size = download(base + "/snapshot.tar.gz", archive, digest, pin["archive_bytes"])
        if size != pin["archive_bytes"]:
            raise ValueError("archive length differs from its pin")
        stage = temp / "restored"
        unpack(archive, metadata["files"], stage)
        stage.rename(destination)
    print(f"restored {len(metadata['files'])} verified files into {destination}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    restore(parser.parse_args().destination)

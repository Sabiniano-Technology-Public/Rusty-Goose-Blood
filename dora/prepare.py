"""Materialize a narrowly patched, verified Zenoh transport for the RGB adapter."""

import hashlib
import io
import os
from pathlib import Path
import tarfile
import tempfile
from urllib.request import urlopen


HERE = Path(__file__).resolve().parent
TARGET = HERE / ".zenoh-transport"
NAME = "zenoh-transport-1.10.2"
CRATE = NAME + ".crate"
# Original crates.io checksum from the unpatched dora/Cargo.lock.
SHA256 = "b652b7a1a79d23b601920b425747d60c4838f44d64151bf77a963f7508de739b"
ARCHIVE_SIZE = 215562
HANDOFF = "src/unicast/establishment/ext/shm/handoff.rs"


def archive():
    cargo = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    cached = sorted((cargo / "registry/cache").glob(f"*/{CRATE}"))
    if (TARGET / CRATE).is_file() or cached:
        path = TARGET / CRATE if (TARGET / CRATE).is_file() else cached[0]
        with path.open("rb") as handle:
            data = handle.read(ARCHIVE_SIZE + 1)
    elif os.environ.get("CARGO_NET_OFFLINE") == "true":
        raise SystemExit(f"Offline and missing {CRATE} in the Cargo cache")
    else:
        url = f"https://static.crates.io/crates/zenoh-transport/{CRATE}"
        with urlopen(url, timeout=60) as response:
            data = response.read(ARCHIVE_SIZE + 1)
    if hashlib.sha256(data).hexdigest() != SHA256:
        raise SystemExit(f"Checksum mismatch for {CRATE}")
    return data


def replace(source, before, after):
    if source.count(before) != 1:
        raise SystemExit(f"Unexpected Zenoh source at {before!r}")
    return source.replace(before, after)


def patched_files(data):
    files = {CRATE: data}
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as tar:
        for item in tar:
            name = Path(item.name).relative_to(NAME).as_posix()
            if name in ("Cargo.toml", "README.md") or name.startswith(("src/", "tests/")):
                if not item.isfile() or ".." in Path(name).parts or name in files:
                    raise SystemExit(f"Unexpected archive entry {item.name}")
                files[name] = tar.extractfile(item).read()

    # SegQueue provides the same unbounded FIFO push/pop used by SHM handoff.
    # Avoid lockfree's unpatched owned-alloc dependency (RUSTSEC-2026-0291).
    manifest = replace(files["Cargo.toml"], b'"lockfree"', b'"crossbeam-queue"')
    manifest = replace(
        manifest,
        b'[dependencies.lockfree]\nversion = "0.5"',
        b'[dependencies.crossbeam-queue]\nversion = "=0.3.14"',
    )
    files[HANDOFF] = replace(
        files[HANDOFF], b"lockfree::queue::Queue<", b"crossbeam_queue::SegQueue<"
    )
    # Zenoh uses only the block API. Keep checked decoding (RUSTSEC-2026-0041).
    files["Cargo.toml"] = replace(
        manifest,
        b'[dependencies.lz4_flex]\nversion = "0.10.0"',
        b'[dependencies.lz4_flex]\nversion = "=0.11.6"\ndefault-features = false\n'
        b'features = ["std", "safe-encode", "safe-decode", "checked-decode"]',
    )
    return files


def prepare():
    if TARGET.is_symlink() or (TARGET / CRATE).is_symlink():
        raise SystemExit("Refusing a symlink in the Zenoh cache")
    files = patched_files(archive())
    if not TARGET.exists():
        with tempfile.TemporaryDirectory(dir=HERE) as tmp:
            root = Path(tmp) / NAME
            for name, data in files.items():
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
            root.rename(TARGET)

    # Compare with the freshly reconstructed tree, including file names. Never
    # trust a marker file or silently overwrite an edited dependency.
    directories = {p for name in files for p in Path(name).parents}
    pending = [TARGET]
    while pending:
        for path in pending.pop().iterdir():
            name = path.relative_to(TARGET)
            if path.is_symlink():
                raise SystemExit(f"Unexpected Zenoh symlink {path}")
            if name in directories and path.is_dir():
                pending.append(path)
                continue
            expected = files.pop(name.as_posix(), None)
            if (expected is None or not path.is_file() or
                    path.stat().st_size != len(expected) or path.read_bytes() != expected):
                raise SystemExit(f"Unexpected or modified Zenoh file {path}")
    if files:
        raise SystemExit(f"Missing Zenoh file {next(iter(files))}")
    print(f"Verified {NAME} with the RGB transport patch")


if __name__ == "__main__":
    prepare()

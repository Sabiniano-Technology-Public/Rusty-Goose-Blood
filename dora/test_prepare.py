"""Offline checks after running prepare.py once."""

import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import prepare


class TransportTest(unittest.TestCase):
    def setUp(self):
        original = prepare.TARGET / prepare.CRATE
        root = Path(self.enterContext(tempfile.TemporaryDirectory(dir=prepare.HERE)))
        self.target = root / "transport"
        self.enterContext(patch.object(prepare, "TARGET", self.target))
        self.enterContext(patch.dict(os.environ, CARGO_NET_OFFLINE="true", CARGO_HOME=str(root)))
        self.cached = root / "registry/cache/test" / prepare.CRATE
        self.cached.parent.mkdir(parents=True)
        self.cached.write_bytes(original.read_bytes())

    def test_repeats_offline_and_rejects_source_changes(self):
        prepare.prepare()
        self.cached.unlink()
        prepare.prepare()
        source = self.target / prepare.HANDOFF
        self.assertIn(b"crossbeam_queue::SegQueue", source.read_bytes())
        source.write_bytes(b"changed")
        with self.assertRaisesRegex(SystemExit, "modified"):
            prepare.prepare()
        self.assertEqual(source.read_bytes(), b"changed")
        source.unlink()
        with self.assertRaisesRegex(SystemExit, "Missing"):
            prepare.prepare()

    def test_refuses_stale_files_and_links(self):
        prepare.prepare()
        extra = self.target / "build.rs"
        extra.touch()
        with self.assertRaisesRegex(SystemExit, "Unexpected"):
            prepare.prepare()
        extra.unlink()
        extra.symlink_to(self.target / prepare.HANDOFF)
        with self.assertRaisesRegex(SystemExit, "Unexpected"):
            prepare.prepare()
        extra.unlink()
        extra.mkdir()
        with self.assertRaisesRegex(SystemExit, "Unexpected"):
            prepare.prepare()

    def test_corrupt_archive_never_installed(self):
        self.cached.write_bytes(b"corrupt")
        with self.assertRaisesRegex(SystemExit, "Checksum mismatch"):
            prepare.prepare()
        self.assertFalse(self.target.exists())


if __name__ == "__main__":
    unittest.main()

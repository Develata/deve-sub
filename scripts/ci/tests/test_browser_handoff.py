import base64
import io
import lzma
from pathlib import Path
import sys
import tarfile
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import browser_handoff as handoff


class BrowserHandoffTests(unittest.TestCase):
    def test_round_trip_preserves_only_approved_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = root / 'source'
            for name in handoff.FILES:
                path = source / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(name.encode())
            packed = root / 'packed'
            handoff.pack(source, packed)
            restored = root / 'restored'
            handoff.unpack(packed.read_bytes(), restored)
            for name in handoff.FILES:
                self.assertEqual((restored / name).read_bytes(), (source / name).read_bytes())
            with self.assertRaises(FileExistsError):
                handoff.unpack(packed.read_bytes(), restored)
            (source / 'unexpected.log').touch()
            with self.assertRaises(ValueError):
                handoff.pack(source, root / 'another')

    def test_invalid_bundle_cannot_populate_destination(self):
        with tempfile.TemporaryDirectory() as tmp:
            restored = Path(tmp) / 'restored'
            raw = io.BytesIO()
            with tarfile.open(fileobj=raw, mode='w') as archive:
                archive.addfile(tarfile.TarInfo('unexpected.log'))
            for content in (b'', b'!', b'A' * (handoff.MAX_SECRET + 1),
                            base64.b64encode(lzma.compress(raw.getvalue())),
                            base64.b64encode(lzma.compress(bytes(handoff.MAX_TAR + 1)))):
                with self.subTest(size=len(content)), self.assertRaises(ValueError):
                    handoff.unpack(content, restored)
                self.assertFalse(restored.exists())

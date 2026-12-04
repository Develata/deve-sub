"""Transport reviewed local-browser reports through one release environment secret."""
import argparse
import base64
import io
import lzma
import os
from pathlib import Path
import tarfile

MAX_SECRET = 48 * 1024
MAX_TAR = 8 * 1024 * 1024
# Only the registered raw reports and producer receipts may leave the local runner.
FILES = frozenset({
    'manifest.json', 'local.json', 'browser.json', 'preparation.log',
    'binary-producer.json', 'wasm-producer.json', 'suites/summary.json',
} | {
    f'suites/{group}/{report}'
    for group in ('legacy', 'functional-desktop', 'functional-mobile', 'normal')
    for report in ('results.json', 'command.log')
})


def pack(root, output):
    from local_browser import inventory
    if set(inventory(root)) != FILES - {'manifest.json'}:
        raise ValueError('unexpected evidence file set')
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode='w', format=tarfile.USTAR_FORMAT) as archive:
        for name in sorted(FILES):
            path = root / name
            info = tarfile.TarInfo(name)
            info.size = path.stat().st_size
            if raw.tell() + info.size > MAX_TAR:
                raise ValueError('evidence exceeds transport limit')
            with path.open('rb') as source:
                archive.addfile(info, source)
    if raw.tell() > MAX_TAR:
        raise ValueError('evidence exceeds transport limit')
    encoded = base64.b64encode(lzma.compress(raw.getvalue()))
    if len(encoded) > MAX_SECRET:
        raise ValueError('evidence exceeds GitHub environment secret limit')
    with open(output, 'xb', opener=private_file) as destination:
        destination.write(encoded)


def private_file(path, flags):
    return os.open(path, flags, 0o600)


def unpack(encoded, root):
    if not encoded or len(encoded) > MAX_SECRET:
        raise ValueError('missing or oversized release evidence')
    compressed = base64.b64decode(encoded, validate=True)
    decoder = lzma.LZMADecompressor(format=lzma.FORMAT_XZ, memlimit=32 * 1024 * 1024)
    raw = decoder.decompress(compressed, max_length=MAX_TAR + 1)
    if len(raw) > MAX_TAR or not decoder.eof or decoder.unused_data:
        raise ValueError('invalid evidence compression')
    # Never extract archive metadata, links or paths supplied by an archive.
    files = {}
    with tarfile.open(fileobj=io.BytesIO(raw), mode='r:') as archive:
        for member in archive:
            if (member.name not in FILES or member.name in files
                    or member.type != tarfile.REGTYPE or member.sparse is not None
                    or not 0 <= member.size <= len(raw)):
                raise ValueError('unexpected evidence entry')
            files[member.name] = archive.extractfile(member).read()
    if files.keys() != FILES:
        raise ValueError('incomplete release evidence')
    root.mkdir(mode=0o700, exist_ok=False)
    for name, content in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(content)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_subparsers(dest='action', required=True)
    pack_args = actions.add_parser('pack')
    pack_args.add_argument('root', type=Path)
    pack_args.add_argument('output', type=Path)
    actions.add_parser('unpack').add_argument('root', type=Path)
    args = parser.parse_args()
    if args.action == 'pack':
        pack(args.root, args.output)
    else:
        unpack(os.environ.get('LOCAL_BROWSER_BUNDLE', ''), args.root)


if __name__ == '__main__':
    main()

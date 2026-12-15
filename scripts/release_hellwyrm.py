"""Build the pinned release atlas without reading any installed user data."""
import hashlib
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from prepare_hellwyrm import CHECKSUMS, DISPLAY, prepare

BASE = 'https://bubaigei.com/wp-content/uploads/diablos/d4/'
OUTPUTS = {
    'zones.json': 'ae41b0f3f605498ec29b710bda650e21d131f60984cb4b4e58cd97876422aafb',
    'terrain.bin': '5cca037c6d66de71ccf92e124f36eba820bef3e2bfbb7a492b0d4a99de7f8483',
}


def build(output):
    with TemporaryDirectory() as directory:
        cache = Path(directory)
        for name in CHECKSUMS:
            url = BASE + ('' if name == DISPLAY else 'maps/') + name
            subprocess.run(['curl.exe', '-q', '-fsSL', '--proto', '=https',
                            '--retry', '2', '--max-time', '60', '--max-filesize',
                            '33554432', '-o', str(cache / name), url], check=True)
        # prepare checks all source hashes before decoding the images.
        atlas = cache / 'atlas'
        prepare(cache, atlas)
        for name, digest in OUTPUTS.items():
            if hashlib.sha256((atlas / name).read_bytes()).hexdigest() != digest:
                raise ValueError('unexpected release atlas: ' + name)
        output.mkdir(parents=True, exist_ok=False)
        for name in OUTPUTS:
            (output / name).write_bytes((atlas / name).read_bytes())


if __name__ == '__main__':
    build(Path(sys.argv[1]))

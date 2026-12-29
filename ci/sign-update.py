"""Signs a Windows installer, so that the installed apps take it as an update.

Usage:
  sign-update.py new-key <key file>                      makes the key, once
  sign-update.py sign <key file> <installer> <build>     prints what the panel hands out

The key file stays on the computer of the person who publishes. It never goes to the
server, to GitHub or into a log: whoever has it can put a program on every computer.
The app holds the other half, in brand/extra/src/updater/soni.rs.
"""
import base64
import datetime
import hashlib
import json
import os
import re
import sys

from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

SIGNED_FOR = b'soni-desktop update note v1\n'
VERSIONS = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'versions.env')
KEY_FILE = """Soni Desktop: the key that signs new versions of the app. Made {day}.

Every Windows computer with Soni Desktop installs what this key has signed.
Keep it only in this folder and on the USB copy of this folder. Never send it,
never put it on the server, in Google Drive or on GitHub.
Without it no new version can be sent to the computers any more: then every
computer needs a new installer by hand.

private-key: {private}
public-key: {public}
"""


def new_key(path):
    key = Ed25519PrivateKey.generate()
    raw = serialization.Encoding.Raw
    private = key.private_bytes(raw, serialization.PrivateFormat.Raw, serialization.NoEncryption())
    public = key.public_key().public_bytes(raw, serialization.PublicFormat.Raw)
    # 'x' never writes over a key that is already there.
    with open(path, 'x', encoding='utf-8', newline='\r\n') as f:
        f.write(KEY_FILE.format(day=datetime.date.today().isoformat(),
                                private=base64.b64encode(private).decode(),
                                public=base64.b64encode(public).decode()))
    print('public key for the app:', ', '.join(str(b) for b in public))


def sign(path, installer, build):
    found = re.search(r'^private-key: (\S+)$', open(path, encoding='utf-8').read(), re.M)
    if not found:
        sys.exit('This is not the key file.')
    if not re.fullmatch(r'20\d{10}', build):
        sys.exit('The build number is a time like 202612281630.')
    version = re.search(r'^SONI_VERSION=(\d+\.\d+\.\d+)$', open(VERSIONS, encoding='utf-8').read(), re.M)
    if not version:
        sys.exit('There is no version number in versions.env.')
    key = Ed25519PrivateKey.from_private_bytes(base64.b64decode(found.group(1)))
    data = open(installer, 'rb').read()
    note = json.dumps({
        'app': 'Soni Desktop',
        'platform': 'windows',
        'arch': 'x86_64',
        'build': int(build),
        'version': version.group(1),
        'size': len(data),
        'sha256': hashlib.sha256(data).hexdigest(),
    }, separators=(',', ':'))
    signature = key.sign(SIGNED_FOR + note.encode())
    key.public_key().verify(signature, SIGNED_FOR + note.encode())
    print(json.dumps({'note': note, 'sign': base64.b64encode(signature).decode()}))


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == 'new-key':
        new_key(sys.argv[2])
    elif len(sys.argv) == 5 and sys.argv[1] == 'sign' and os.path.isfile(sys.argv[3]):
        sign(*sys.argv[2:])
    else:
        sys.exit(__doc__)
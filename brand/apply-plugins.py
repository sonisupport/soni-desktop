#!/usr/bin/env python3
"""Puts our name in two building blocks that a build downloads, and repairs a fault in one of them.

Usage: python -I apply-plugins.py <source folder>   the window library, after `flutter pub get`
       python -I apply-plugins.py --cargo           the video library, after `cargo fetch`
It can run more than once. The name of the base program comes from
ci/versions.env; here it is written as OldName, oldname and so on.
"""
import glob
import importlib.util
import json
import os
import sys
from urllib.parse import urlparse
from urllib.request import url2pathname

sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location(
    'brand', os.path.join(os.path.dirname(os.path.abspath(__file__)), 'apply-brand.py'))
brand = importlib.util.module_from_spec(spec)
spec.loader.exec_module(brand)

# File, old text, new text, how many times it is there.
FLUTTER = {
    'desktop_multi_window': (
        # The connection window looks up its icon by this name.
        ('linux/flutter_window.cc', 'gtk_icon_theme_load_icon(theme, "oldname",',
         'gtk_icon_theme_load_icon(theme, "sonidesktop",', 1),
        ('linux/flutter_window.cc', 'oldname_is_subwindow', 'sonidesktop_is_subwindow', 2),
        ('linux/desktop_multi_window_plugin.cc', 'oldname_is_subwindow', 'sonidesktop_is_subwindow', 2),
        ('linux/desktop_multi_window_plugin.cc', '"[oldname multi-window plugin]', '"[multi-window plugin]', 1),
        ('windows/flutter_window.cc', '_T("OldnameMultiWindow")', '_T("SoniDesktopMultiWindow")', 1),
        ('windows/flutter_window.cc', '"oldname: Flutter window "', '"Soni Desktop: Flutter window "', 1),
        # Alt+F4 calls Show() and then Hide(). Windows can carry out the queued show last,
        # and an empty window stays. A hide in the same queue comes after that show.
        ('windows/base_flutter_window.cc', '  ShowWindow(handle, SW_HIDE);\n}',
         '  ShowWindow(handle, SW_HIDE);\n  ShowWindowAsync(handle, SW_HIDE);\n}', 1),
    ),
}
CARGO = (
    ('hwcodec-*/*/src/ffmpeg_ram/encode.rs', '"OLDNAME_HWCODEC_NVENC_GPU"', '"SONIDESKTOP_HWCODEC_NVENC_GPU"', 1),
)


def patch(path, old, new, count):
    old = brand.orig(old)
    with open(path, encoding='utf-8', newline='') as f:
        text = f.read()
    if '\r\n' in text:
        old, new = old.replace('\n', '\r\n'), new.replace('\n', '\r\n')
    if text.count(old) == count:
        with open(path, 'w', encoding='utf-8', newline='') as f:
            f.write(text.replace(old, new))
    elif old in text or text.count(new) != count:
        sys.exit(f'{path}: patch point changed: {old!r}')


def main():
    if sys.argv[1] == '--cargo':
        home = os.environ.get('CARGO_HOME') or os.path.join(os.path.expanduser('~'), '.cargo')
        for name, old, new, count in CARGO:
            paths = glob.glob(os.path.join(home, 'git', 'checkouts', *name.split('/')))
            if not paths:
                sys.exit(f'{name} is not in {home}; run `cargo fetch` first')
            for path in paths:
                patch(path, old, new, count)
                print(f'name set in {path}')
        return
    config = os.path.join(os.path.abspath(sys.argv[1]), 'flutter', '.dart_tool', 'package_config.json')
    with open(config, encoding='utf-8') as f:
        roots = {p['name']: p['rootUri'] for p in json.load(f)['packages']}
    for package, patches in FLUTTER.items():
        uri = urlparse(roots[package])
        if uri.scheme != 'file':
            sys.exit(f'{package}: unexpected place {roots[package]}')
        folder = url2pathname(uri.path)
        for name, old, new, count in patches:
            patch(os.path.join(folder, *name.split('/')), old, new, count)
        print(f'{package}: {len(patches)} changes made in {folder}')


if __name__ == '__main__':
    main()
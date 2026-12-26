#!/usr/bin/env python3
"""Puts our name in the window library that Flutter downloads.

Usage: python -I apply-plugins.py <source folder>
Run it after `flutter pub get`. It can run more than once.
"""
import json
import os
import sys
from urllib.parse import urlparse
from urllib.request import url2pathname

PATCHES = {
    'desktop_multi_window': [
        # The connection window looks up its icon by this name.
        ('linux/flutter_window.cc', 'gtk_icon_theme_load_icon(theme, "rustdesk",',
         'gtk_icon_theme_load_icon(theme, "sonidesktop",'),
        ('linux/desktop_multi_window_plugin.cc', '"[rustdesk multi-window plugin]', '"[multi-window plugin]'),
        ('windows/flutter_window.cc', '_T("RustdeskMultiWindow")', '_T("SoniDesktopMultiWindow")'),
        ('windows/flutter_window.cc', '"rustdesk: Flutter window "', '"Soni Desktop: Flutter window "'),
    ],
}


def main():
    config = os.path.join(os.path.abspath(sys.argv[1]), 'flutter', '.dart_tool', 'package_config.json')
    with open(config, encoding='utf-8') as f:
        roots = {p['name']: p['rootUri'] for p in json.load(f)['packages']}
    for package, patches in PATCHES.items():
        uri = urlparse(roots[package])
        if uri.scheme != 'file':
            sys.exit(f'{package}: unexpected place {roots[package]}')
        folder = url2pathname(uri.path)
        for name, old, new in patches:
            path = os.path.join(folder, *name.split('/'))
            with open(path, encoding='utf-8', newline='') as f:
                text = f.read()
            if text.count(old) == 1:
                with open(path, 'w', encoding='utf-8', newline='') as f:
                    f.write(text.replace(old, new))
            elif text.count(new) != 1:
                sys.exit(f'{package}/{name}: patch point changed: {old!r}')
        print(f'{package}: {len(patches)} names set in {folder}')


if __name__ == '__main__':
    main()

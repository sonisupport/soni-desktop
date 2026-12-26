#!/usr/bin/env python3
"""Turn a clean checkout of the upstream 1.5.5 source into the Soni Desktop source.

Usage: apply-brand.py <source folder>

Run it once, on a clean checkout with submodules, before the bridge generation.
Server settings come from the environment, so that they are not in this script:
  SONI_ID_SERVER, SONI_RELAY_SERVER, SONI_API_SERVER, SONI_SERVER_KEY
The script stops when a patch point is not exactly as expected.
"""
import os
import re
import shutil
import subprocess
import sys

NAME = 'Soni Desktop'          # what people see
CODE = 'SoniDesktop'           # files, folders, services
SITE = 'https://sonidesktop.com'
API = 'https://api.sonidesktop.com'
DOWNLOADS = 'https://downloads.sonidesktop.com'
SOURCE = DOWNLOADS + '/source'
MAKER = 'Soni Interiors'
NOTICE = f'''{NAME}

This program is a modified version of free software.
Copyright (C) Purslane Tech Pte. Ltd. and its contributors.
Modified by {MAKER}, December 2026: name, icons, server settings and links.

It is distributed under the GNU Affero General Public License, version 3,
in the hope that it will be useful, but WITHOUT ANY WARRANTY.
The licence text follows or is in the file LICENCE next to this one.
Complete source code: {SOURCE}

'''

SKIP = ('docs/', '.github/', 'flatpak/', 'appimage/', 'fastlane/', 'res/msi/',
        'flutter/android/', 'flutter/ios/', 'res/vcpkg', 'res/fdroid')
SKIP_NAME = re.compile(r'^(README|LICEN|CLAUDE|AGENTS|CODE_OF|CONTRIB|SECURITY)', re.I)

HERE = os.path.dirname(os.path.abspath(__file__))


def env(name):
    value = os.environ.get(name, '').strip()
    if not value or '"' in value or '\\' in value:
        sys.exit(f'{name} is missing or not usable')
    return value


def tracked(root):
    out = subprocess.run(['git', '-C', root, 'ls-files', '-z'], capture_output=True, check=True)
    return [f for f in out.stdout.decode().split('\0') if f]


def read(path):
    with open(path, 'rb') as f:
        return f.read()


def write(path, data):
    with open(path, 'wb') as f:
        f.write(data)


# ---------------------------------------------------------------- exact patches

# The "Why this happens" button in the keyboard question for Linux computers.
WHY_LINK = """          TextButton(
            onPressed: consentInProgress
                ? null
                : () async {
                    try {
                      final opened = await openWaylandKeyboardIssueUrl();
                      if (!opened) {
                        // Opening this optional help link almost never fails in
                        // normal desktop environments. Keep the result handled
                        // for review hygiene, but avoid a low-value user toast.
                        debugPrint('Failed to open Wayland keyboard issue URL');
                      }
                    } catch (e) {
                      debugPrint(
                          'Failed to open Wayland keyboard issue URL: $e');
                    }
                  },
            style: TextButton.styleFrom(
              foregroundColor: Colors.blue,
              padding: EdgeInsets.zero,
              minimumSize: Size.zero,
              tapTargetSize: MaterialTapTargetSize.shrinkWrap,
            ),
            child: Text(
              translate('Why this happens'),
              style: const TextStyle(decoration: TextDecoration.underline),
            ),
          ).marginOnly(bottom: 6),
"""


def specials(cfg):
    disp = 'crate::get_display_name()'
    app = 'crate::get_app_name()'
    settings = ''.join(
        f'\n        ("{k}".to_owned(), "{v}".to_owned()),' for k, v in cfg['overwrite'])
    builtin = ''.join(
        f'\n        ("{k}".to_owned(), "{v}".to_owned()),' for k, v in cfg['builtin'])
    common = 'src/common.rs'
    conf = 'libs/hbb_common/src/config.rs'
    win = 'src/platform/windows.rs'
    settingp = 'flutter/lib/desktop/pages/desktop_setting_page.dart'
    toolbar = 'flutter/lib/common/widgets/toolbar.dart'
    installp = 'flutter/lib/desktop/pages/install_page.dart'
    artifact = 'src/updater/artifact.rs'
    return [
        # --- what the app calls itself on screen
        (common, '#[inline]\npub fn is_rustdesk() -> bool {',
         '/// The name that people see. `get_app_name()` is for files, folders and services.\n'
         '#[inline]\npub fn get_display_name() -> String {\n    "' + NAME + '".to_owned()\n}\n\n'
         '#[inline]\npub fn is_rustdesk() -> bool {', 1),
        (common, 'pub fn is_custom_client() -> bool {\n    get_app_name() != "RustDesk"\n}',
         'pub fn is_custom_client() -> bool {\n    true\n}', 1),
        ('src/tray.rs', f'                {app},\n', f'                {disp},\n', 2),
        ('src/platform/delegate.rs', f'"Quit {{}}", {app}', f'"Quit {{}}", {disp}', 1),
        ('src/platform/gtk_sudo.rs', f'.title({app})', f'.title({disp})', 2),
        ('src/ipc.rs', f'&{app},           // Our', f'&{disp},       // Our', 1),
        ('src/client.rs', f'&{app}, // Our', f'&{disp}, // Our', 1),
        ('src/core_main.rs', '.title(&config::APP_NAME.read().unwrap())',
         f'.title(&{disp})', 2),
        ('src/core_main.rs',
         f'&crate::platform::FLUTTER_RUNNER_WIN32_WINDOW_CLASS,\n            &{app},',
         f'&crate::platform::FLUTTER_RUNNER_WIN32_WINDOW_CLASS,\n            &{disp},', 1),
        ('src/flutter.rs', f'crate::platform::wide_string(&{app})',
         f'crate::platform::wide_string(&{disp})', 1),
        ('src/ui.rs', f'frame.set_title(&{app})', f'frame.set_title(&{disp})', 1),
        ('src/auth_2fa.rs', 'const ISSUER: &str = "RustDesk";',
         f'const ISSUER: &str = "{NAME}";', 1),
        ('libs/base/src/platform/mod.rs', '            "RustDesk",\n',
         f'            "{NAME}",\n', 1),
        ('flutter/lib/common.dart',
         'String getWindowName({WindowType? overrideType}) {\n'
         '  final name = bind.mainGetAppNameSync();',
         'String getWindowName({WindowType? overrideType}) {\n'
         f"  const name = '{NAME}';", 1),
        ('flutter/lib/common.dart',
         "String _appName = '';\nString get appName {\n  if (_appName.isEmpty) {\n"
         "    _appName = bind.mainGetAppNameSync();\n  }\n  return _appName;\n}",
         f"String get appName => '{NAME}';", 1),
        ('flutter/lib/main.dart',
         "              ? '${bind.mainGetAppNameSync()} Web Client V2 (Preview)'\n"
         "              : bind.mainGetAppNameSync(),",
         f"              ? '{NAME} Web Client V2 (Preview)'\n              : '{NAME}',", 1),
        ('flutter/lib/desktop/widgets/tabbar_widget.dart',
         '                              "RustDesk",\n', f'                              "{NAME}",\n', 1),
        ('flutter/lib/web/bridge.dart',
         '    // is_custom_client() checks if app name is not "RustDesk"\n'
         '    return mainGetAppNameSync(hint: hint) != "RustDesk";', '    return true;', 1),
        ('flutter/linux/my_application.cc', '(header_bar, "rustdesk")', f'(header_bar, "{NAME}")', 1),
        ('flutter/linux/my_application.cc', '(window, "rustdesk")', f'(window, "{NAME}")', 1),
        ('flutter/linux/CMakeLists.txt', 'com.carriez.flutter_hbb', 'com.soniinteriors.sonidesktop', 1),
        ('flutter/macos/Runner/Configs/AppInfo.xcconfig', 'com.carriez.flutterHbb',
         'com.soniinteriors.sonidesktop', 1),
        ('flutter/macos/Runner/Info.plist', '\t<key>CFBundleName</key>\n',
         f'\t<key>CFBundleDisplayName</key>\n\t<string>{NAME}</string>\n\t<key>CFBundleName</key>\n', 1),
        ('flutter/windows/runner/main.cpp', 'app_name = L"RustDesk";', f'app_name = L"{NAME}";', 1),
        ('flutter/windows/runner/Runner.rc', '"CompanyName", "Purslane Tech Pte. Ltd."',
         f'"CompanyName", "{MAKER}"', 1),
        ('flutter/windows/runner/Runner.rc', '"FileDescription", "RustDesk Remote Desktop"',
         f'"FileDescription", "{NAME}"', 1),
        ('flutter/windows/runner/Runner.rc', '"ProductName", "RustDesk"',
         f'"ProductName", "{NAME}"', 1),
        ('flutter/windows/runner/Runner.rc', 'All rights reserved."',
         f'All rights reserved. Modified by {MAKER}, 2026."', 1),
        ('Cargo.toml', 'authors = ["rustdesk <info@rustdesk.com>"]',
         f'authors = ["Purslane Tech Pte. Ltd.", "{MAKER}"]', 1),
        ('Cargo.toml', '"RustDesk Remote Desktop"', f'"{NAME}"', 2),
        ('Cargo.toml', 'ProductName = "RustDesk"', f'ProductName = "{NAME}"', 1),
        ('Cargo.toml', 'All rights reserved."', f'All rights reserved. Modified by {MAKER}, 2026."', 1),
        ('libs/portable/Cargo.toml', '"RustDesk Remote Desktop"', f'"{NAME}"', 2),
        ('libs/portable/Cargo.toml', 'ProductName = "RustDesk"', f'ProductName = "{NAME}"', 1),
        ('libs/portable/Cargo.toml', 'All rights reserved."',
         f'All rights reserved. Modified by {MAKER}, 2026."', 1),
        # The installer finds its files by this name. It has 8 letters upstream and more here.
        ('libs/portable/src/bin_reader.rs', 'const IDENTIFIER_LENGTH: usize = 8;',
         'const IDENTIFIER_LENGTH: usize = IDENTIFIER.len();', 1),
        ('res/rustdesk.desktop', 'Name=RustDesk\n', f'Name={NAME}\n', 1),
        ('res/rustdesk-link.desktop', 'Name=RustDesk\n', f'Name={NAME}\n', 1),
        ('res/rustdesk.service', 'Description=RustDesk\n', f'Description={NAME}\n', 1),
        ('build.py', 'Maintainer: rustdesk <info@rustdesk.com>', f'Maintainer: {MAKER}', 1),
        ('build.py', 'Conflicts: rustdesk-unattended-wayland\nReplaces: rustdesk-unattended-wayland\n', '', 1),

        # --- licence and notice of changes go into the Linux package
        ('build.py', "    system2('mkdir -p tmpdeb/DEBIAN')\n    generate_control_file(version)\n",
         "    system2('mkdir -p tmpdeb/DEBIAN tmpdeb/usr/share/doc/sonidesktop')\n"
         "    system2('cat ../NOTICE.txt ../LICENCE > tmpdeb/usr/share/doc/sonidesktop/copyright')\n"
         "    generate_control_file(version)\n", 2),

        # --- Windows: names in Start menu, desktop and the list of installed apps
        (win, '{app_name}.lnk', f'{NAME}.lnk', 11),
        (win, f'            tmp_path,\n            {app}\n', f'            tmp_path,\n            {disp}\n', 1),
        (win, 'Start Menu\\\\Programs\\\\{}",\n        crate::get_app_name()',
         f'Start Menu\\\\Programs\\\\{{}}",\n        {disp}', 1),
        (win, '/v DisplayName /t REG_SZ /d \\"{app_name}\\"',
         f'/v DisplayName /t REG_SZ /d \\"{NAME}\\"', 1),
        (win, '/v Publisher /t REG_SZ /d \\"{app_name}\\"',
         f'/v Publisher /t REG_SZ /d \\"{MAKER}\\"', 1),
        (win, 'DisplayName= \\"{app_name} Service\\"', f'DisplayName= \\"{NAME} Service\\"', 2),
        # The printer driver is signed under the upstream name, so it is not included.
        (win, 'let install_printer = options.contains("printer") && is_win_10_or_greater();',
         'let install_printer = false;', 1),
        (installp, "              Option(printer, label: 'Install {$appName} Printer'),\n", '', 1),
        (installp, 'https://rustdesk.com/privacy.html',
         'https://www.gnu.org/licenses/agpl-3.0.html', 2),

        # --- About page: keep the copyright and licence, say that this is a modified build
        (settingp,
         "              InkWell(\n                  onTap: () {\n"
         "                    launchUrlString('https://rustdesk.com/privacy.html');\n"
         "                  },\n                  child: Text(\n"
         "                    translate('Privacy Statement'),\n"
         "                    style: linkStyle,\n"
         "                  ).marginSymmetric(vertical: 4.0)),\n", '', 1),
        (settingp, '(color: Color(0xFF2c8cff))', '(color: Color(0xFFa80c0c))', 1),
        (settingp,
         "                          Text(\n                            translate('Slogan_tip'),\n"
         "                            style: TextStyle(\n"
         "                                fontWeight: FontWeight.w800,\n"
         "                                color: Colors.white),\n                          )\n",
         "                          const Text(\n"
         f"                            'Modified by {MAKER}, December 2026. Free software under the GNU AGPL v3, without warranty.',\n"
         "                            style: TextStyle(color: Colors.white),\n"
         "                          ).marginOnly(top: 8),\n"
         "                          InkWell(\n"
         f"                            onTap: () => launchUrlString('{SOURCE}'),\n"
         "                            child: const Text(\n"
         "                              'Source code and licence',\n"
         "                              style: TextStyle(\n"
         "                                  color: Colors.white,\n"
         "                                  decoration: TextDecoration.underline,\n"
         "                                  decorationColor: Colors.white),\n"
         "                            ),\n"
         "                          ).marginOnly(top: 8),\n", 1),

        # --- a help link that opened the upstream project's web site
        (toolbar, "import 'package:url_launcher/url_launcher.dart';\n", '', 1),
        (toolbar,
         "const String kWaylandKeyboardIssueUrl =\n"
         "    'https://github.com/rustdesk/rustdesk/issues/14586';\n", '', 1),
        (toolbar,
         "Future<bool> openWaylandKeyboardIssueUrl() {\n  return launchUrl(\n"
         "    Uri.parse(kWaylandKeyboardIssueUrl),\n"
         "    mode: LaunchMode.externalApplication,\n  );\n}\n\n", '', 1),
        (toolbar, WHY_LINK, '', 1),

        # --- no update checks against the upstream project
        (settingp,
         "    final showAutoUpdate = (isWindows && bind.mainIsInstalled()) ||\n"
         "    (isMacOS && bind.mainIsInstalled() && bind.mainIsInstalledDaemon(prompt: false) && !bind.isCustomClient());",
         '    const showAutoUpdate = false;', 1),
        (common, 'url.host_str() != Some("github.com")',
         'url.host_str() != Some("downloads.sonidesktop.com")', 1),
        (artifact, '"https://github.com/rustdesk/rustdesk/releases/download/{release_id}/"',
         f'"{DOWNLOADS}/rustdesk/rustdesk/releases/download/{{release_id}}/"', 1),
        (artifact, '!url.starts_with("https://github.com/")', f'!url.starts_with("{DOWNLOADS}/")', 1),
        (artifact, 'parsed.host_str() != Some("github.com")',
         'parsed.host_str() != Some("downloads.sonidesktop.com")', 1),
        ('flutter/lib/desktop/pages/desktop_home_page.dart',
         'https://github.com/rustdesk/rustdesk/releases/tag/${bind.mainGetNewVersion()}', SITE, 1),
        ('libs/hbb_common/src/lib.rs', 'https://api.rustdesk.com/version/latest', API + '/version/latest', 1),

        # --- servers
        (common, '"https://admin.rustdesk.com".to_owned()', f'"{cfg["api"]}".to_owned()', 1),
        (common, '    host == "rustdesk.com" || host.ends_with(".rustdesk.com")\n',
         '    // This build has no public server.\n    let _ = host;\n    false\n', 1),
        (conf, '&["rs-ny.rustdesk.com"]', f'&["{cfg["id"]}"]', 1),
        (conf, 'pub const RS_PUB_KEY: &str = "OeVuKk5nlHiXp+APNn0Y3pC1Iwpwn44JGqrQCsWqmBw=";',
         f'pub const RS_PUB_KEY: &str = "{cfg["key"]}";', 1),
        (conf, 'pub static ref OVERWRITE_SETTINGS: RwLock<HashMap<String, String>> = Default::default();',
         'pub static ref OVERWRITE_SETTINGS: RwLock<HashMap<String, String>> = '
         f'RwLock::new(HashMap::from([{settings}\n    ]));', 1),
        (conf, 'pub static ref BUILTIN_SETTINGS: RwLock<HashMap<String, String>> = Default::default();',
         'pub static ref BUILTIN_SETTINGS: RwLock<HashMap<String, String>> = '
         f'RwLock::new(HashMap::from([{builtin}\n    ]));', 1),
    ]


# ---------------------------------------------------------------- general rename

SITE_LINK = re.compile(r'https?://(?:www\.)?rustdesk\.com[^\s"\'`<>)\]\\]*')
KEEP = re.compile(r'https?://[^\s"\'`<>)\]]*rustdesk[^\s"\'`<>)\]]*|rustdesk-org', re.I)
GIT_LINE = re.compile(r'(?:^|[\s{,])(?:git|branch|rev|source|ref|resolved-ref|url)\s*[=:]')
LOCKS = ('Cargo.toml', 'Cargo.lock', 'pubspec.yaml', 'pubspec.lock')
RULES = [
    (re.compile(r'com\.carriez'), 'com.soniinteriors'),
    (re.compile(r'RustDesk(?= [A-Za-z(])'), NAME),
    (re.compile(r'(?<=[a-z] )RustDesk(?!\.(?:app|exe|dmg|msi)\b)(?=["\'.,;:)!?\s]|$)'), NAME),
    (re.compile(r'RustDesk'), CODE),
    (re.compile(r'Rustdesk'), 'Sonidesktop'),
    (re.compile(r'rustDesk'), 'soniDesktop'),
    (re.compile(r'rustdesk'), 'sonidesktop'),
    (re.compile(r'RUSTDESK'), 'SONIDESKTOP'),
]
LANG_RULES = [
    (re.compile(r'RustDesk|Rustdesk'), NAME),
    (re.compile(r'rustdesk'), 'sonidesktop'),
    (re.compile(r'RUSTDESK'), 'SONIDESKTOP'),
]


def rename_line(line, name, lang):
    if 'rustdesk' not in line.lower() and 'com.carriez' not in line:
        return line
    if name in LOCKS and GIT_LINE.search(line):
        return line
    line = SITE_LINK.sub(SITE, line)
    kept = []

    def hold(m):
        kept.append(m.group())
        return f'\x00{len(kept) - 1}\x00'

    line = KEEP.sub(hold, line)
    for pat, new in (LANG_RULES if lang else RULES):
        line = pat.sub(new, line)
    return re.sub('\x00(\\d+)\x00', lambda m: kept[int(m.group(1))], line)


def resort_lock(text):
    """Keep Cargo.lock in the order cargo expects, or `--locked` refuses it."""
    head, *blocks = re.split(r'(?m)^(?=\[\[package\]\]$)', text)
    tail = ''
    if blocks:
        m = re.search(r'(?m)^\[(?!\[package\]\])', blocks[-1])
        if m:
            tail = blocks[-1][m.start():]
            blocks[-1] = blocks[-1][:m.start()]
        blocks = [b.rstrip('\n') for b in blocks]
    own = [b for b in blocks if re.search(r'(?m)^name = "sonidesktop', b)]
    rest = [b for b in blocks if b not in own]

    def key(b):
        return re.search(r'(?m)^name = "([^"]+)"', b).group(1)

    for b in own:
        pos = next((i for i, o in enumerate(rest) if key(o) > key(b)), len(rest))
        rest.insert(pos, b)
    return head + '\n\n'.join(rest) + '\n' + ('\n' + tail if tail else '')


def main():
    root = os.path.abspath(sys.argv[1])
    cfg = {
        'id': env('SONI_ID_SERVER'),
        'relay': env('SONI_RELAY_SERVER'),
        'api': env('SONI_API_SERVER'),
        'key': env('SONI_SERVER_KEY'),
    }
    cfg['overwrite'] = [
        ('custom-rendezvous-server', cfg['id']),
        ('relay-server', cfg['relay']),
        ('api-server', cfg['api']),
        ('key', cfg['key']),
        ('allow-auto-update', 'N'),
        ('enable-check-update', 'N'),
    ]
    cfg['builtin'] = [('hide-powered-by-me', 'Y'), ('hide-remote-printer-settings', 'Y')]

    if 'RwLock::new("RustDesk".to_owned())' not in read(
            os.path.join(root, 'libs/hbb_common/src/config.rs')).decode():
        sys.exit('This is not a clean upstream checkout.')

    problems = []
    for name, old, new, count in specials(cfg):
        path = os.path.join(root, name)
        text = read(path).decode('utf-8')
        found = text.count(old)
        if found != count:
            problems.append(f'{name}: found {found}, expected {count}: {old[:90]!r}')
            continue
        write(path, text.replace(old, new).encode('utf-8'))
    if problems:
        sys.exit('Patch points changed:\n' + '\n'.join(problems))

    changed = 0
    renamed = []
    for base in ('', 'libs/hbb_common/'):
        for f in tracked(os.path.join(root, base)):
            rel = base + f
            path = os.path.join(root, rel)
            if rel.startswith(SKIP) or SKIP_NAME.match(os.path.basename(rel)) or not os.path.isfile(path):
                continue
            data = read(path)
            if b'\0' not in data[:8000]:
                try:
                    text = data.decode('utf-8')
                except UnicodeDecodeError:
                    if b'rustdesk' in data.lower():
                        sys.exit(f'{rel} is not UTF-8')
                    text = None
                if text is not None:
                    lang = rel.startswith('src/lang/')
                    name = os.path.basename(rel)
                    new = '\n'.join(rename_line(l, name, lang) for l in text.split('\n'))
                    if name == 'Cargo.lock' and new != text:
                        new = resort_lock(new)
                    if new != text:
                        write(path, new.encode('utf-8'))
                        changed += 1
            leaf = os.path.basename(rel)
            if 'rustdesk' in leaf.lower():
                new_leaf = leaf.replace('rustdesk', 'sonidesktop').replace('RustDesk', CODE)
                os.rename(path, os.path.join(os.path.dirname(path), new_leaf))
                renamed.append(rel)

    write(os.path.join(root, 'NOTICE.txt'), NOTICE.encode())

    icons = os.path.join(HERE, 'icons')
    copied = 0
    for folder, _, names in os.walk(icons):
        for n in names:
            src = os.path.join(folder, n)
            rel = os.path.relpath(src, icons)
            dest = os.path.join(root, rel)
            if not os.path.isfile(dest):
                sys.exit(f'icon target does not exist: {rel}')
            shutil.copyfile(src, dest)
            copied += 1
    print(f'files changed: {changed}, renamed: {len(renamed)}, icons: {copied}')
    for r in renamed:
        print('  renamed', r)


if __name__ == '__main__':
    main()

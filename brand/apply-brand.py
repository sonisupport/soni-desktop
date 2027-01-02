#!/usr/bin/env python3
"""Turn a clean checkout of the upstream 1.5.5 source into the Soni Desktop source.

Usage: apply-brand.py <source folder>
       apply-brand.py --text <folder>     only the names in the text files

Run it once, on a clean checkout with submodules, before the bridge generation.
The name of the base program is in ci/versions.env and nowhere else. In this
script it is written as OldName, oldname and so on.
Server settings come from the environment, so that they are not in this script:
  SONI_ID_SERVER, SONI_RELAY_SERVER, SONI_API_SERVER, SONI_SERVER_KEY
SONI_BUILD, when it is set, is the build number for a test. See build_number.
The script stops when a patch point is not exactly as expected.
"""
import hashlib
import importlib.util
import os
import re
import shutil
import subprocess
import sys
import time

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
Modified by {MAKER}, since December 2026: name, icons, server settings and links,
a live connection light, one list with all permissions, PowerShell buttons and
typing without doubled letters there, clear messages instead of Windows error
boxes, a troubleshooter, no window on the other computer when somebody
connects to it, an access code with which the administrators, and the people
they allow, can connect, updates that a Windows computer gets by itself from
the control panel, a link for somebody who forgot the password, recordings of
visits when the control panel asks for them, printing on the printer next to
you, the health of a computer for the administrators, a button to ask for help,
letting a coworker in with one click, drawing on the other screen, a restart in
safe mode for administrators, and a search for other remote access tools on a
computer, which the administrators can turn off. The phone apps have pages of
their own, lock themselves, and cannot be opened from another computer.

It is distributed under the GNU Affero General Public License, version 3,
in the hope that it will be useful, but WITHOUT ANY WARRANTY.
The licence text follows or is in the file LICENCE next to this one.
Complete source code: {SOURCE}

'''

# Parts of the base program that Soni Desktop does not build or need.
UNUSED = (
    'docs', 'flatpak', 'appimage', 'fastlane', 'README.md', 'AGENTS.md', 'GEMINI.md', '.gitmodules',
    '.github/FUNDING.yml', '.github/ISSUE_TEMPLATE', '.github/actions', '.github/pull_request_template.md',
    '.github/requirements', '.github/scripts', '.github/workflows',
    'res/msi', 'res/fdroid', 'res/bump.sh',
    'flutter/build_android.sh', 'flutter/build_fdroid.sh', 'flutter/build_ios.sh', 'flutter/ios_x64.sh',
    'flutter/ndk_arm.sh', 'flutter/ndk_x86.sh',
)
# Not changed: library patches with the name of their author, version patches
# with download addresses, and licence files.
SKIP = re.compile(r'^res/vcpkg|^\.github/patches/.*\.diff$|(^|/)(LICEN[CS]E|COPYING)[^/]*$')

HERE = os.path.dirname(os.path.abspath(__file__))


def env(name):
    value = os.environ.get(name, '').strip()
    versions = os.path.join(HERE, '..', 'ci', 'versions.env')
    if not value and os.path.isfile(versions):
        with open(versions, encoding='utf-8') as f:
            value = dict(l.strip().split('=', 1) for l in f if '=' in l and l[0] != '#').get(name, '')
    if not value or '"' in value or '\\' in value:
        sys.exit(f'{name} is missing or not usable')
    return value


OLD = env('UPSTREAM_NAME')
FORMS = (('OldName', OLD), ('oldname', OLD.lower()), ('OLDNAME', OLD.upper()),
         ('Oldname', OLD.capitalize()), ('oldName', OLD[0].lower() + OLD[1:]))


def orig(text):
    """Put in the name of the base program."""
    for word, name in FORMS:
        text = text.replace(word, name)
    return text


def build_number():
    """The time of the last change to this recipe, in UTC: 202612281630.
    An installed app takes an update only when the number of that is higher."""
    number = os.environ.get('SONI_BUILD', '').strip()
    if not number:
        out = subprocess.run(['git', '-c', 'safe.directory=*', '-C', HERE, 'log', '-1', '--format=%ct'],
                             capture_output=True, check=True)
        number = time.strftime('%Y%m%d%H%M', time.gmtime(int(out.stdout)))
    if not re.fullmatch(r'20\d{10}', number):
        sys.exit('The build number is not usable: ' + number)
    return number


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


def own(name):
    """One of the lists in this folder. This script runs without a search path for modules."""
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, f'{name}.py'))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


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
    tag, version = env('UPSTREAM_TAG'), env('SONI_VERSION')
    return [
        # --- our own version number
        ('Cargo.toml', f'version = "{tag}"', f'version = "{version}"', 1),
        ('libs/portable/Cargo.toml', f'version = "{tag}"', f'version = "{version}"', 1),
        ('Cargo.lock', f'version = "{tag}"', f'version = "{version}"', 2),
        ('flutter/pubspec.yaml', f'version: {tag}+', f'version: {version}+', 1),

        # --- what the app calls itself on screen
        (common, '#[inline]\npub fn is_oldname() -> bool {',
         '/// The name that people see. `get_app_name()` is for files, folders and services.\n'
         '#[inline]\npub fn get_display_name() -> String {\n    "' + NAME + '".to_owned()\n}\n\n'
         '#[inline]\npub fn is_oldname() -> bool {', 1),
        (common, 'pub fn is_custom_client() -> bool {\n    get_app_name() != "OldName"\n}',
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
        ('src/auth_2fa.rs', 'const ISSUER: &str = "OldName";',
         f'const ISSUER: &str = "{NAME}";', 1),
        ('libs/base/src/platform/mod.rs', '            "OldName",\n',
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
         '                              "OldName",\n', f'                              "{NAME}",\n', 1),
        ('flutter/lib/web/bridge.dart',
         '    // is_custom_client() checks if app name is not "OldName"\n'
         '    return mainGetAppNameSync(hint: hint) != "OldName";', '    return true;', 1),
        ('flutter/linux/my_application.cc', '(header_bar, "oldname")', f'(header_bar, "{NAME}")', 1),
        ('flutter/linux/my_application.cc', '(window, "oldname")', f'(window, "{NAME}")', 1),
        ('flutter/linux/CMakeLists.txt', 'com.carriez.flutter_hbb', 'com.soniinteriors.sonidesktop', 1),
        ('flutter/macos/Runner/Configs/AppInfo.xcconfig', 'com.carriez.flutterHbb',
         'com.soniinteriors.sonidesktop', 1),
        ('flutter/macos/Runner/Info.plist', '\t<key>CFBundleName</key>\n',
         f'\t<key>CFBundleDisplayName</key>\n\t<string>{NAME}</string>\n\t<key>CFBundleName</key>\n', 1),
        ('flutter/windows/runner/main.cpp', 'app_name = L"OldName";', f'app_name = L"{NAME}";', 1),
        ('flutter/windows/runner/Runner.rc', '"CompanyName", "Purslane Tech Pte. Ltd."',
         f'"CompanyName", "{MAKER}"', 1),
        ('flutter/windows/runner/Runner.rc', '"FileDescription", "OldName Remote Desktop"',
         f'"FileDescription", "{NAME}"', 1),
        ('flutter/windows/runner/Runner.rc', '"ProductName", "OldName"',
         f'"ProductName", "{NAME}"', 1),
        ('flutter/windows/runner/Runner.rc', 'All rights reserved."',
         f'All rights reserved. Modified by {MAKER}, 2026."', 1),
        ('Cargo.toml', 'authors = ["oldname <info@oldname.com>"]',
         f'authors = ["Purslane Tech Pte. Ltd.", "{MAKER}"]', 1),
        ('Cargo.toml', '"OldName Remote Desktop"', f'"{NAME}"', 2),
        ('Cargo.toml', 'ProductName = "OldName"', f'ProductName = "{NAME}"', 1),
        ('Cargo.toml', 'All rights reserved."', f'All rights reserved. Modified by {MAKER}, 2026."', 1),
        ('libs/portable/Cargo.toml', '"OldName Remote Desktop"', f'"{NAME}"', 2),
        # Without its maker, the installer counts as a program of nobody.
        ('libs/portable/Cargo.toml', 'ProductName = "OldName"',
         f'CompanyName = "{MAKER}"\nProductName = "{NAME}"', 1),
        ('libs/portable/Cargo.toml', 'All rights reserved."',
         f'All rights reserved. Modified by {MAKER}, 2026."', 1),
        # The installer finds its files by this name. It has 8 letters upstream and more here.
        ('libs/portable/src/bin_reader.rs', 'const IDENTIFIER_LENGTH: usize = 8;',
         'const IDENTIFIER_LENGTH: usize = IDENTIFIER.len();', 1),
        ('res/oldname.desktop', 'Name=OldName\n', f'Name={NAME}\n', 1),
        ('res/oldname-link.desktop', 'Name=OldName\n', f'Name={NAME}\n', 1),
        ('res/oldname.service', 'Description=OldName\n', f'Description={NAME}\n', 1),
        ('build.py', 'Maintainer: oldname <info@oldname.com>', f'Maintainer: {MAKER}', 1),
        ('build.py', 'Conflicts: oldname-unattended-wayland\nReplaces: oldname-unattended-wayland\n', '', 1),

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
        (installp, 'https://oldname.com/privacy.html',
         'https://www.gnu.org/licenses/agpl-3.0.html', 2),

        # --- About page: keep the copyright and licence, say that this is a modified build
        (settingp,
         "              InkWell(\n                  onTap: () {\n"
         "                    launchUrlString('https://oldname.com/privacy.html');\n"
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
         "    'https://github.com/oldname/oldname/issues/14586';\n", '', 1),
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
        (artifact, '"https://github.com/oldname/oldname/releases/download/{release_id}/"',
         f'"{DOWNLOADS}/oldname/oldname/releases/download/{{release_id}}/"', 1),
        (artifact, '!url.starts_with("https://github.com/")', f'!url.starts_with("{DOWNLOADS}/")', 1),
        (artifact, 'parsed.host_str() != Some("github.com")',
         'parsed.host_str() != Some("downloads.sonidesktop.com")', 1),
        ('flutter/lib/desktop/pages/desktop_home_page.dart',
         'https://github.com/oldname/oldname/releases/tag/${bind.mainGetNewVersion()}', SITE, 1),
        ('libs/hbb_common/src/lib.rs', 'https://api.oldname.com/version/latest', API + '/version/latest', 1),

        # --- servers
        (common, '"https://admin.oldname.com".to_owned()', f'"{cfg["api"]}".to_owned()', 1),
        (common, '    host == "oldname.com" || host.ends_with(".oldname.com")\n',
         '    // This build has no public server.\n    let _ = host;\n    false\n', 1),
        (common,
         '        assert!(is_public("oldname.com/"));\n'
         '        assert!(is_public("oldname.com:21117"));\n'
         '        assert!(is_public("api.oldname.com:21117"));\n',
         '        assert!(!is_public("oldname.com/"));\n'
         '        assert!(!is_public("oldname.com:21117"));\n'
         '        assert!(!is_public("api.oldname.com:21117"));\n', 1),
        (common,
         '        assert!(!should_use_tcp_proxy_for_api_url(\n'
         '            "https://admin.oldname.com/api/login",\n'
         '            "https://admin.oldname.com"\n        ));\n', '', 1),
        (conf, '&["rs-ny.oldname.com"]', f'&["{cfg["id"]}"]', 1),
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

SITE_LINK = re.compile(orig(r'https?://(?:www\.)?oldname\.com[^\s"\'`<>)\]\\]*'))
RELEASE = re.compile(orig(r'(https?://(?:\w+@)?)github\.com(?=(?::\d+)?/(?:oldname|other)/(?:oldname|other|project)/releases)'))
LINK = re.compile(orig(r'https?://(?:www\.)?(?:github|reddit)\.com/[^\s"\'`<>)\]]*oldname[^\s"\'`<>)\]]*'), re.I)
MARKED = re.compile(r'\[([^\]]+)\]\((' + LINK.pattern + r')\)', re.I)
SHORT = re.compile(orig(r'(?:oldname(?:-org)?/)?(oldname[\w-]*|hbb_common)#(\d+)'), re.I)
FORK = re.compile(orig(r'\boldname-org\b'))
# Test names: the old name in two parts, or with a letter that is not plain.
PARTED = re.compile(f'(?<![a-z])({OLD[0]})([{OLD[1]}\u00fc])({OLD[2:4]})([ ._]?)({OLD[4:]})', re.I)
GIT_LINE = re.compile(r'(?:^|[\s{,])(?:git|branch|rev|source|ref|resolved-ref|url)\s*[=:]')
LOCKS = ('Cargo.toml', 'Cargo.lock', 'pubspec.yaml', 'pubspec.lock')
RULES = [(re.compile(orig(pat)), new) for pat, new in (
    (r'com\.carriez\.flutter_?[hH]bb\b', 'com.soniinteriors.sonidesktop'),
    (r'com\.carriez', 'com.soniinteriors'),
    (r'OldName(?= [A-Za-z(])', NAME),
    (r'(?<=[a-z] )OldName(?!\.(?:app|exe|dmg|msi)\b)(?=["\'.,;:)!?\s]|$)', NAME),
    (r'OldName', CODE),
    (r'Oldname', 'Sonidesktop'),
    (r'oldName', 'soniDesktop'),
    (r'oldname', 'sonidesktop'),
    (r'OLDNAME', 'SONIDESKTOP'),
)]
LANG_RULES = [(re.compile(orig(pat)), new) for pat, new in (
    (r'OldName|Oldname', NAME),
    (r'oldname', 'sonidesktop'),
    (r'OLDNAME', 'SONIDESKTOP'),
)]


def base(repo):
    """'the base program' or one of its other projects, in words."""
    part = re.sub(orig(r'^oldname[-_]?'), '', repo, flags=re.I)
    return 'upstream ' + part if part else 'upstream'


def in_words(m):
    """A link to the base program's pages, written as words."""
    url = m.group().rstrip('.,;:')
    tail = m.group()[len(url):]
    url, _, mark = url.partition('#')
    path = url.split('/')[3:]
    if 'reddit.com' in url:
        return f'upstream forum post {path[3]}{tail}'
    who, rest = base(path[1]), path[2:]
    if not rest:
        text = f'{who} project'
    elif rest[0] in ('issues', 'pull', 'discussions'):
        kind = {'issues': 'issue', 'pull': 'pull request', 'discussions': 'discussion'}[rest[0]]
        text = f'{who} {kind} {rest[1]}'
        if mark:
            text += ', comment ' + mark.rsplit('-', 1)[-1]
    elif rest[0] == 'blob':
        text = f'{who} ' + '/'.join(rest[2:]) + (f'#{mark}' if mark else '') + f' at {rest[1][:10]}'
    elif rest[0] == 'commit':
        text = f'{who} commit {rest[1][:10]}'
    elif rest[0] == 'wiki':
        text = f'{who} wiki ' + '/'.join(rest[1:]) + (f'#{mark}' if mark else '')
    else:
        sys.exit(f'no words for this link: {m.group()}')
    return text + tail


def parted(m):
    if m.group(4) or m.group(2) == '\u00fc':
        word = 'S\u00f6ni' if m.group(2) == '\u00fc' else 'Soni'
        return (word if m.group(1).isupper() else word.lower()) + m.group(4) + m.group(5)
    return m.group()


def rename_line(line, name, lang):
    line = PARTED.sub(parted, line)
    if OLD.lower() not in line.lower() and 'com.carriez' not in line:
        return line
    # Download addresses of building blocks. The build needs them as they are.
    if name in LOCKS and GIT_LINE.search(line.split('#')[0]):
        return line
    if name == 'build.py' and line.startswith('LIBDRMTAP_REPO_PINNED = '):
        return line
    line = SITE_LINK.sub(SITE, line)
    line = RELEASE.sub(lambda m: m.group(1) + DOWNLOADS.split('//')[1], line)
    line = MARKED.sub(lambda m: f'{m.group(1)} ({LINK.sub(in_words, m.group(2))})', line)
    line = LINK.sub(in_words, line)
    line = SHORT.sub(lambda m: f'{base(m.group(1))} #{m.group(2)}', line)
    line = FORK.sub('upstream', line)
    for pat, new in (LANG_RULES if lang else RULES):
        line = pat.sub(new, line)
    return line


def rename_text(path, rel):
    """True when the file has changed."""
    data = read(path)
    if b'\0' in data[:8000]:
        return False
    try:
        text = data.decode('utf-8')
    except UnicodeDecodeError:
        if OLD.lower().encode() in data.lower():
            sys.exit(f'{rel} is not UTF-8')
        return False
    name = os.path.basename(rel)
    new = '\n'.join(rename_line(l, name, rel.startswith('src/lang/')) for l in text.split('\n'))
    if name == 'Cargo.lock' and new != text:
        new = resort_lock(new)
    if new == text:
        return False
    write(path, new.encode('utf-8'))
    return True


def rename_file(path):
    leaf = os.path.basename(path)
    if OLD.lower() not in leaf.lower():
        return False
    leaf = leaf.replace(OLD.lower(), 'sonidesktop').replace(OLD, CODE)
    os.rename(path, os.path.join(os.path.dirname(path), leaf))
    return True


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
    if sys.argv[1] == '--text':
        root = os.path.abspath(sys.argv[2])
        changed = 0
        for folder, _, names in os.walk(root):
            for n in names:
                path = os.path.join(folder, n)
                rel = os.path.relpath(path, root).replace(os.sep, '/')
                if not SKIP.search(rel) and not os.path.islink(path):
                    changed += rename_text(path, rel)
                    rename_file(path)
        print(f'files changed: {changed}')
        return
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

    if orig('RwLock::new("OldName".to_owned())') not in read(
            os.path.join(root, 'libs/hbb_common/src/config.rs')).decode():
        sys.exit('This is not a clean upstream checkout.')

    phone = own('phone')
    problems = []
    for name, sum256 in {**phone.INSTEAD, **own('changes').INSTEAD}.items():
        if hashlib.sha256(read(os.path.join(root, name))).hexdigest() != sum256:
            problems.append(f'{name}: the base program changed it, compare it with brand/instead')
    for name, old, new, count in specials(cfg) + own('changes').changes(NAME) + phone.changes(NAME):
        name, old, new = orig(name), orig(old), orig(new)
        path = os.path.join(root, name)
        text = read(path).decode('utf-8')
        found = text.count(old)
        if found != count:
            problems.append(f'{name}: found {found}, expected {count}: {old[:90]!r}')
            continue
        write(path, text.replace(old, new).encode('utf-8'))
    for name, first, last, new in phone.CUTS:
        name, first, last, new = orig(name), orig(first), orig(last), orig(new)
        path = os.path.join(root, name)
        text = read(path).decode('utf-8')
        start = text.find(first)
        end = text.find(last, start + len(first)) if last else len(text)
        if text.count(first) != 1 or end < 0:
            problems.append(f'{name}: no single part from {first[:60]!r} to {last[:60]!r}')
            continue
        write(path, (text[:start] + new + text[end:]).encode('utf-8'))
    if problems:
        sys.exit('Patch points changed:\n' + '\n'.join(problems))

    for part in UNUSED + phone.REMOVED:
        path = os.path.join(root, *part.split('/'))
        if os.path.isdir(path):
            shutil.rmtree(path)
        else:
            os.remove(path)

    changed = 0
    renamed = []
    for start in ('', 'libs/hbb_common/'):
        for f in tracked(os.path.join(root, start)):
            rel = start + f
            path = os.path.join(root, rel)
            if SKIP.search(rel) or not os.path.isfile(path) or os.path.islink(path):
                continue
            changed += rename_text(path, rel)
            if rename_file(path):
                renamed.append(rel)

    for old, new in phone.MOVES:
        dest = os.path.join(root, new)
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        os.rename(os.path.join(root, old), dest)
        os.removedirs(os.path.dirname(os.path.join(root, old)))

    write(os.path.join(root, 'NOTICE.txt'), NOTICE.encode())

    # Icons and own versions replace a file. The files in extra are new.
    copied = {'icons': 0, 'instead': 0, 'extra': 0}
    for part in copied:
        start = os.path.join(HERE, part)
        for folder, _, names in os.walk(start):
            for n in names:
                src = os.path.join(folder, n)
                rel = os.path.relpath(src, start)
                dest = os.path.join(root, rel)
                if os.path.isfile(dest) != (part != 'extra'):
                    sys.exit(f'{part}: the target is not as expected: {rel}')
                os.makedirs(os.path.dirname(dest), exist_ok=True)
                shutil.copyfile(src, dest)
                copied[part] += 1
    path = os.path.join(root, 'src/updater/soni.rs')
    text = read(path).decode('utf-8')
    if text.count('const BUILD: u64 = 0;') != 1:
        sys.exit('No place for the build number.')
    number = build_number()
    write(path, text.replace('const BUILD: u64 = 0;', f'const BUILD: u64 = {number};').encode('utf-8'))

    print(f'files changed: {changed}, renamed: {len(renamed)}, icons: {copied["icons"]}, own versions: {copied["instead"]}, '
          f'new files: {copied["extra"]}, '
          f'build number: {number}')
    for r in renamed:
        print('  renamed', r)


if __name__ == '__main__':
    main()

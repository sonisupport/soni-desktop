"""What Soni Desktop does differently from the base program.

apply-brand.py puts these changes in before the general rename, so they are
written with the names of the base program (OldName, oldname). Whole new files
are in the folder extra. Each entry: file, old text, new text, how often.

1. A live connection light in the corner of the window.
2. All permissions are asked at the first start.
3. PowerShell is easy to find and has its own name.
4. A clear message instead of Windows error boxes, and a troubleshooter.
5. No window opens on the other computer when somebody connects to it.
6. An access code for the panel, next to the passwords of the computer.
7. Windows computers update themselves from the panel.
8. A link for somebody who forgot the password.
9. Visits are recorded when the panel says so.
10. What is printed on the other computer comes out of a printer next to you.
11. Administrators see how a computer is doing, and a computer wakes another one.
12. A person asks for help, or lets a coworker in.
13. The visitor draws on the screen of the other computer.
"""
WORDS = "import 'package:flutter_hbb/common/widgets/soni_words.dart';\n"
LIVE = "import 'package:flutter_hbb/desktop/widgets/soni_live.dart';\n"
PERMISSIONS = "import 'package:flutter_hbb/desktop/widgets/soni_permissions.dart';\n"
NEW_SHELL = "import 'package:flutter_hbb/common/widgets/soni_new_shell.dart';\n"
DOT = "import 'package:flutter_hbb/common/widgets/soni_dot.dart';\n"
ONLY_HERE = "import 'package:flutter_hbb/common/widgets/soni_only_here.dart';\n"
FORGOT = "import 'package:flutter_hbb/common/widgets/soni_forgot.dart';\n"
HELP = "import 'package:flutter_hbb/desktop/widgets/soni_help.dart';\n"
HELP_LINK = "import 'package:flutter_hbb/common/widgets/soni_help_link.dart';\n"
DRAW = "import 'package:flutter_hbb/common/widgets/soni_draw.dart';\n"
WINDOWS = "import 'package:flutter_hbb/common/widgets/soni_windows.dart';\n"
PRINTING_NEXT_TO_YOU = "import 'package:flutter_hbb/desktop/widgets/soni_printing.dart';\n"
CONSTS = "import 'package:flutter_hbb/consts.dart';\n"
NAMES = "import 'package:flutter_hbb/common/widgets/soni_name.dart';\n"

# Files of the base program with a version of our own in the folder instead: the check sum of the
# base file that ours was made from.
INSTEAD = {
    'src/whiteboard/windows.rs': 'd7354f564e1521c557afc6d78d6b368bf4ae3dda54876d7850d9e954ccbb5060',
}

# The parts of Windows that the modules for printing, waking and remote access tools use.
WINDOWS_PARTS = (
    'Data_Pdf', 'Foundation', 'Storage_Streams', 'Win32_Graphics_Direct2D_Common',
    'Win32_Graphics_Direct3D', 'Win32_Graphics_Direct3D11', 'Win32_Graphics_Dxgi_Common',
    'Win32_Graphics_Gdi', 'Win32_Graphics_Imaging', 'Win32_Graphics_Printing',
    'Win32_Graphics_Printing_PrintTicket', 'Win32_NetworkManagement_IpHelper',
    'Win32_Security_Cryptography', 'Win32_Security_Cryptography_Catalog',
    'Win32_Security_WinTrust', 'Win32_Storage_Xps', 'Win32_Storage_Xps_Printing',
    'Win32_System_Com_StructuredStorage', 'Win32_System_Ioctl', 'Win32_System_Ole',
    'Win32_System_Power', 'Win32_System_RemoteDesktop', 'Win32_System_Services',
    'Win32_System_Variant', 'Win32_System_WinRT_Pdf',
)

# What a message of the base program says in plain words. The program itself
# keeps using the old text, only the person sees the new one.
PLAIN_WORDS = [
    ('Connection Error', 'No connection'),
    ('Failed to get user token.',
     'Nobody is signed in on that computer, so PowerShell cannot open there yet. Press Connect, '
     'sign in to that computer, then open PowerShell again.'),
    ('Supported only in the installed version.',
     'Soni Desktop is only opened on that computer, not installed. Install it there, then try again.'),
    ('No permission of terminal',
     'PowerShell is switched off on that computer. On that computer open Settings, Security and '
     'switch on: Enable PowerShell / Terminal.'),
    ('Reset by the peer', 'The other computer closed the connection.'),
    ('Closed manually by the peer', 'Someone at the other computer ended the connection.'),
    ('Remote desktop is offline',
     'That computer is not connected. It is switched off, asleep or without internet.'),
    ('ID does not exist', 'No computer has this ID. Check the number.'),
    ('Key mismatch',
     'The Soni Desktop on this computer does not fit the server any more. Install the newest '
     'Soni Desktop on this computer.'),
    ('Failed to connect to rendezvous server',
     'The Soni Desktop server does not answer. Check the internet connection of this computer.'),
    ('Failed to connect via rendezvous server',
     'The Soni Desktop server does not answer. Check the internet connection of this computer.'),
    ('Failed to make direct connection to remote desktop',
     'The other computer did not answer. Try again in a minute.'),
    ('Timeout', 'The other computer did not answer in time.'),
    ('Too many wrong attempts',
     'Too many wrong passwords. Restart Soni Desktop on the other computer, then try again.'),
    ('Please try 1 minute later', 'Too many tries. Wait one minute, then try again.'),
    ('Failed to connect to relay server',
     'The Soni Desktop server does not pass the connection on. Check the internet connection of '
     'both computers, then try again.'),
    ('relay_hint_tip',
     'If this happens again, press Connect via relay. The connection then goes through the '
     'Soni Desktop server.'),
    ('No permission of file transfer',
     'File transfer is switched off on that computer. On that computer open Settings, Security '
     'and switch it on.'),
    ('No permission of viewing camera',
     'The camera is switched off for visitors on that computer. On that computer open Settings, '
     'Security and switch on: Enable camera.'),
    ('No permission of IP tunneling',
     'Tunnels are switched off on that computer. On that computer open Settings, Security and '
     'switch on: Enable TCP tunneling.'),
    ('Your ip is blocked by the peer',
     'That computer does not accept connections from the internet address of this computer.'),
    ('Your ID is blocked by the peer', 'That computer does not accept connections from this computer.'),
    ('Connection not allowed', 'That computer does not allow this connection.'),
    ('No displays', 'That computer has no screen switched on. Wake it up, then try again.'),
    ('No active console user logged on, please connect and logon first.',
     'Nobody is signed in on that computer, so PowerShell cannot open there yet. Press Connect, '
     'sign in to that computer, then open PowerShell again.'),
    ('Terminal service user mismatch detected.',
     'Somebody else is signed in on that computer now. Close this window and open PowerShell again.'),
    # The panel does both of these also at the end of somebody's working hours.
    ('Closed manually by web console',
     'An administrator ended the connection, or your working hours are over.'),
    ('This device is set to incoming only. It can be controlled but cannot start sessions.',
     'This computer may not start connections right now. Your working hours may be over. If not, '
     'ask an administrator.'),
    ('The main window is not open',
     'That computer only takes connections while its Soni Desktop window is open.'),
    ('Someone turns on privacy mode, exit',
     'Somebody switched on privacy mode at that computer, so the connection ended.'),
    ('Failed to get current session id.',
     'That computer could not open PowerShell. Restart it, then try again.'),
]
# The cards on a Mac that asked for one permission at a time.
MAC_CARDS = """      final isOutgoingOnly = bind.isOutgoingOnly();
      if (!(isOutgoingOnly || bind.mainIsCanScreenRecording(prompt: false))) {
        return buildInstallCard("Permissions", "config_screen", "Configure",
            () async {
          bind.mainIsCanScreenRecording(prompt: true);
          // macOS shows the request prompt only once per app, so later
          // presses would do nothing without opening the settings pane.
          launchUrl(Uri.parse(
              'x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture'));
          watchIsCanScreenRecording = true;
        }, help: 'Help', link: translate("doc_mac_permission"));
      } else if (!isOutgoingOnly && !bind.mainIsProcessTrusted(prompt: false)) {
        return buildInstallCard("Permissions", "config_acc", "Configure",
            () async {
          bind.mainIsProcessTrusted(prompt: true);
          watchIsProcessTrust = true;
        }, help: 'Help', link: translate("doc_mac_permission"));
      } else if (!bind.mainIsCanInputMonitoring(prompt: false)) {
        return buildInstallCard("Permissions", "config_input", "Configure",
            () async {
          bind.mainIsCanInputMonitoring(prompt: true);
          watchIsInputMonitoring = true;
        }, help: 'Help', link: translate("doc_mac_permission"));
      } else if (!isOutgoingOnly &&
          !svcStopped.value &&
          bind.mainIsInstalled() &&
          !bind.mainIsInstalledDaemon(prompt: false)) {
        return buildInstallCard("", "install_daemon_tip", "Install", () async {
          bind.mainIsInstalledDaemon(prompt: true);
        });
      }
      //// Disable microphone configuration for macOS. We will request the permission when needed.
      // else if ((await osxCanRecordAudio() !=
      //     PermissionAuthorizeType.authorized)) {
      //   return buildInstallCard("Permissions", "config_microphone", "Configure",
      //       () async {
      //     osxRequestAudio();
      //     watchIsCanRecordAudio = true;
      //   });
      // }
"""


def changes(name):
    ui = 'src/ui_interface.rs'
    med = 'src/rendezvous_mediator.rs'
    win = 'src/platform/windows.rs'
    packer = 'libs/portable/src/main.rs'
    window = 'flutter/windows/runner/main.cpp'
    connect = 'flutter/lib/desktop/pages/connection_page.dart'
    card = 'flutter/lib/common/widgets/peer_card.dart'
    cards = 'flutter/lib/common/widgets/peers_view.dart'
    toolbar = 'flutter/lib/common/widgets/toolbar.dart'
    home = 'flutter/lib/desktop/pages/desktop_home_page.dart'
    tabs = 'flutter/lib/desktop/pages/desktop_tab_page.dart'
    remote = 'flutter/lib/desktop/pages/remote_tab_page.dart'
    picture = 'flutter/lib/desktop/pages/remote_page.dart'
    bar = 'flutter/lib/desktop/widgets/remote_toolbar.dart'
    shell = 'flutter/lib/desktop/pages/terminal_tab_page.dart'
    typing = 'flutter/lib/models/terminal_model.dart'
    page = 'flutter/lib/desktop/pages/terminal_page.dart'
    install = 'flutter/lib/desktop/pages/install_page.dart'
    model = 'flutter/lib/models/model.dart'
    common = 'flutter/lib/common.dart'
    signin = 'flutter/lib/common/widgets/login.dart'
    settings = 'flutter/lib/desktop/pages/desktop_setting_page.dart'
    start = 'flutter/lib/main.dart'
    server = 'flutter/lib/models/server_model.dart'
    conn = 'src/server/connection.rs'
    sync = 'src/hbbs_http/sync.rs'
    io = 'src/client/io_loop.rs'
    helper = f'{name} Troubleshooter'
    return [
        # ------------------------------------------------ 1. live light
        # Ask the server every 5 seconds, so that a lost connection shows soon.
        ('libs/hbb_common/src/config.rs', 'pub const REG_INTERVAL: i64 = 15_000;',
         'pub const REG_INTERVAL: i64 = 5_000;', 1),
        (med, 'const FAST_RETRY_TIMEOUT: u64 = 3_000;\n',
         'const FAST_RETRY_TIMEOUT: u64 = 3_000;\n\n'
         '// When the server answered this computer the last time.\n'
         'static LAST_ANSWER: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);\n\n'
         '/// Milliseconds since the last answer of the server, or -1 when that is not known.\n'
         'pub fn last_answer_ms() -> i64 {\n'
         '    LAST_ANSWER\n        .lock()\n        .unwrap()\n'
         '        .map(|at| at.elapsed().as_millis() as i64)\n        .unwrap_or(-1)\n}\n', 1),
        (med, '                last_register_resp = Some(Instant::now());\n                fails = 0;\n',
         '                last_register_resp = Some(Instant::now());\n'
         '                *LAST_ANSWER.lock().unwrap() = last_register_resp;\n'
         '                fails = 0;\n', 1),
        (med, '                if n < 3000 {\n                    n = 3000;\n                }\n',
         '                if n < 1000 {\n                    n = 1000;\n                }\n', 1),
        # A connection through a proxy has no regular answers to measure.
        (med, '        log::info!("start tcp: {}", hbb_common::websocket::check_ws(&host));\n',
         '        log::info!("start tcp: {}", hbb_common::websocket::check_ws(&host));\n'
         '        *LAST_ANSWER.lock().unwrap() = None;\n', 1),
        ('src/ipc.rs', '                } else if name == "unlock-pin" {\n'
         '                    value = Some(Config::get_unlock_pin());\n'
         '                } else {\n                    value = None;\n',
         '                } else if name == "unlock-pin" {\n'
         '                    value = Some(Config::get_unlock_pin());\n'
         '                } else if name == "last-server-answer" {\n'
         '                    value = Some(crate::rendezvous_mediator::last_answer_ms().to_string());\n'
         '                } else {\n                    value = None;\n', 1),
        (ui, '    #[cfg(feature = "flutter")]\n    pub video_conn_count: usize,\n}',
         '    #[cfg(feature = "flutter")]\n    pub video_conn_count: usize,\n'
         '    #[cfg(feature = "flutter")]\n    pub latency_ms: i64,\n'
         '    #[cfg(feature = "flutter")]\n    pub seen_ms: i64,\n}', 1),
        (ui, '        #[cfg(feature = "flutter")]\n        video_conn_count: 0,\n',
         '        #[cfg(feature = "flutter")]\n        video_conn_count: 0,\n'
         '        #[cfg(feature = "flutter")]\n        latency_ms: 0,\n'
         '        #[cfg(feature = "flutter")]\n        seen_ms: -1,\n', 1),
        (ui, '    let mut video_conn_count = 0;\n',
         '    let mut video_conn_count = 0;\n'
         '    #[cfg(feature = "flutter")]\n    let mut seen_ms = -1;\n', 1),
        (ui, '                                } else if name == "temporary-password" {\n'
         '                                    *TEMPORARY_PASSWD.lock().unwrap() = value;\n'
         '                                }\n',
         '                                } else if name == "temporary-password" {\n'
         '                                    *TEMPORARY_PASSWD.lock().unwrap() = value;\n'
         '                                } else if name == "last-server-answer" {\n'
         '                                    #[cfg(feature = "flutter")]\n'
         '                                    {\n'
         '                                        seen_ms = value.parse().unwrap_or(-1);\n'
         '                                    }\n'
         '                                }\n', 1),
        (ui, '                                if x > 0 {\n                                    x = 1\n',
         '                                #[cfg(feature = "flutter")]\n'
         '                                let latency_ms = if x > 0 { (x as i64 + 500) / 1000 } else { 0 };\n'
         '                                if x > 0 {\n                                    x = 1\n', 1),
        (ui, '                                    #[cfg(feature = "flutter")]\n'
         '                                    video_conn_count,\n',
         '                                    #[cfg(feature = "flutter")]\n'
         '                                    video_conn_count,\n'
         '                                    #[cfg(feature = "flutter")]\n'
         '                                    latency_ms,\n'
         '                                    #[cfg(feature = "flutter")]\n'
         '                                    seen_ms,\n', 1),
        (ui, '            #[cfg(feature = "flutter")]\n            video_conn_count,\n        };\n',
         '            #[cfg(feature = "flutter")]\n            video_conn_count,\n'
         '            #[cfg(feature = "flutter")]\n            latency_ms: 0,\n'
         '            #[cfg(feature = "flutter")]\n            seen_ms: -1,\n        };\n', 1),
        (ui, '                        c.send(&ipc::Data::OnlineStatus(None)).await.ok();\n',
         '                        #[cfg(feature = "flutter")]\n'
         '                        c.send(&ipc::Data::Config(("last-server-answer".to_owned(), None))).await.ok();\n'
         '                        c.send(&ipc::Data::OnlineStatus(None)).await.ok();\n', 1),
        ('flutter/lib/models/model.dart', '  final _data = QualityMonitorData();\n',
         '  final _data = QualityMonitorData();\n\n'
         '  // The other computer answers a small test every second.\n'
         '  DateTime? lastAnswer;\n  int answers = 0;\n', 1),
        ('flutter/lib/models/model.dart', "        _data.delay = evt['delay'];\n",
         "        _data.delay = evt['delay'];\n        lastAnswer = DateTime.now();\n        answers++;\n", 1),
        ('flutter/lib/models/model.dart', '  final _permissions = <String, bool>{};\n',
         '  final _permissions = <String, bool>{};\n\n'
         '  // For the live light: signed in to the other computer, and whether this\n'
         '  // connection has ended.\n  bool signedIn = false;\n  bool ended = false;\n\n', 1),
        (model, '    _inputBlocked = false;\n    _permissions.clear();\n  }\n',
         '    _inputBlocked = false;\n    _permissions.clear();\n'
         '    signedIn = false;\n    ended = false;\n    _asked = null;\n  }\n', 1),
        # A session that was lost comes back by itself. The base program gave up after
        # half a minute and showed the number of a system error.
        (model, '    _pi.isSet.value = true;\n',
         '    _pi.isSet.value = true;\n    signedIn = true;\n    _asked = null;\n'
         '    _timer?.cancel();\n    _reconnects = 1;\n    _offlineReconnectStartTime = null;\n', 1),
        (model, '  DateTime? _offlineReconnectStartTime;\n',
         '  DateTime? _offlineReconnectStartTime;\n\n'
         '  // When the other computer asked for the password.\n  DateTime? _asked;\n', 1),
        (model, """    final type = evt['type'];
    final title = evt['title'];
    final text = evt['text'];
    final link = evt['link'];

    // The peer-gone detector""", """    var type = evt['type'];
    var title = evt['title'];
    var text = evt['text'];
    final link = evt['link'];

    // The peer-gone detector""", 1),
        (model, "    if (type == 're-input-password') {\n", """    var hasRetry = evt['hasRetry'] == 'true';
    var offerRetry = false;
    if (title == 'Connection Error') {
      ended = true;
      final asked = _asked;
      final nobodyAnswered = asked != null &&
          DateTime.now().difference(asked).inSeconds >= kQuestionSeconds;
      if (nobodyAnswered) text = kNobodyAnswered;
      if (_pi.isSet.isTrue) {
        hasRetry = shouldAutoRetryOnOffline(type, title, text);
      } else if (nobodyAnswered) {
        hasRetry = false;
      }
      if (hasRetry || nobodyAnswered) type = 'error';
      offerRetry = type == 'error' && !hasRetry && comesBack(text);
    } else if (const [
      'input-password',
      're-input-password',
      'input-2fa',
      'terminal-admin-login',
      'terminal-admin-login-password',
    ].contains(type)) {
      if (type == 're-input-password' && _asked == null && _pi.isSet.isTrue) {
        // Nobody typed a wrong password: the one-time password is a new one.
        title = kNewPasswordTitle;
        text = kNewPassword;
      }
      _asked ??= DateTime.now();
    }

    if (type == 're-input-password') {
""", 1),
        (model, """    } else if (type == 'relay-hint' || type == 'relay-hint2') {
""", """    } else if (type == 'relay-hint' || type == 'relay-hint2' || offerRetry) {
""", 1),
        (model, """      var hasRetry = evt['hasRetry'] == 'true';
      if (!hasRetry) {
        hasRetry = shouldAutoRetryOnOffline(type, title, text);
      }
""", '', 1),
        (model, """  /// Auto-retry check for "Remote desktop is offline" error.
""", """  /// Auto-retry check for a session that was open and got lost.
""", 1),
        (model, """    if (type == 'error' &&
        title == 'Connection Error' &&
        text == 'Remote desktop is offline' &&
        _pi.isSet.isTrue) {
      // Auto retry for ~30s (server's peer offline threshold) when controlled peer's account changes
      // (e.g., signout, switch user, login into OS) causes temporary offline via websocket/tcp connection.
      // The actual wait may exceed 30s (e.g., 20s elapsed + 16s next retry = 36s), which is acceptable
      // since the controlled side reconnects quickly after account changes.
""", """    if (const ['error', 'relay-hint', 'relay-hint2'].contains(type) &&
        title == 'Connection Error' &&
        comesBack(text) &&
        _pi.isSet.isTrue) {
      // The other computer may restart, change its user or lose its network for a while.
""", 1),
        (model, """        if (elapsed < 30) {
          return true;
        }
      }
    }
    return false;
""", """        if (elapsed < kComesBackSeconds) {
          return true;
        }
      }
    }
    _timer?.cancel();
    _reconnects = 1;
    _offlineReconnectStartTime = null;
    return false;
""", 1),
        (model, "      msgBox(sessionId, type, title, text, link, dialogManager,\n"
         "          hasCancel: hasCancel,\n          reconnect: hasRetry ? reconnect : null,\n",
         "      final shown = hasRetry && title == 'Connection Error'\n"
         "          ? '${translate(text)}\\n\\n$kTriesAgain'\n          : text;\n"
         "      msgBox(sessionId, type, title, shown, link, dialogManager,\n"
         "          hasCancel: hasCancel,\n          reconnect: hasRetry ? reconnect : null,\n", 1),
        # This message comes instead of the "Connecting" box, not on top of it.
        (model, "    dialogManager.show(tag: '$sessionId-$type', (setState, close, context) {\n"
         "      onClose() {\n        closeConnection();\n        close();\n",
         "    dialogManager.dismissAll();\n"
         "    dialogManager.show(tag: '$sessionId-$type', (setState, close, context) {\n"
         "      onClose() {\n        closeConnection();\n        close();\n", 1),
        (model, '      _reconnects *= 2;\n',
         '      _reconnects = min(_reconnects * 2, kLongestPause);\n', 1),
        # A Reconnect by hand left the countdown running, which then cut the new connection.
        (model, """      bool forceRelay) {
    // Disable relative mouse mode before reconnecting to ensure cursor is released.
""", """      bool forceRelay) {
    _timer?.cancel();
    // Disable relative mouse mode before reconnecting to ensure cursor is released.
""", 1),
        (model, '    if (text.contains("10054") || text.contains("104")) {\n',
         "    if (type == 'error') {\n", 1),
        (model, CONSTS, WORDS + CONSTS, 1),
        # Plain words instead of the texts of the system and its libraries.
        (common, "import 'package:flutter_hbb/common/formatter/id_formatter.dart';\n",
         "import 'package:flutter_hbb/common/formatter/id_formatter.dart';\n" + ONLY_HERE + WORDS, 1),
        (common, 'String translate(String name) {\n',
         'String translate(String name) {\n  name = plainReason(name);\n', 1),
        (common, '  String translateText(String text) {\n',
         '  String translateText(String text) {\n    text = plainReason(text);\n', 1),
        (common, '      SelectableText(gFFI.userModel.networkError.value,\n',
         '      SelectableText(plainReason(gFFI.userModel.networkError.value),\n', 1),
        # The base program prints the microphone answer every time it looks.
        # The list looks every second, which would fill the log.
        (common, '  int res = await kMacOSPermChannel.invokeMethod("canRecordAudio");\n  print(res);\n',
         '  int res = await kMacOSPermChannel.invokeMethod("canRecordAudio");\n', 1),
        # "OK" and the Enter key closed the whole window while the connection was tried
        # again. A person who types in a frozen command line presses Enter easily.
        (common, """  if (type != "connecting" && type != "success" && !type.contains("nook")) {
    hasOk = true;
    late final Widget btn;
""", """  // While the connection is tried again, Enter tries at once. It must not close the
  // window, because this message can show up while a person types.
  final triesAgain = reconnect != null &&
      title == "Connection Error" &&
      reconnectTimeout != null;
  VoidCallback? tryNow;
  if (type != "connecting" && type != "success" && !type.contains("nook")) {
    hasOk = true;
    late final Widget btn;
""", 1),
        (common, """      btn = dialogButton('OK', onPressed: submit);
""", """      btn = dialogButton(triesAgain ? 'Close' : 'OK',
          onPressed: submit, isOutline: triesAgain);
""", 1),
        (common, """    final enabled = true.obs;
    final button = Obx(() => _CountDownButton(
          text: 'Reconnect',
          second: reconnectTimeout,
          onPressed: enabled.isTrue
              ? () {
                  // Disable the button
                  enabled.value = false;
                  reconnect(dialogManager, sessionId, false);
                }
              : null,
        ));
    buttons.insert(0, button);
""", """    final enabled = true.obs;
    tryNow = () {
      if (enabled.isFalse) return;
      // Disable the button
      enabled.value = false;
      reconnect(dialogManager, sessionId, false);
    };
    final button = Obx(() => _CountDownButton(
          text: 'Reconnect',
          second: reconnectTimeout,
          isOutline: false,
          onPressed: enabled.isTrue ? tryNow : null,
        ));
    buttons.add(button);
""", 1),
        (common, '      onSubmit: hasOk ? submit : null,\n',
         '      onSubmit: tryNow ?? (hasOk ? submit : null),\n', 1),
        (common, """    this.submitOnTimeout = false,
  }) : super(key: key);
""", """    this.submitOnTimeout = false,
    this.isOutline = true,
  }) : super(key: key);
""", 1),
        (common, """  final bool submitOnTimeout;

  @override
  State<_CountDownButton> createState() => _CountDownButtonState();
""", """  final bool submitOnTimeout;
  final bool isOutline;

  @override
  State<_CountDownButton> createState() => _CountDownButtonState();
""", 1),
        (common, """      '${translate(widget.text)} (${_countdownSeconds}s)',
      onPressed: widget.onPressed,
      isOutline: true,
""", """      '${translate(widget.text)} (${_countdownSeconds}s)',
      onPressed: widget.onPressed,
      isOutline: widget.isOutline,
""", 1),
        (signin, '"Unknown Error: $err"', 'plainReason("Unknown Error: $err")', 2),
        (signin, "import 'package:flutter_hbb/common/hbbs/hbbs.dart';\n",
         "import 'package:flutter_hbb/common/hbbs/hbbs.dart';\n" + FORGOT + WORDS, 1),
        (tabs, "import 'package:flutter_hbb/desktop/widgets/tabbar_widget.dart';\n",
         LIVE + "import 'package:flutter_hbb/desktop/widgets/tabbar_widget.dart';\n", 1),
        (tabs, """              tail: Offstage(
                offstage: bind.isIncomingOnly() || bind.isDisableSettings(),
                child: ActionIcon(
                  message: 'Settings',
                  icon: IconFont.menu,
                  onTap: DesktopTabPage.onAddSetting,
                  isClose: false,
                ),
              ),
""", """              tail: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  const MainLive(),
                  Offstage(
                    offstage: bind.isIncomingOnly() || bind.isDisableSettings(),
                    child: ActionIcon(
                      message: 'Settings',
                      icon: IconFont.menu,
                      onTap: DesktopTabPage.onAddSetting,
                      isClose: false,
                    ),
                  ),
                ],
              ),
""", 1),
        (remote, "import 'package:flutter_hbb/desktop/widgets/remote_toolbar.dart';\n",
         "import 'package:flutter_hbb/desktop/widgets/remote_toolbar.dart';\n" + LIVE, 1),
        (remote, '            _RelativeMouseModeHint(tabController: tabController),\n',
         '            SessionLive(tabController: tabController),\n'
         '            _RelativeMouseModeHint(tabController: tabController),\n', 1),
        (shell, "import 'package:flutter_hbb/desktop/widgets/tabbar_widget.dart';\n",
         LIVE + "import 'package:flutter_hbb/desktop/widgets/tabbar_widget.dart';\n", 1),
        (shell, '          tail: _buildAddButton(),\n',
         '          tail: Row(\n            mainAxisSize: MainAxisSize.min,\n            children: [\n'
         '              SessionLive(tabController: tabController),\n'
         '              _buildAddButton(),\n            ],\n          ),\n', 1),

        # ------------------------------------------------ 2. permissions
        # The dots on the cards of the computers are live too: grey while this computer has no
        # connection, and a window beside others keeps asking.
        (card, """Widget getOnline(double rightPadding, bool online) {
  return Tooltip(
      message: translate(online ? 'Online' : 'Offline'),
      waitDuration: const Duration(seconds: 1),
      child: Padding(
          padding: EdgeInsets.fromLTRB(0, 4, rightPadding, 4),
          child: CircleAvatar(
              radius: 3, backgroundColor: online ? Colors.green : kColorWarn)));
}
""", """Widget getOnline(double rightPadding, bool online) =>
    onlineDot(rightPadding, online);
""", 1),
        (cards, CONSTS, DOT + CONSTS, 1),
        (cards, """          final skipIfNotActive = skipIfIsWeb || skipIfMobile || !_isActive;
          if (!skipIfNotActive && (_queryCount < _maxQueryCount || !p)) {
            if (now.difference(_lastQueryTime) >= _queryInterval) {
              if (_curPeers.isNotEmpty) {
""", """          final beside = isDesktop && !p && !_isActive;
          final skipIfNotActive =
              skipIfIsWeb || skipIfMobile || (!_isActive && !beside);
          if (!skipIfNotActive && (_queryCount < _maxQueryCount || !p)) {
            if (now.difference(_lastQueryTime) >=
                (beside ? kQuietAsk : _queryInterval)) {
              if (_curPeers.isNotEmpty && !(beside && await nobodyLooks())) {
""", 1),
        (home, "import 'package:flutter_hbb/desktop/widgets/update_progress.dart';\n",
         PERMISSIONS + "import 'package:flutter_hbb/desktop/widgets/update_progress.dart';\n", 1),
        (home, MAC_CARDS, '      return const SoniMacPermissions();\n', 1),
        # macOS does not tell an app what became of its questions. So the list of permissions
        # looks itself: one question after the other, never two at the same time.
        ('flutter/macos/Runner/MainFlutterWindow.swift', '                case "bumpMouse":\n',
         """                case "soniInFront":
                    // 2: macOS shows a question. 1: another program is in front. 0: this app is.
                    let askers = ["universalAccessAuthWarn", "UserNotificationCenter", "SecurityAgent",
                                  "coreautha", "LocalAuthenticationRemoteService"]
                    let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements],
                                                             kCGNullWindowID) as? [[String: Any]] ?? []
                    if windows.contains(where: { askers.contains($0[kCGWindowOwnerName as String] as? String ?? "") }) {
                        result(2)
                        break
                    }
                    let front = NSWorkspace.shared.frontmostApplication?.localizedName ?? ""
                    result(NSApplication.shared.isActive || front.isEmpty || askers.contains(front) ? 0 : 1)
                case "bumpMouse":
""", 1),
        ('src/platform/macos.rs', """            return IsCanScreenRecording(if prompt { YES } else { NO }) == YES;
        }
""", """            let allowed = IsCanScreenRecording(if prompt { YES } else { NO }) == YES;
            if allowed && prompt && major_version() >= 15 {
                record_once();
            }
            return allowed;
        }
""", 1),
        ('src/platform/macos.rs', """// macOS >= 10.15
// https://stackoverflow.com/questions/56597221/detecting-screen-recording-settings-on-macos-catalina/
""", """// From version 15 on macOS asks a second time when the screen is really recorded. Let it ask
// while somebody sits at this Mac, and not first when a helper connects.
fn record_once() {
    std::thread::spawn(|| {
        use scrap::{Capturer, Display};
        if let Ok(display) = Display::primary() {
            if let Ok(recording) = Capturer::new(display) {
                std::thread::sleep(std::time::Duration::from_secs(1));
                drop(recording);
            }
        }
    });
}

// macOS >= 10.15
// https://stackoverflow.com/questions/56597221/detecting-screen-recording-settings-on-macos-catalina/
""", 1),
        ('flutter/macos/Runner/Info.plist',
         '\t<string>Record the sound from microphone for the purpose of the remote desktop.</string>\n',
         '\t<string>For voice calls while somebody helps on this Mac.</string>\n'
         '\t<key>NSLocalNetworkUsageDescription</key>\n'
         '\t<string>Soni Desktop connects directly to computers in the same office. That is faster.</string>\n', 1),
        (home, 'Color.fromARGB(255, 226, 66, 188)', 'Color(0xFFA80C0C)', 1),
        (home, 'Color.fromARGB(255, 244, 114, 124)', 'Color(0xFFC62F2F)', 1),
        (install, "import 'package:flutter_hbb/desktop/widgets/install_directory_confirmation.dart';\n",
         "import 'package:flutter_hbb/desktop/widgets/install_directory_confirmation.dart';\n" + PERMISSIONS, 1),
        (install, "                          Text(translate('agreement_tip'))\n",
         "                          const SoniInstallPermissions(),\n"
         "                          Text(translate('agreement_tip'))\n", 1),
        (install, '              ).marginSymmetric(vertical: 2 * em),\n',
         '              ).marginSymmetric(vertical: em),\n', 1),
        (install, '                  )).marginSymmetric(vertical: 2 * em),\n',
         '                  )).marginSymmetric(vertical: em),\n', 1),
        (install, 'horizontal: 4 * em, vertical: 3 * em', 'horizontal: 4 * em, vertical: 2 * em', 1),

        # A helper cannot use Soni Desktop's own window on the other computer. The window only
        # went dark there. Say why, and how the person there can allow it.
        (common, """                offstage: !block.value,
                child: Container(
                  color: Colors.black.withOpacity(0.5),
                )),
""", """                offstage: !block.value,
                child: use == null
                    ? const OnlyHereCover.visitors()
                    : const OnlyHereCover.window()),
""", 1),
        (settings, "import 'package:flutter_hbb/common/widgets/setting_widgets.dart';\n",
         "import 'package:flutter_hbb/common/widgets/setting_widgets.dart';\n" + ONLY_HERE, 1),
        (settings, """        if (videoConnBlock)
          Container(
            color: Colors.black.withOpacity(0.5),
          )
""", """        if (videoConnBlock) const OnlyHereCover.settings(),
""", 1),

        # ------------------------------------------------ 3. PowerShell
        (connect, CONSTS, WORDS + CONSTS, 1),
        (connect, "          action('${translate('Terminal')} (beta)', isTerminal: true),\n",
         '          action(kAnyShell, isTerminal: true),\n', 1),
        (connect, "                                        '${translate('Terminal')} (beta)',\n",
         '                                        kAnyShell,\n', 1),
        (connect, """              child: Row(mainAxisAlignment: MainAxisAlignment.end, children: [
                SizedBox(
                  height: 28.0,
                  child: ElevatedButton(
""", """              child: Row(mainAxisAlignment: MainAxisAlignment.end, children: [
                if (!isTerminalMenuHidden())
                  SizedBox(
                    height: 28.0,
                    child: Tooltip(
                      message: 'Open PowerShell on the other computer '
                          '(Terminal on Mac and Linux)',
                      child: OutlinedButton.icon(
                        onPressed: () => onConnect(isTerminal: true),
                        icon: const Icon(Icons.terminal_rounded, size: 16),
                        label: const Text('PowerShell'),
                      ),
                    ),
                  ).marginOnly(right: 8),
                SizedBox(
                  height: 28.0,
                  child: ElevatedButton(
""", 1),
        (card, "import 'package:flutter_hbb/common/widgets/dialog.dart';\n",
         "import 'package:flutter_hbb/common/widgets/dialog.dart';\n" + DOT + WORDS, 1),
        (card, "              ? '${translate(title)} (beta)'\n",
         '              ? shellName(peer.platform, admin: isTerminalRunAsAdmin)\n', 1),
        (card, "      '${translate('Terminal')} (beta)',\n", '      shellName(peer.platform),\n', 1),
        (card, "      '${translate('Terminal (Run as administrator)')} (beta)',\n",
         '      shellName(peer.platform, admin: true),\n', 1),
        (toolbar, "import 'package:flutter_hbb/common/widgets/login.dart';\n",
         "import 'package:flutter_hbb/common/widgets/login.dart';\n" + WORDS, 1),
        (toolbar, "Text('${translate('Terminal')} (beta)')", 'Text(shellName(pi.platform))', 1),
        (settings, "            _OptionCheckBox(context, 'Enable terminal', kOptionEnableTerminal,\n",
         "            _OptionCheckBox(\n                context, 'Enable PowerShell / Terminal', kOptionEnableTerminal,\n", 1),
        # The window on the other computer that shows who is connected.
        ('flutter/lib/desktop/pages/server_page.dart', 'translate("Terminal"),\n',
         'isWindows ? \'PowerShell\' : translate("Terminal"),\n', 1),
        # The command line window doubled letters when someone typed fast, and Enter
        # could overtake the last letter. The copy in third_party/xterm is version
        # 4.0.0 with that repaired.
        ('flutter/pubspec.yaml', '  xterm: 4.0.0\n', '  xterm:\n    path: third_party/xterm\n', 1),
        ('flutter/pubspec.lock', """      name: xterm
      sha256: "168dfedca77cba33fdb6f52e2cd001e9fde216e398e89335c19b524bb22da3a2"
      url: "https://pub.dev"
    source: hosted
""", """      path: "third_party/xterm"
      relative: true
    source: path
""", 1),
        # Calls into the core run on several threads, so two quick ones could swap
        # places. One call at a time keeps what was typed in order.
        (typing, '  final _inputBuffer = <String>[];\n', """  final _inputBuffer = <String>[];

  // What was typed and waits for the call before it, so that the order stays.
  final _typed = StringBuffer();
  bool _sending = false;

  /// The old command line was closed while the connection was gone.
  final isNewShell = ValueNotifier<bool>(false);
  Timer? _newShellTimer;

  void hideNewShell() {
    _newShellTimer?.cancel();
    _newShellTimer = null;
    isNewShell.value = false;
  }
""", 1),
        (typing, """      // Send user input to remote terminal
      try {
        await bind.sessionSendTerminalInput(
          sessionId: parent.sessionId,
          terminalId: terminalId,
          data: data,
        );
      } catch (e) {
        debugPrint('[TerminalModel] Error sending terminal input: $e');
      }
""", """      // Send user input to remote terminal
      _typed.write(data);
      if (_sending) return;
      _sending = true;
      while (_typed.isNotEmpty && !_disposed) {
        final next = _typed.toString();
        _typed.clear();
        try {
          await bind.sessionSendTerminalInput(
            sessionId: parent.sessionId,
            terminalId: terminalId,
            data: next,
          );
        } catch (e) {
          debugPrint('[TerminalModel] Error sending terminal input: $e');
        }
      }
      _sending = false;
""", 1),
        (typing, """    final buffer = List<String>.from(_inputBuffer);
    _inputBuffer.clear();

    for (final data in buffer) {
      try {
        await bind.sessionSendTerminalInput(
          sessionId: parent.sessionId,
          terminalId: terminalId,
          data: data,
        );
      } catch (e) {
        debugPrint('[TerminalModel] Error sending buffered input: $e');
      }
    }
""", """    final data = _inputBuffer.join();
    _inputBuffer.clear();
    if (data.isNotEmpty) await _sendInputPayload(data);
""", 1),
        # The other computer closes a command line that lost its connection. Say so
        # when the window comes back with a new one.
        (typing, "import 'package:flutter_hbb/common.dart';\n",
         "import 'package:flutter_hbb/common.dart';\n" + NEW_SHELL, 1),
        (typing, """    // away. Stop before reading or clearing widget-owned modifier state.
    if (_disposed) return;
""", """    // away. Stop before reading or clearing widget-owned modifier state.
    if (_disposed) return;

    // Whoever goes on typing has seen the notice. Codes are often answers that
    // the window gives by itself.
    if (isNewShell.value && !data.startsWith('\\x1b')) {
      _newShellTimer ??= Timer(const Duration(seconds: 10), hideNewShell);
    }
""", 1),
        (typing, """    if (success) {
      _terminalOpened = true;
""", """    if (success) {
      if (_terminalOpened && !message.startsWith('Reconnected')) {
        startNewShell(terminal);
        hideNewShell();
        isNewShell.value = true;
      }
      _terminalOpened = true;
""", 1),
        (typing, """    _disposed = true;
    terminal.onOutput = null;
""", """    _disposed = true;
    _newShellTimer?.cancel();
    isNewShell.dispose();
    terminal.onOutput = null;
""", 1),
        (page, "import 'package:flutter_hbb/common.dart';\n",
         "import 'package:flutter_hbb/common.dart';\n" + NEW_SHELL, 1),
        (page, """      backgroundColor: Theme.of(context).scaffoldBackgroundColor,
      body: LayoutBuilder(
        builder: (context, constraints) {
""", """      backgroundColor: Theme.of(context).scaffoldBackgroundColor,
      body: NewShellNotice(
        shown: _terminalModel.isNewShell,
        onClose: _terminalModel.hideNewShell,
        child: _buildTerminal(),
      ),
    );
  }

  Widget _buildTerminal() {
    return LayoutBuilder(
        builder: (context, constraints) {
""", 1),
        (page, """            },
          );
        },
      ),
    );
  }
""", """            },
          );
        },
    );
  }
""", 1),
        # A message covered the title bar too, so the window could not be closed, moved or
        # made small as long as it was open. The file window of the base program does it this way.
        (shell, '  bool _windowClosing = false;\n', """  bool _windowClosing = false;
  // Messages lie below the title bar, so that the window can still be moved and closed.
  final _overlayKeyState = OverlayKeyState();
""", 1),
        (shell, '        tabController: tabController,\n        forceRelay: forceRelay,\n',
         '        tabController: tabController,\n        overlayKeyState: _overlayKeyState,\n'
         '        forceRelay: forceRelay,\n', 1),
        (shell, '          onWindowCloseButton: handleWindowCloseButton,\n',
         """          onWindowCloseButton: handleWindowCloseButton,
          pageViewBuilder: (pageView) => Overlay(
              key: _overlayKeyState.key,
              initialEntries: [OverlayEntry(builder: (_) => pageView)]),
""", 1),
        (page, '    required this.tabController,\n',
         '    required this.tabController,\n    required this.overlayKeyState,\n', 1),
        (page, '  final DesktopTabController tabController;\n',
         '  final DesktopTabController tabController;\n  final OverlayKeyState overlayKeyState;\n', 1),
        (page, '      connToken: widget.connToken,\n    );\n',
         '      connToken: widget.connToken,\n    );\n'
         '    _ffi.dialogManager.setOverlayState(widget.overlayKeyState);\n', 1),
        # Without the background service nothing told a Linux shell what kind of window it has,
        # so "clear" and others answered "TERM environment variable not set."
        ('src/server/terminal_service.rs',
         '        // Note: On Windows with user_token, we use helper mode (handle_open_with_helper)\n',
         """        #[cfg(target_os = "linux")]
        if matches!(
            std::env::var("TERM").as_deref(),
            Err(_) | Ok("" | "unknown" | "dumb")
        ) {
            cmd.env("TERM", "xterm-256color");
        }

        // Note: On Windows with user_token, we use helper mode (handle_open_with_helper)
""", 1),
        # Windows: "exit" did not close the window. The helper waited for the service to close
        # the input, and the service waited for the helper to end.
        ('src/server/terminal_helper.rs', 'let pty_master_clone = pty_master.clone();',
         'let pty_master_clone = Arc::downgrade(&pty_master);', 1),
        ('src/server/terminal_helper.rs', """                        if let Ok(master) = pty_master_clone.lock() {
                            let _ = master.resize(PtySize {
                                rows,
                                cols,
                                pixel_width: 0,
                                pixel_height: 0,
                            });
                        }
""", """                        if let Some(master) = pty_master_clone.upgrade() {
                            if let Ok(master) = master.lock() {
                                let _ = master.resize(PtySize {
                                    rows,
                                    cols,
                                    pixel_width: 0,
                                    pixel_height: 0,
                                });
                            };
                        }
""", 1),
        ('src/server/terminal_helper.rs', """    exiting.store(true, Ordering::SeqCst);

    // Wait for threads
    let _ = input_thread.join();
    let _ = output_thread.join();

    // pty_master will be dropped here, releasing PTY resources
    drop(pty_master);
""", """    // The output ends when the pseudoconsole is closed. It is read to its end, so the
    // last lines still arrive.
    drop(pty_master);
    let _ = output_thread.join();

    exiting.store(true, Ordering::SeqCst);
    // Not joined: this thread reads until the service closes its pipe, and the service
    // does that only after this process has ended.
    drop(input_thread);
""", 1),
        # The tests of the base program know the new button and the new words.
        ('flutter/test/remote_id_autocomplete_test.dart',
         "  bool mainIsOptionFixed({required String key, dynamic hint}) => false;\n",
         "  bool mainIsOptionFixed({required String key, dynamic hint}) => false;\n"
         "  @override\n  String mainGetBuildinOption({required String key, dynamic hint}) => '';\n", 1),
        ('flutter/test/shortcut_model_test.dart', "'Terminal (beta)'", "'PowerShell / Terminal'", 2),

        # ------------------------------------------------ 4. messages and troubleshooter
        # Plain words for the messages that a person can meet.
        ('src/lang/en.rs', '    ].iter().cloned().collect();\n',
         ''.join(f'        ("{old}", "{new}"),\n' for old, new in PLAIN_WORDS)
         + '    ].iter().cloned().collect();\n', 1),
        # The password questions of macOS in plain words.
        ('src/platform/privileges_scripts/install.scpt', ' wants to install daemon and agent"',
         ' wants to add its background service, which keeps this Mac reachable."', 1),
        ('src/platform/privileges_scripts/uninstall.scpt', ' wants to unload daemon"',
         ' wants to remove its background service."', 1),
        # "... install (1).exe" is the installer too.
        ('src/common.rs', 'name.to_lowercase().ends_with("install.exe")',
         'std::path::Path::new(name)\n            .file_name()\n'
         '            .is_some_and(|n| n.to_string_lossy().to_lowercase().contains("install"))', 1),
        (packer, '#[cfg(windows)]\nmod ui;\n', '#[cfg(windows)]\nmod soni;\n#[cfg(windows)]\nmod ui;\n', 1),
        (packer, 'args.is_empty() && arg_exe.to_lowercase().ends_with("install.exe");',
         'args.is_empty()\n        && Path::new(&arg_exe)\n            .file_name()\n'
         '            .is_some_and(|n| n.to_string_lossy().to_lowercase().contains("install"));\n'
         '    let by_hand = args.is_empty();', 1),
        (packer, '        if click_setup {\n            args = vec!["--install".to_owned()];\n',
         """        // Ask Windows first whether every part may run. Without this, the person
        // gets one Windows error box after the other.
        #[cfg(windows)]
        {
            soni::no_error_boxes();
            if by_hand || args.contains(&"--silent-install".to_owned()) {
                if let Some((part, code)) = exe.parent().and_then(soni::refused_part) {
                    let text = soni::refused_text(&part, code);
                    if !by_hand {
                        return Err(text);
                    }
                    soni::show(&text);
                    return Ok(());
                }
            }
        }
        if click_setup {
            args = vec!["--install".to_owned()];
""", 1),
        (packer, '        execute(exe, args, ui);\n', '        execute(exe, args, ui, by_hand);\n', 1),
        (packer, 'fn execute(path: PathBuf, args: Vec<String>, _ui: bool) {',
         'fn execute(path: PathBuf, args: Vec<String>, _ui: bool, _by_hand: bool) {', 1),
        (packer, """    #[cfg(windows)]
    if _ui {
        match _child {
            Ok(child) => unsafe {
                winapi::um::winuser::AllowSetForegroundWindow(child.id() as u32);
            },
            Err(e) => {
                eprintln!("{:?}", e);
            }
        }
    }
""", """    #[cfg(windows)]
    match _child {
        Ok(mut child) => {
            if _ui {
                unsafe {
                    winapi::um::winuser::AllowSetForegroundWindow(child.id() as u32);
                }
            }
            if _by_hand {
                soni::watch_start(&mut child);
            }
        }
        Err(e) => {
            eprintln!("{:?}", e);
            if _by_hand {
                soni::show(&soni::refused_text(
                    "SoniDesktop.exe",
                    e.raw_os_error().unwrap_or(0),
                ));
            }
        }
    }
""", 1),
        (window, '#include "utils.h"\n', '#include "soni_start.h"\n#include "utils.h"\n', 1),
        (window, '  HINSTANCE hInstance = LoadLibraryA("liboldname.dll");\n  if (!hInstance)\n  {\n',
         """  soni::NoErrorBoxes();
  HINSTANCE hInstance = LoadLibraryA("liboldname.dll");
  if (!hInstance)
  {
    const DWORD error = ::GetLastError();
    if (soni::OpenedByPerson(command_line)) {
      soni::SayCannotStart(L"liboldname.dll", error);
    }
""", 1),
        (window, '  free_c_args(c_args, args_len);\n', """  free_c_args(c_args, args_len);
  // The "--cm" window belongs to the background service, so say nothing there.
  if (!soni::LoadWindowParts(!soni::StartsWith(command_line, L"--cm"))) {
    return EXIT_FAILURE;
  }
""", 1),
        # Windows would load these files, and complain about them, before the program starts.
        ('flutter/windows/CMakeLists.txt', 'include(flutter/generated_plugins.cmake)\n',
         """include(flutter/generated_plugins.cmake)

# runner/soni_start.h loads the window and its plugins and says what is wrong
# when Windows refuses one of them.
set(WINDOW_PARTS "flutter_windows.dll")
target_link_libraries(${BINARY_NAME} PRIVATE delayimp)
target_link_options(${BINARY_NAME} PRIVATE "/DELAYLOAD:flutter_windows.dll")
foreach(plugin ${FLUTTER_PLUGIN_LIST})
  string(APPEND WINDOW_PARTS "/${plugin}_plugin.dll")
  target_link_options(${BINARY_NAME} PRIVATE "/DELAYLOAD:${plugin}_plugin.dll")
endforeach(plugin)
target_compile_definitions(${BINARY_NAME} PRIVATE "WINDOW_PARTS=L\\"${WINDOW_PARTS}\\"")
""", 1),
        (win, """    let mut reg_value_desktop_shortcuts = "0".to_owned();
""", f"""    let (helper_shortcut_commands, helper_shortcut_file) = staged_shortcut_commands(
        shortcut_bytes(&format!("{{path}}\\\\SoniDesktopTroubleshooter.exe"), None, None)?,
        "{helper}.lnk",
    )?;
    let mut reg_value_desktop_shortcuts = "0".to_owned();
""", 1),
        (win, f'copy /Y \\"{{tmp_path}}\\\\Uninstall {name}.lnk\\" \\"{{start_menu}}\\\\\\"\n',
         f'copy /Y \\"{{tmp_path}}\\\\Uninstall {name}.lnk\\" \\"{{start_menu}}\\\\\\"\n'
         f'copy /Y \\"{{tmp_path}}\\\\{helper}.lnk\\" \\"{{start_menu}}\\\\\\"\n', 1),
        (win, 'if exist \\"{tmp_path}\\\\{app_name} Tray.lnk\\" del /f /q \\"{tmp_path}\\\\{app_name} Tray.lnk\\"\n',
         'if exist \\"{tmp_path}\\\\{app_name} Tray.lnk\\" del /f /q \\"{tmp_path}\\\\{app_name} Tray.lnk\\"\n'
         f'if exist \\"{{tmp_path}}\\\\{helper}.lnk\\" del /f /q \\"{{tmp_path}}\\\\{helper}.lnk\\"\n', 1),
        (win, '{uninstall_shortcut_commands}\n{tray_shortcuts}\n',
         '{uninstall_shortcut_commands}\n{helper_shortcut_commands}\n{tray_shortcuts}\n', 1),
        (win, 'files: vec![mk_shortcut_file, uninstall_shortcut_file, tray_shortcut_file],',
         'files: vec![\n                mk_shortcut_file,\n                uninstall_shortcut_file,\n'
         '                helper_shortcut_file,\n                tray_shortcut_file,\n            ],', 1),
        # ------------------------------------------------ 5. quiet connections
        # The "--cm" process serves every connection and also moves the files, so it must run.
        # Its window stays hidden, except where somebody has to press Accept first. With "N"
        # in the option allow-hide-cm it opens again.
        ('libs/hbb_common/src/password_security.rs', """    approve_mode() == ApproveMode::Password
        && verification_method() == VerificationMethod::OnlyUsePermanentPassword
        && crate::config::option2bool("allow-hide-cm", &Config::get_option("allow-hide-cm"))
""", """    let needs_click = match approve_mode() {
        ApproveMode::Click => true,
        ApproveMode::Both => !has_valid_password(),
        ApproveMode::Password => false,
    };
    !needs_click && Config::get_option("allow-hide-cm") != "N"
""", 1),
        # After files were moved it used to stay open with the list of them. Hidden, it would
        # stay for good. Now only a message that nobody answered keeps it open.
        ('src/server/connection.rs',
         '        let data = if self.chat_unanswered || self.file_transferred && cfg!(feature = "flutter") {\n',
         '        let data = if self.chat_unanswered\n'
         '            || self.file_transferred && cfg!(feature = "flutter") && !password::hide_cm()\n        {\n', 1),
        (start, """  final hide = await bind.cmGetConfig(name: "hide_cm") == 'true';
""", """  // Without an answer it stays hidden too.
  final hide = await bind.cmGetConfig(name: "hide_cm") != 'false';
""", 1),
        (start, """bool _isCmReadyToShow = false;

showCmWindow({bool isStartup = false}) async {
  if (isStartup) {
""", """bool _isCmReadyToShow = false;
// The system makes the window hidden. Nothing touches it before it is needed for
// the first time, because even hiding it would show it for a moment.
bool _isCmUntouched = true;

showCmWindow({bool isStartup = false}) async {
  if (isStartup || _isCmUntouched) {
    _isCmUntouched = false;
    _isCmReadyToShow = false;
""", 1),
        (start, """  if (isStartup) {
    WindowOptions windowOptions = getHiddenTitleBarWindowOptions(
        size: kConnectionManagerWindowSizeClosedChat);
    windowManager.setOpacity(0);
    await windowManager.waitUntilReadyToShow(windowOptions, null);
    bind.mainHideDock();
    await windowManager.minimize();
    await windowManager.hide();
    _isCmReadyToShow = true;
  } else if (_isCmReadyToShow) {
""", """  if (isStartup) {
    _isCmReadyToShow = true;
  } else if (_isCmReadyToShow && !_isCmUntouched) {
""", 1),
        # A connection can come in before the program knows the answer to "hide_cm".
        (server, '  bool hideCm = false;\n', '  bool hideCm = desktopType == DesktopType.cm;\n', 1),
        # A call from the helper opens the window, like a chat message does.
        (server, """            Future.delayed(Duration.zero, () {
              windowOnTop(null);
            });
""", """            Future.delayed(Duration.zero, () async {
              await showCmWindow();
              windowOnTop(null);
            });
""", 1),
        # Mac: this process must not take the focus, and its window is clear until it is shown.
        ('flutter/macos/Runner/AppDelegate.swift',
         '        NSApplication.shared.activate(ignoringOtherApps: true);\n',
         '        if !CommandLine.arguments.contains("--cm") {\n'
         '            NSApplication.shared.activate(ignoringOtherApps: true);\n        }\n', 1),
        ('flutter/macos/Runner/MainFlutterWindow.swift',
         '        self.setFrame(windowFrame, display: true)\n',
         '        if CommandLine.arguments.contains("--cm") {\n            self.alphaValue = 0\n        }\n'
         '        self.setFrame(windowFrame, display: true)\n', 1),
        # Mac: when the background service is added, the open window closes and starts again. The
        # window part was shut down on one thread while exit() on another removed what it needs.
        # Now and then that ended with the message "quit unexpectedly". _exit() leaves at once.
        ('src/ipc.rs', """                    // in case below exit failed
                    crate::platform::quit_gui();
""", """                    #[cfg(target_os = "macos")]
                    unsafe {
                        hbb_common::libc::_exit(-1)
                    };
                    // in case below exit failed
                    #[cfg(not(target_os = "macos"))]
                    crate::platform::quit_gui();
""", 1),
        # Linux: the window exists but is not shown. Flutter starts with the part it draws on.
        ('flutter/linux/my_application.cc', """  gtk_widget_show(GTK_WIDGET(window));
  gtk_widget_show(GTK_WIDGET(view));
""", """  if (gIsConnectionManager) {
    gtk_widget_show(GTK_WIDGET(view));
    GtkWidget* area = find_gl_area(GTK_WIDGET(view));
    gtk_widget_realize(area != NULL ? area : GTK_WIDGET(view));
  } else {
    gtk_widget_show(GTK_WIDGET(window));
    gtk_widget_show(GTK_WIDGET(view));
  }
""", 1),
        # Windows: no busy mouse pointer while the service starts this process.
        ('src/platform/windows.cc', 'si.dwFlags = STARTF_USESHOWWINDOW;',
         'si.dwFlags = STARTF_USESHOWWINDOW | STARTF_FORCEOFFFEEDBACK;', 1),
        # The same for the process that runs PowerShell.
        ('src/server/terminal_helper.rs', '                STARTUPINFOW,\n            },\n',
         '                STARTF_FORCEOFFFEEDBACK, STARTUPINFOW,\n            },\n', 1),
        ('src/server/terminal_helper.rs', '    si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;\n',
         '    si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;\n'
         '    si.dwFlags = STARTF_FORCEOFFFEEDBACK;\n', 1),
        # Windows: a hidden window can take the keyboard too, and then nothing arrives where the
        # person types. WM_ACTIVATE gives this one the focus as soon as it is shown.
        ('flutter/windows/runner/win32_window.cpp', 'static int g_active_window_count = 0;\n',
         'static int g_active_window_count = 0;\n\n'
         '// The window of "--cm" starts hidden and must not take the keyboard then.\n'
         'static bool g_starts_hidden = false;\n', 1),
        ('flutter/windows/runner/win32_window.cpp',
         '  if (!showOnTaskBar) {\n    // hide from taskbar\n',
         '  if (!showOnTaskBar) {\n    g_starts_hidden = true;\n    // hide from taskbar\n', 1),
        ('flutter/windows/runner/win32_window.cpp',
         '             frame.bottom - frame.top, true);\n\n  SetFocus(child_content_);\n}\n',
         '             frame.bottom - frame.top, true);\n\n'
         '  if (!g_starts_hidden) {\n    SetFocus(child_content_);\n  }\n}\n', 1),
        # Nobody there sees a question any more, so the helper cannot ask for a click.
        (card, """    menuItems.add(MenuEntryDivider<String>());
    menuItems.add(_requestApprovalAction(context));
    // menuItems.add(await _openNewConnInOptAction(peer.id));
    if (!isWeb) {
""", """    // menuItems.add(await _openNewConnInOptAction(peer.id));
    if (!isWeb) {
      menuItems.add(MenuEntryDivider<String>());
""", 1),
        (connect, """                                      .followedBy([
                                        MenuEntryDivider<String>(),
                                        _requestApprovalMenu(context),
                                      ])
""", '', 1),

        # ------------------------------------------------ 6. access code
        # The panel opens a computer for administrators and for the people they allow, without a
        # password that somebody has to read out. extra/src/soni_access.rs works the code out.
        ('src/lib.rs', 'mod auth_2fa;\n', 'mod auth_2fa;\nmod soni_access;\n', 1),
        ('src/server/connection.rs', """        false
    }

    fn is_recent_session(&mut self, tfa: bool) -> bool {
""", """        if crate::soni_access::code().map_or(false, |code| self.validate_password_plain(&code)) {
            self.set_conn_audit_primary_auth(ConnAuditPrimaryAuth::PermanentPassword);
            // "Trust this device" belongs to a password that somebody has set here.
            self.lr.trusted_device_v2_supported = false;
            self.lr.hwid.clear();
            return true;
        }
        false
    }

    fn is_recent_session(&mut self, tfa: bool) -> bool {
""", 1),
        ('src/server/connection.rs',
         '                || password::approve_mode() == ApproveMode::Both && !password::has_valid_password()\n',
         '                || password::approve_mode() == ApproveMode::Both\n'
         '                    && !password::has_valid_password()\n'
         '                    && crate::soni_access::code().is_none()\n', 1),
        # The computer tells the panel its code when it checks in. After that the panel only gets
        # a check value, and asks again when that does not fit the code it knows.
        ('src/hbbs_http/sync.rs', '                    v["version"] = json!(crate::VERSION);\n',
         '                    v["version"] = json!(crate::VERSION);\n'
         '                    v["access_code"] = json!(crate::soni_access::code());\n', 1),
        ('src/hbbs_http/sync.rs',
         '                v["ver"] = json!(hbb_common::get_version_number(crate::VERSION));\n',
         '                v["ver"] = json!(hbb_common::get_version_number(crate::VERSION));\n'
         '                v["access_check"] = json!(crate::soni_access::check());\n', 1),
        ('src/hbbs_http/sync.rs', '                        if rsp.remove("sysinfo").is_some() {\n',
         """                        if let Some(round) = rsp.remove("access_round") {
                            if round.as_str().map_or(false, crate::soni_access::set_round) {
                                info_uploaded.uploaded = false;
                            }
                        }
                        if rsp.remove("sysinfo").is_some() {
""", 1),
        # Somebody who is signed in to the app connects without a password: the panel hands out
        # what opens the other computer. It is used once and never saved on this computer.
        ('src/client.rs', """    SharedAb(String),
    Undefined,
}
""", """    SharedAb(String),
    Panel(Vec<u8>),
    Undefined,
}
""", 1),
        ('src/client.rs', '            PasswordSource::SharedAb(p) => Self::equal(p, password, hash),\n',
         '            PasswordSource::SharedAb(p) => Self::equal(p, password, hash),\n'
         '            PasswordSource::Panel(p) => p == password,\n', 1),
        ('src/client.rs', """    // peer config password
    if password.is_empty() {
""", """    // access code from the panel, for somebody who is signed in to the app
    if password.is_empty() && !lc.read().unwrap().skips_saved_password() {
        let id = lc.read().unwrap().id.clone();
        if let Some(h1) = crate::soni_access::from_panel(&id, &hash.salt).await {
            lc.write().unwrap().password_source = PasswordSource::Panel(h1.clone());
            password = h1;
        }
    }
    // peer config password
    if password.is_empty() {
""", 1),
        # Nobody typed the code, so nobody is told that they typed a wrong password.
        ('src/client.rs', """        lc.write().unwrap().password = Default::default();
        interface.msgbox("re-input-password", err, "Do you want to enter again?", "");
        true
""", """        lc.write().unwrap().password = Default::default();
        if matches!(lc.read().unwrap().password_source, PasswordSource::Panel(_)) {
            interface.msgbox("input-password", "Password Required", "", "");
            return true;
        }
        interface.msgbox("re-input-password", err, "Do you want to enter again?", "");
        true
""", 1),
        # The password box says which password it means.
        ('src/lang/en.rs', '("verify_oldname_password_tip", "Verify OldName password")',
         '("verify_oldname_password_tip", "Type the password of the computer you are connecting to. '
         'The {name} window on that computer shows it.")'.replace('{name}', name), 1),
        ('flutter/lib/common/widgets/dialog.dart', """          PasswordWidget(
            controller: passwordController,
            autoFocus: osUsernameController == null,
          ),
""", """          PasswordWidget(
            controller: passwordController,
            autoFocus: osUsernameController == null,
            hintText: 'Password of that computer',
          ),
""", 1),
        # Whoever looks at the passwords of a computer reads that there is one more way in.
        (settings, """            if (usePassword) radios[2],
          ]);
""", f"""            if (usePassword) radios[2],
            if (usePassword)
              const Text(
                '{name} admins, and the people they allow, can also connect with the '
                'access code of this computer.',
                style: TextStyle(fontSize: 12),
              ).marginOnly(left: _kContentHMargin, top: 8, right: _kContentHMargin),
          ]);
""", 1),

        # ------------------------------------------------ 7. updates from the panel
        # extra/src/updater/soni.rs asks the panel for a new version. The updater of the base
        # program only knows the versions of that project, so it does not start.
        ('src/updater.rs', 'mod download;\n', 'mod download;\npub(crate) mod soni;\n', 1),
        (med, '            crate::updater::start_auto_update();\n',
         '            crate::updater::soni::start();\n', 1),
        # The panel knows which version a computer has, and can wake it for a new one.
        ('src/hbbs_http/sync.rs',
         '                    v["access_code"] = json!(crate::soni_access::code());\n',
         """                    v["access_code"] = json!(crate::soni_access::code());
                    #[cfg(not(any(target_os = "android", target_os = "ios")))]
                    {
                        v["build"] = json!(crate::updater::soni::BUILD);
                    }
""", 1),
        ('src/hbbs_http/sync.rs',
         '                v["access_check"] = json!(crate::soni_access::check());\n',
         """                v["access_check"] = json!(crate::soni_access::check());
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                {
                    v["build"] = json!(crate::updater::soni::BUILD);
                }
""", 1),
        ('src/hbbs_http/sync.rs', '                        if rsp.remove("sysinfo").is_some() {\n',
         """                        #[cfg(target_os = "windows")]
                        if let Some(order) = rsp.remove("update") {
                            crate::updater::soni::wake(order.as_str().unwrap_or_default());
                        }
                        if rsp.remove("sysinfo").is_some() {
""", 1),
        # An update by itself is quiet. Only somebody who starts one by hand hears about it.
        ('src/core_main.rs', """                            log::error!("Failed with error: {err}");
                            "Update failed!".to_string()
                        }
                    },
                };
""", """                            log::error!("Failed with error: {err}");
                            "Update failed!".to_string()
                        }
                    },
                };
                if platform::is_root() {
                    return None;
                }
""", 1),

        # ------------------------------------------------ 8. a new password
        (signin, """              ),
            ])),
          ],
        ));
  }
}

const kAuthReqTypeOidc""", """              ),
            ])),
            const SoniForgotPassword(),
          ],
        ));
  }
}

const kAuthReqTypeOidc""", 1),

        # ------------------------------------------------ 9. recording of visits
        # The panel says whose visits to the screen are recorded. This computer films them and
        # hands the film over in small parts: extra/src/soni_recording.rs, and for the pictures
        # extra/libs/scrap/src/common/soni_film.rs.
        ('libs/scrap/src/common/mod.rs', 'pub mod vpxcodec;\n', 'pub mod soni_film;\npub mod vpxcodec;\n', 1),
        ('src/lib.rs', 'mod soni_access;\n',
         'mod soni_access;\n'
         '#[cfg(not(any(target_os = "android", target_os = "ios")))]\nmod soni_recording;\n', 1),
        # When a visit begins, when it ends, and when the visitor uses the mouse or the keyboard.
        ('src/server/connection.rs', """        self.post_conn_audit(audit);
        #[allow(unused_mut)]
""", """        self.post_conn_audit(audit);
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if conn_type == 0 {
            crate::soni_recording::begin(self.inner.id(), self.lr.session_id);
        }
        #[allow(unused_mut)]
""", 1),
        ('src/server/connection.rs', """        } else if self.authorized {
            if self.port_forward_socket.is_some() {
                return true;
            }
            match msg.union {
""", """        } else if self.authorized {
            if self.port_forward_socket.is_some() {
                return true;
            }
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            if matches!(
                msg.union,
                Some(
                    message::Union::MouseEvent(_)
                        | message::Union::PointerDeviceEvent(_)
                        | message::Union::KeyEvent(_)
                )
            ) {
                crate::soni_recording::input(self.inner.id());
            }
            match msg.union {
""", 1),
        ('src/server/connection.rs', """        self.closed = true;
        #[cfg(windows)]
        self.privacy_preparation.take();
""", """        self.closed = true;
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        crate::soni_recording::end(self.inner.id());
        #[cfg(windows)]
        self.privacy_preparation.take();
""", 1),
        # The film gets the pictures that are ready for the visitor. A graphics card that packs
        # them by itself never hands them out, so it does not do that during a recording.
        ('src/server/video_service.rs', """        let res = match c.frame(spf) {
""", """        // The picture holds on to the screen, so the screen's place is noted first.
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let origin = c.origin;
        let res = match c.frame(spf) {
""", 1),
        ('src/server/video_service.rs', """                    static_refresh.on_frame(&frame);
""", """                    static_refresh.on_frame(&frame);
                    #[cfg(not(any(target_os = "android", target_os = "ios")))]
                    if vs.source.is_monitor() {
                        crate::soni_recording::picture(
                            |id| sp.is_subed(id),
                            display_idx,
                            origin,
                            &encoder.yuvfmt(),
                            &frame,
                        );
                    }
""", 1),
        ('src/server/video_service.rs', """                if !encoder.latency_free() && yuv.len() > 0 {
""", """                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                if vs.source.is_monitor() && !yuv.is_empty() {
                    crate::soni_recording::same_picture(
                        |id| sp.is_subed(id),
                        display_idx,
                        origin,
                        &encoder.yuvfmt(),
                        &yuv,
                    );
                }
                if !encoder.latency_free() && yuv.len() > 0 {
""", 1),
        ('src/server/video_service.rs', """            VRamEncoder::set_fallback_gdi(sp.name(), true);
            bail!("SWITCH");
        }
""", """            VRamEncoder::set_fallback_gdi(sp.name(), true);
            bail!("SWITCH");
        }
        #[cfg(all(windows, feature = "vram"))]
        if vs.source.is_monitor() && encoder.input_texture() && crate::soni_recording::is_on() {
            log::info!("switch due to a recording");
            bail!("SWITCH");
        }
""", 1),
        ('src/server/video_service.rs',
         '    if _portable_service || c.is_gdi() || _source == VideoSource::Camera {\n',
         '    if _portable_service\n'
         '        || c.is_gdi()\n'
         '        || _source == VideoSource::Camera\n'
         '        || crate::soni_recording::is_on()\n'
         '    {\n', 1),
        # The film asks this for every picture. Two locks in one line can block each other when
        # somebody comes or goes in between.
        ('src/server/service.rs', """        self.0.read().unwrap().subscribes.get(&id).is_some()
            || self.0.read().unwrap().new_subscribes.get(&id).is_some()
""", """        let inner = self.0.read().unwrap();
        inner.subscribes.contains_key(&id) || inner.new_subscribes.contains_key(&id)
""", 1),
        # ------------------------------------------------ 10. printing next to you
        # While somebody is connected who may print, the computer that is being helped has the
        # "Soni Desktop Printer": extra/src/soni_printer.rs. What is printed on it goes through
        # the visit to the app of the visitor, which prints it: extra/src/soni_pdf_print.rs.
        # The driver of the base program is not used and never installed.
        ('Cargo.toml', '    "Win32_UI_Shell",\n    "Win32_UI_WindowsAndMessaging",\n] }\nwinreg = "0.11"\n',
         ''.join(f'    "{part}",\n' for part in WINDOWS_PARTS)
         + '    "Win32_UI_Shell",\n    "Win32_UI_WindowsAndMessaging",\n] }\n'
         'windows-core = "0.61"\nwinreg = "0.11"\n', 1),
        ('Cargo.lock', ' "windows 0.61.1",\n "windows-service",\n',
         ' "windows 0.61.1",\n "windows-core 0.61.0",\n "windows-service",\n', 1),
        ('src/lib.rs', 'mod soni_access;\n',
         'mod soni_access;\n'
         '#[cfg(all(windows, feature = "flutter"))]\nmod soni_pdf_print;\n'
         'mod soni_printer;\n', 1),
        ('src/server.rs', """        match printer_service::init(&crate::get_app_name()) {
            Ok(()) => {
                log::info!("printer service initialized");
                server.add_service(Box::new(printer_service::new(
                    printer_service::NAME.to_owned(),
                )));
            }
            Err(e) => {
                log::error!("printer service init failed: {}", e);
            }
        }
""", """        server.add_service(Box::new(crate::soni_printer::new(
            printer_service::NAME.to_owned(),
        )));
""", 1),
        ('src/server.rs', """pub mod portable_service;
mod service;
""", """pub mod portable_service;
pub(crate) mod service;
""", 1),
        ('src/common.rs', """pub fn is_support_remote_print(ver: &str) -> bool {
    hbb_common::get_version_number(ver) >= hbb_common::get_version_number("1.3.9")
""", """pub fn is_support_remote_print(ver: &str) -> bool {
    hbb_common::get_version_number(ver)
        >= hbb_common::get_version_number(crate::soni_printer::SINCE)
""", 1),
        # "Switch user" and "Sign out" in the menu of a visit. An order of our own has a number
        # that the base program does not use.
        ('src/lib.rs', 'mod soni_printer;\n', 'mod soni_orders;\nmod soni_printer;\n', 1),
        ('libs/base/protos/message.proto', """    uint64 request_cursor_data = 39;
""", """    uint64 request_cursor_data = 39;
    string soni_order = 100;
""", 1),
        (conn, """                    #[cfg(windows)]
                    Some(misc::Union::ElevationRequest(r)) => match r.union {
""", """                    #[cfg(windows)]
                    Some(misc::Union::SoniOrder(order)) => {
                        if self.is_authed_remote_conn() && self.peer_keyboard_enabled() {
                            if let Err(e) = crate::soni_orders::follow(&order) {
                                log::error!("{order}: {e}");
                            }
                        }
                    }
                    #[cfg(windows)]
                    Some(misc::Union::ElevationRequest(r)) => match r.union {
""", 1),
        ('src/ui_session_interface.rs', """    pub fn restart_remote_device(&self) {
""", """    /// The visit breaks off for a moment and comes back, like after a restart.
    pub fn soni_order(&self, order: String) {
        self.lc.write().unwrap().mark_restarting_remote_device();
        let mut misc = Misc::new();
        misc.set_soni_order(order);
        let mut msg_out = Message::new();
        msg_out.set_misc(misc);
        self.send(Data::Message(msg_out));
    }

    pub fn restart_remote_device(&self) {
""", 1),
        ('src/flutter_ffi.rs', """            s.continue_insecure_connection(value == "Y");
            return;
        }
""", """            s.continue_insecure_connection(value == "Y");
            return;
        }
        if key == "soni-order" {
            s.soni_order(value);
            return;
        }
""", 1),
        (toolbar, "import 'package:flutter_hbb/common/widgets/login.dart';\n",
         "import 'package:flutter_hbb/common/widgets/login.dart';\n"
         "import 'package:flutter_hbb/common/widgets/soni_sign_out.dart';\n", 1),
        (toolbar, """          actionId: kShortcutActionInsertLock),
    );
  }
""", """          actionId: kShortcutActionInsertLock),
    );
  }
  if (isDefaultConn && canSignOut(ffiModel)) {
    v.add(TTextMenu(
        child: const Text('Switch user'),
        onPressed: () => switchUser(sessionId)));
    v.add(TTextMenu(
        child: const Text('Sign out'),
        onPressed: () => askForSignOut(pi, sessionId, ffi.dialogManager)));
  }
""", 1),
        # Somebody can sign in or out during a visit without a break in it. The helped computer
        # says who is there now, or the menu would not have the two entries, or the wrong name.
        (conn, """        #[cfg(feature = "unix-file-copy-paste")]
        let rx_clip_holder;
""", """        #[cfg(windows)]
        let mut person = None;
        #[cfg(feature = "unix-file-copy-paste")]
        let rx_clip_holder;
""", 1),
        (conn, """                    #[cfg(windows)]
                    conn.portable_check();
""", """                    #[cfg(windows)]
                    conn.portable_check();
                    #[cfg(windows)]
                    conn.tell_person(&mut person).await;
""", 1),
        (conn, """    /// For the last message before the connection closes, so WebRTC and KCP get to deliver it.
    async fn send_before_close(&mut self, msg: Message) {
""", """    /// Tells the visitor's app who is signed in here now.
    #[cfg(windows)]
    async fn tell_person(&mut self, told: &mut Option<String>) {
        if !self.is_authed_remote_conn() || !crate::is_support_remote_print(&self.lr.version) {
            return;
        }
        let now = crate::platform::get_active_username();
        if told.as_ref() == Some(&now) {
            return;
        }
        let mut misc = Misc::new();
        misc.set_soni_order(format!("{}{now}", crate::soni_orders::PERSON));
        let mut msg_out = Message::new();
        msg_out.set_misc(misc);
        self.send(msg_out).await;
        *told = Some(now);
    }

    /// For the last message before the connection closes, so WebRTC and KCP get to deliver it.
    async fn send_before_close(&mut self, msg: Message) {
""", 1),
        ('src/client/io_loop.rs', """                    Some(misc::Union::FollowCurrentDisplay(d_idx)) => {
""", """                    Some(misc::Union::SoniOrder(note)) => {
                        if let Some(name) = note.strip_prefix(crate::soni_orders::PERSON) {
                            self.handler.set_person(name);
                        }
                    }
                    Some(misc::Union::FollowCurrentDisplay(d_idx)) => {
""", 1),
        ('src/ui_session_interface.rs', """    fn switch_back(&self, id: &str);
""", """    fn switch_back(&self, id: &str);
    fn set_person(&self, _name: &str) {}
""", 1),
        ('src/flutter.rs', """    fn switch_back(&self, peer_id: &str) {
""", """    fn set_person(&self, name: &str) {
        self.push_event("soni_person", &[("person", name)], &[]);
    }

    fn switch_back(&self, peer_id: &str) {
""", 1),
        ('flutter/lib/models/model.dart', """      } else if (name == 'sync_peer_info') {
""", """      } else if (name == 'soni_person') {
        _pi.username = evt['person'];
        cachedPeerData.peerInfo['username'] = evt['person'];
        notifyListeners();
      } else if (name == 'sync_peer_info') {
""", 1),
        # Nobody is signed in there: the question names only the computer, without an "@" in front.
        ('flutter/lib/common/widgets/dialog.dart',
         """\\n${pi.username}@${pi.hostname}($id) ?""",
         """\\n${pi.username.isEmpty ? '' : '${pi.username}@'}${pi.hostname}($id) ?""", 1),
        # The panel says at every check-in which visits may print.
        (sync, """                        #[cfg(target_os = "windows")]
                        if let Some(order) = rsp.remove("update") {
""", """                        if let Some(visits) = rsp.remove("print") {
                            crate::soni_printer::allow(
                                serde_json::from_value(visits).unwrap_or_default(),
                            );
                        }
                        #[cfg(target_os = "windows")]
                        if let Some(order) = rsp.remove("update") {
""", 1),
        # The document goes to the visitor who is working here.
        (conn, """                crate::soni_recording::input(self.inner.id());
            }
""", """                crate::soni_recording::input(self.inner.id());
            }
            let works = match &msg.union {
                Some(message::Union::MouseEvent(me)) => {
                    me.mask & crate::input::MOUSE_TYPE_MASK == crate::input::MOUSE_TYPE_DOWN
                }
                Some(message::Union::KeyEvent(_)) => true,
                _ => false,
            };
            if works && self.is_authed_remote_conn() && self.peer_keyboard_enabled() {
                crate::soni_printer::worked(self.inner.id());
            }
""", 1),
        (conn, """        crate::soni_recording::end(self.inner.id());
""", """        crate::soni_recording::end(self.inner.id());
        crate::soni_printer::ended(self.inner.id());
""", 1),
        (conn, """                            if Self::permission(keys::OPTION_ENABLE_REMOTE_PRINTER, &conn.control_permissions) {
                                conn.send_printer_request(data).await;
                            } else {
                                conn.send_remote_printing_disallowed().await;
                            }
""", """                            if !Self::permission(keys::OPTION_ENABLE_REMOTE_PRINTER, &conn.control_permissions)
                                || !crate::soni_printer::may(conn.inner.id())
                            {
                                conn.send_not_printed(crate::soni_printer::SWITCHED_OFF).await;
                            } else if !can_print(&conn.lr) {
                                conn.send_not_printed(crate::soni_printer::WRONG_APP).await;
                            } else if data.is_empty() {
                                conn.send_not_printed(crate::soni_printer::TOO_LARGE).await;
                            } else {
                                conn.send_printer_request(data).await;
                            }
""", 1),
        (conn, """                                            // Ignore this message if the printer data is not found
                                            return true;
""", """                                            #[cfg(all(target_os = "windows", feature = "flutter"))]
                                            self.send_not_printed(crate::soni_printer::TOO_LATE).await;
                                            return true;
""", 1),
        (conn, """        let path = format!("OldName://FsJob//Printer/{}", get_time());
""", """        let pages = crate::soni_printer::pages(&data);
        let path = format!("OldName://FsJob//Printer/{}/{pages}", get_time());
""", 1),
        (conn, """            .retain(|(t, _, _)| t.elapsed().as_secs() < 60);
        self.printer_data.push(""", """            .retain(|(t, _, _)| t.elapsed() < crate::soni_printer::KEPT);
        self.printer_data.push(""", 1),
        (conn, """    async fn send_remote_printing_disallowed(&mut self) {
        let mut msg_out = Message::new();
        let res = MessageBox {
            msgtype: "custom-nook-nocancel-hasclose".to_owned(),
            title: "remote-printing-disallowed-tile-tip".to_owned(),
            text: "remote-printing-disallowed-text-tip".to_owned(),
""", """    async fn send_not_printed(&mut self, why: &str) {
        let mut msg_out = Message::new();
        let res = MessageBox {
            msgtype: "custom-nook-nocancel-hasclose".to_owned(),
            title: "Not printed".to_owned(),
            text: why.to_owned(),
""", 1),
        # The base program's own printer service is not started any more, but it
        # is still compiled on Windows.
        ('src/server/printer_service.rs', 'crate::server::on_printer_data(bytes);',
         'crate::server::on_printer_data(None, bytes);', 1),
        (conn, """pub fn on_printer_data(data: Vec<u8>) {
    crate::server::AUTHED_CONNS
        .lock()
        .unwrap()
        .iter()
        .filter(|c| c.printer)
        .next()
        .map(|c| {
            c.sender.send(Data::PrinterData(data)).ok();
        });
}
""", """pub fn on_printer_data(at_work: Option<i32>, data: Vec<u8>) {
    let list = crate::server::AUTHED_CONNS.lock().unwrap();
    let visits: Vec<i32> = list
        .iter()
        .filter(|c| c.conn_type == AuthConnType::Remote)
        .map(|c| c.conn_id)
        .collect();
    match crate::soni_printer::receiver(&visits, at_work)
        .and_then(|visit| list.iter().find(|c| c.conn_id == visit))
    {
        Some(c) => {
            c.sender.send(Data::PrinterData(data)).ok();
        }
        None => log::info!("The visit is over, the document is dropped."),
    }
}

/// Somebody works here from a computer that can print, and the panel lets them.
#[cfg(all(target_os = "windows", feature = "flutter"))]
pub fn somebody_can_print() -> bool {
    crate::server::AUTHED_CONNS
        .lock()
        .unwrap()
        .iter()
        .any(|c| c.printer && crate::soni_printer::may(c.conn_id))
}

fn can_print(lr: &LoginRequest) -> bool {
    crate::is_support_remote_print(&lr.version)
        && lr.my_platform == hbb_common::whoami::Platform::Windows.to_string()
}
""", 1),
        (conn, """            let printer = conn_type == crate::server::AuthConnType::Remote
                && crate::is_support_remote_print(&lr.version)
                && lr.my_platform == hbb_common::whoami::Platform::Windows.to_string();
""", """            let printer = conn_type == crate::server::AuthConnType::Remote && can_print(&lr);
""", 1),
        # The list in the panel says how many pages, never the name of the document.
        (conn, """                        "Remote print".to_owned()
""", """                        crate::soni_printer::NAME.to_owned()
""", 1),
        (conn, """        let audit_path = if job_type == fs::JobType::Printer {
            "Remote print".to_owned()
        } else {
            path
        };
        self.post_file_audit(
            FileAuditType::RemoteSend,
            &audit_path,
            Self::get_files_for_audit(job_type, files),
            json!({}),
        );
""", """        let (audit_path, info) = if job_type == fs::JobType::Printer {
            (
                crate::soni_printer::NAME.to_owned(),
                json!({ "pages": crate::soni_printer::pages_in(&path) }),
            )
        } else {
            (path, json!({}))
        };
        self.post_file_audit(
            FileAuditType::RemoteSend,
            &audit_path,
            Self::get_files_for_audit(job_type, files),
            info,
        );
""", 1),
        # The visitor's side: the document comes into the memory of the app and goes from there
        # to the printer. Windows says when it has taken the whole document.
        (io, """                                        #[cfg(target_os = "windows")]
                                        if let Some(data) = printer_data {
""", """                                        #[cfg(all(target_os = "windows", feature = "flutter"))]
                                        if let Some(data) = printer_data {
""", 1),
        (io, """                                                .remove(&d.id);
                                            // Spawn a new thread to handle the print job.
                                            // Or print job will block the ui thread.
                                            std::thread::spawn(move || {
                                                if let Err(e) =
                                                    crate::platform::send_raw_data_to_printer(
                                                        printer_name,
                                                        data,
                                                    )
                                                {
                                                    log::error!("Print job error: {}", e);
                                                }
                                            });
""", """                                                .remove(&d.id)
                                                .unwrap_or_default();
                                            let handler = self.handler.clone();
                                            // Spawn a new thread to handle the print job.
                                            // Or print job will block the ui thread.
                                            std::thread::spawn(move || {
                                                let from =
                                                    handler.lc.read().unwrap().info.hostname.clone();
                                                match crate::soni_pdf_print::bring_out(
                                                    &printer_name,
                                                    &from,
                                                    &data,
                                                ) {
                                                    Ok(said) => {
                                                        handler.msgbox("soni-toast", "", &said, "")
                                                    }
                                                    Err(said) => handler.msgbox(
                                                        "custom-nook-nocancel-hasclose",
                                                        "Not printed",
                                                        &said,
                                                        "",
                                                    ),
                                                }
                                            });
""", 1),
        # Without a question only on the printer that was chosen for it, while it is there.
        (io, """                        #[cfg(target_os = "windows")]
                        Ok(file_transfer_send_request::FileType::Printer) => {
                            #[cfg(feature = "flutter")]
                            let action =
                                LocalConfig::get_option(keys::OPTION_PRINTER_INCOMING_JOB_ACTION);
                            #[cfg(not(feature = "flutter"))]
                            let action = "";
                            if action == "dismiss" {
                                // Just ignore the incoming print job.
                            } else {
                                let id = fs::get_next_job_id();
                                #[cfg(feature = "flutter")]
                                let allow_auto_print = LocalConfig::get_bool_option(
                                    keys::OPTION_PRINTER_ALLOW_AUTO_PRINT,
                                );
                                #[cfg(not(feature = "flutter"))]
                                let allow_auto_print = false;
                                if allow_auto_print {
                                    let printer_name = if action == "" {
                                        "".to_string()
                                    } else {
                                        LocalConfig::get_option(keys::OPTION_PRINTER_SELECTED_NAME)
                                    };
                                    self.handler.printer_response(id, _s.path, printer_name);
                                } else {
                                    self.handler.printer_request(id, _s.path);
                                }
                            }
                        }
""", """                        #[cfg(all(target_os = "windows", feature = "flutter"))]
                        Ok(file_transfer_send_request::FileType::Printer) => {
                            let id = fs::get_next_job_id();
                            let chosen =
                                LocalConfig::get_option(keys::OPTION_PRINTER_SELECTED_NAME);
                            if LocalConfig::get_bool_option(keys::OPTION_PRINTER_ALLOW_AUTO_PRINT)
                                && crate::soni_pdf_print::is_there(&chosen)
                            {
                                self.handler.printer_response(id, _s.path, chosen);
                            } else {
                                self.handler.printer_request(id, _s.path);
                            }
                        }
""", 1),
        ('src/flutter.rs', """        if msgtype == "custom-error-trusted-device" {
""", """        if msgtype == "soni-toast" {
            self.push_event(
                "toast",
                &[
                    ("type", json!("info")),
                    ("text", json!(text)),
                    ("dur_msec", json!(5_000)),
                ],
                &[],
            );
            return;
        }
        if msgtype == "custom-error-trusted-device" {
""", 1),
        ('src/flutter_ffi.rs', """pub fn main_get_common(key: String) -> String {
""", """pub fn main_get_common(key: String) -> String {
    if key == "soni-printers" {
        #[cfg(target_os = "windows")]
        let printers = crate::soni_pdf_print::printers();
        #[cfg(not(target_os = "windows"))]
        let printers: Vec<String> = Vec::new();
        return serde_json::to_string(&printers).unwrap_or_default();
    }
""", 1),
        (model, CONSTS, PRINTING_NEXT_TO_YOU + CONSTS, 1),
        (model, "        _handlePrinterRequest(evt, sessionId, peerId);\n",
         "        askForPrinter(parent.target!.dialogManager, evt, sessionId, peerId,\n"
         "            _pi.hostname);\n", 1),
        (settings, CONSTS, CONSTS + PRINTING_NEXT_TO_YOU, 1),
        (settings, "        _Card(title: 'Language', children: [language()]),\n",
         "        _Card(title: 'Language', children: [language()]),\n"
         "        if (isWindows)\n"
         "          _Card(title: 'Printing', children: [\n"
         "            const PrintSetting().marginOnly(left: _kContentHMargin),\n"
         "          ]),\n", 1),

        # ---------------------------------------------------------------
        # 11. Health and Wake: how busy a computer is, its running programs while an
        # administrator looks at them, and the wake signal for a sleeping one in the
        # same place. The console says at every check-in what it wants.
        # ---------------------------------------------------------------
        ('src/lib.rs', 'mod soni_access;\n',
         'mod soni_access;\n'
         '#[cfg(not(any(target_os = "android", target_os = "ios")))]\nmod soni_console;\n'
         '#[cfg(not(any(target_os = "android", target_os = "ios")))]\nmod soni_health;\n'
         '#[cfg(not(any(target_os = "android", target_os = "ios")))]\nmod soni_wake;\n', 1),
        (sync, """                if conns.is_empty() && !idle_heartbeat_due(&url, last_sent.as_ref()) {
                    continue;
                }
""", """                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                let hurry = crate::soni_console::hurry();
                #[cfg(any(target_os = "android", target_os = "ios"))]
                let hurry = false;
                if conns.is_empty() && !hurry && !idle_heartbeat_due(&url, last_sent.as_ref()) {
                    continue;
                }
""", 1),
        (sync, """                let response = crate::post_request(url, v.to_string(), "").await;
                if let Err(err) = &response {
""", """                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                crate::soni_console::tell(&mut v);
                let response = crate::post_request(url, v.to_string(), "").await;
                if let Err(err) = &response {
""", 1),
        (sync, """                        if let Some(visits) = rsp.remove("print") {
""", """                        #[cfg(not(any(target_os = "android", target_os = "ios")))]
                        crate::soni_console::hear(&mut rsp);
                        if let Some(visits) = rsp.remove("print") {
""", 1),

        # ---------------------------------------------------------------
        # 12. "Ask for help" and "Let a coworker in". The person at the computer asks in the
        # window of the app or in the small menu next to the clock; the console has the lists.
        # A coworker who was let in opens this computer once, for an hour at most:
        # extra/src/soni_help.rs.
        # ---------------------------------------------------------------
        ('src/lib.rs', '#[cfg(not(any(target_os = "android", target_os = "ios")))]\nmod soni_health;\n',
         '#[cfg(not(any(target_os = "android", target_os = "ios")))]\nmod soni_health;\n'
         '#[cfg(not(any(target_os = "android", target_os = "ios")))]\nmod soni_help;\n', 1),
        (conn, """            // "Trust this device" belongs to a password that somebody has set here.
            self.lr.trusted_device_v2_supported = false;
            self.lr.hwid.clear();
            return true;
        }
        false
""", """            // "Trust this device" belongs to a password that somebody has set here.
            self.lr.trusted_device_v2_supported = false;
            self.lr.hwid.clear();
            return true;
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if crate::soni_help::opens(|word| self.validate_password_plain(word), self.inner.id()) {
            self.set_conn_audit_primary_auth(ConnAuditPrimaryAuth::PermanentPassword);
            self.lr.trusted_device_v2_supported = false;
            self.lr.hwid.clear();
            return true;
        }
        false
""", 1),
        (conn, """                        manual_disconnect = true;
                        conn.send_close_reason_no_retry("Closed manually by web console").await;
""", """                        manual_disconnect = true;
                        #[cfg(not(any(target_os = "android", target_os = "ios")))]
                        let why = crate::soni_help::why(id);
                        #[cfg(any(target_os = "android", target_os = "ios"))]
                        let why: Option<&str> = None;
                        conn.send_close_reason_no_retry(why.unwrap_or("Closed manually by web console")).await;
""", 1),
        (conn, """            active_conns_lock.retain(|&c| c != self.0);
        }
""", """            active_conns_lock.retain(|&c| c != self.0);
            drop(active_conns_lock);
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            crate::soni_help::closed(self.0);
        }
""", 1),
        (sync, """pub fn signal_receiver() -> broadcast::Receiver<Vec<i32>> {
    SENDER.lock().unwrap().subscribe()
}
""", """pub fn signal_receiver() -> broadcast::Receiver<Vec<i32>> {
    SENDER.lock().unwrap().subscribe()
}

/// Closes these connections, the same way as the console does it.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn close(conns: Vec<i32>) {
    SENDER.lock().unwrap().send(conns).ok();
}
""", 1),
        ('src/ipc.rs', """    ControlPermissionsRemoteModify(Option<bool>),
""", """    ControlPermissionsRemoteModify(Option<bool>),
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    SoniHelp(String),
""", 1),
        ('src/ipc.rs', """        Data::ControlPermissionsRemoteModify(_) => {
            use hbb_common::rendezvous_proto::control_permissions::Permission;
""", """        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Data::SoniHelp(wish) => {
            let answer = crate::soni_help::follow(&wish).await;
            allow_err!(stream.send(&Data::SoniHelp(answer)).await);
        }
        Data::ControlPermissionsRemoteModify(_) => {
            use hbb_common::rendezvous_proto::control_permissions::Permission;
""", 1),
        ('src/flutter_ffi.rs', """pub fn main_get_common(key: String) -> String {
""", """pub fn main_get_common(key: String) -> String {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if let Some(wish) = key.strip_prefix("soni-help ") {
        return crate::soni_help::from_window(wish);
    }
""", 1),
        ('src/tray.rs', """    let open_i = MenuItem::new(translate("Open".to_owned()), true, None);
    if let Some(quit_i) = &quit_i {
        tray_menu.append_items(&[&open_i, quit_i]).ok();
    } else {
        tray_menu.append_items(&[&open_i]).ok();
    }
""", """    let open_i = MenuItem::new(translate("Open".to_owned()), true, None);
    let help_i = MenuItem::new("Ask for help".to_owned(), true, None);
    if let Some(quit_i) = &quit_i {
        tray_menu.append_items(&[&open_i, &help_i, quit_i]).ok();
    } else {
        tray_menu.append_items(&[&open_i, &help_i]).ok();
    }
""", 1),
        ('src/tray.rs', """            if let Some(quit_i) = &quit_i {
                if event.id == quit_i.id() {
""", """            if event.id == help_i.id() {
                crate::soni_help::open_window();
            } else if let Some(quit_i) = &quit_i {
                if event.id == quit_i.id() {
""", 1),
        (home, PERMISSIONS, HELP + PERMISSIONS, 1),
        (home, '''      if (!isOutgoingOnly) buildPasswordBoard(context),
''', '''      if (!isOutgoingOnly) buildPasswordBoard(context),
      if (!isOutgoingOnly) const SoniHelp(),
''', 1),
        ('flutter/lib/common.dart', WORDS, HELP_LINK + WORDS, 1),
        # The window comes to the front, and its left side opens the question.
        ('flutter/lib/common.dart', '''bool handleUriLink({List<String>? cmdArgs, Uri? uri, String? uriString}) {
''', '''bool handleUriLink({List<String>? cmdArgs, Uri? uri, String? uriString}) {
  if (isDesktop &&
      soniTakesHelpLink(args: cmdArgs, uri: uri, text: uriString)) {
    windowOnTop(null);
    return false;
  }
''', 1),
        # During a visit the computer is called by its name in the console, not by its computer
        # name. It tells the name itself. So the tab, the window's title and every question that
        # names the computer show it (extra/src/soni_console.rs, soni_name.dart).
        (conn, "            pi.hostname = crate::whoami_hostname();\n",
         "            pi.hostname = crate::soni_console::name().unwrap_or_else(crate::whoami_hostname);\n", 1),
        (common, WORDS, NAMES + WORDS, 1),
        (common, """  String label = alias.isEmpty ? peerId : alias;
  try {
    String peer = bind.mainGetPeerSync(id: peerId);
    Map<String, dynamic> config = jsonDecode(peer);
    if (config['info']['hostname'] is String) {
      String hostname = config['info']['hostname'];
      if (hostname.isNotEmpty &&
          !label.toLowerCase().contains(hostname.toLowerCase())) {
        label += "@$hostname";
      }
    }
  } catch (e) {
    debugPrint("Failed to get hostname:$e");
  }
  return label;
}
""", """  return alias.isEmpty ? nameOfVisit(peerId) : alias;
}
""", 1),
        (model, WORDS, NAMES + WORDS, 1),
        (model, "    _pi.hostname = evt['hostname'];\n",
         "    _pi.hostname = evt['hostname'];\n    nameTold();\n", 1),
        # 13. Drawing on the other screen. The window with the marks is the base program's
        # "whiteboard", its Windows part is a version of our own (see INSTEAD).
        ('src/lib.rs', """mod soni_orders;
mod soni_printer;
""", """#[cfg(any(windows, all(test, target_os = "linux")))]
#[cfg_attr(not(windows), allow(dead_code))]
mod soni_drawing;
mod soni_orders;
mod soni_printer;
""", 1),
        ('src/whiteboard/mod.rs', """    Cursor(Cursor),
    Clear,
""", """    Cursor(Cursor),
    #[cfg(any(windows, all(test, target_os = "linux")))]
    Draw(crate::soni_drawing::Packet),
    Clear,
""", 1),
        ('src/whiteboard/client.rs', """    conns.remove(&k);
    let is_conns_empty = conns.is_empty();
""", """    // Every visit comes by here at its end, also when it never showed anything.
    if conns.remove(&k).is_none() {
        return;
    }
    let is_conns_empty = conns.is_empty();
""", 1),
        ('src/whiteboard/client.rs', """                            allow_err!(stream.send(&Data::Whiteboard(data)).await);
""", """                            // A window that is gone can be opened again.
                            stream.send(&Data::Whiteboard(data)).await?;
""", 1),
        ('src/whiteboard/client.rs', """pub fn update_whiteboard(k: String, e: CustomEvent) {
""", """/// The window is open and listens.
#[cfg(any(windows, all(test, target_os = "linux")))]
pub fn is_ready() -> bool {
    TX_WHITEBOARD
        .try_read()
        .map(|tx| tx.is_some())
        .unwrap_or(false)
}

pub fn update_whiteboard(k: String, e: CustomEvent) {
""", 1),
        (conn, """        #[cfg(windows)]
        let mut person = None;
""", """        #[cfg(windows)]
        let mut person = None;
        #[cfg(windows)]
        let mut drawing = crate::soni_drawing::Told::default();
""", 1),
        (conn, """                    conn.tell_person(&mut person).await;
""", """                    conn.tell_person(&mut person).await;
                    #[cfg(windows)]
                    conn.tell_drawing(&mut drawing).await;
""", 1),
        (conn, """        *told = Some(now);
    }
""", """        *told = Some(now);
    }

    /// Says whether this visitor may draw here, as soon as the console has said it.
    #[cfg(windows)]
    async fn tell_drawing(&mut self, told: &mut crate::soni_drawing::Told) {
        if !self.is_authed_remote_conn() {
            return;
        }
        if let Some(may) = told.next(self.inner.id) {
            let mut misc = Misc::new();
            misc.set_soni_order(format!("{}{may}", crate::soni_orders::DRAW));
            let mut msg_out = Message::new();
            msg_out.set_misc(misc);
            self.send(msg_out).await;
        }
    }
""", 1),
        (conn, """                        if self.is_authed_remote_conn() && self.peer_keyboard_enabled() {
                            if let Err(e) = crate::soni_orders::follow(&order) {
""", """                        if let Some(drawn) = order.strip_prefix(crate::soni_orders::DRAW) {
                            // Showing something needs no right to use mouse and keyboard.
                            if self.is_authed_remote_conn() {
                                crate::soni_drawing::take(self.inner.id, drawn);
                            }
                        } else if self.is_authed_remote_conn() && self.peer_keyboard_enabled() {
                            if let Err(e) = crate::soni_orders::follow(&order) {
""", 1),
        (conn, """                whiteboard::unregister_whiteboard(whiteboard::get_key_cursor(self.0));
            }
""", """                whiteboard::unregister_whiteboard(whiteboard::get_key_cursor(self.0));
            }
            #[cfg(windows)]
            crate::soni_drawing::gone(self.0);
""", 1),
        (sync, """                        if let Some(visits) = rsp.remove("print") {
""", """                        #[cfg(windows)]
                        if let Some(visits) = rsp.remove("draw") {
                            crate::soni_drawing::allow(
                                serde_json::from_value(visits).unwrap_or_default(),
                            );
                        }
                        if let Some(visits) = rsp.remove("print") {
""", 1),
        (io, """                            self.handler.set_person(name);
                        }
""", """                            self.handler.set_person(name);
                        } else if let Some(may) = note.strip_prefix(crate::soni_orders::DRAW) {
                            self.handler.set_drawing(may == "yes");
                        }
""", 1),
        ('src/ui_session_interface.rs', """    fn set_person(&self, _name: &str) {}
""", """    fn set_person(&self, _name: &str) {}
    fn set_drawing(&self, _may: bool) {}
""", 1),
        ('src/ui_session_interface.rs', """    pub fn soni_order(&self, order: String) {
        self.lc.write().unwrap().mark_restarting_remote_device();
""", """    pub fn soni_order(&self, order: String) {
        // Marks for the other screen go the same way, and nothing breaks off for them.
        if !order.starts_with(crate::soni_orders::DRAW) {
            self.lc.write().unwrap().mark_restarting_remote_device();
        }
""", 1),
        ('src/flutter.rs', """        self.push_event("soni_person", &[("person", name)], &[]);
    }
""", """        self.push_event("soni_person", &[("person", name)], &[]);
    }

    fn set_drawing(&self, may: bool) {
        self.push_event("soni_draw", &[("may", &may.to_string())], &[]);
    }
""", 1),
        (model, WORDS, DRAW + WORDS, 1),
        (model, '''  WeakReference<FFI> parent;
  late final SessionID sessionId;
''', '''  WeakReference<FFI> parent;
  late final SessionID sessionId;
  late final draw = SoniDraw(
      send: (order) => bind.sessionSetCommon(
          sessionId: sessionId, key: 'soni-order', value: order));
''', 1),
        (model, """      } else if (name == 'sync_peer_info') {
""", """      } else if (name == 'soni_draw') {
        cachedPeerData.peerInfo['soni_draw'] = evt['may'];
        draw.told(evt['may'] == 'true');
      } else if (name == 'sync_peer_info') {
""", 1),
        # A new visit hears it from the other computer, another window of the same visit from here.
        (model, """    cachedPeerData.peerInfo.remove('resolutions');
""", """    cachedPeerData.peerInfo.remove('resolutions');
    draw.renew(isCache ? evt['soni_draw'] : null);
""", 1),
        (picture, """import '../widgets/kb_layout_type_chooser.dart';
""", """import '../widgets/kb_layout_type_chooser.dart';
import '../widgets/soni_draw_layer.dart';
""", 1),
        # Above the picture and beside it, so that the mouse of the other computer rests.
        (picture, """    return Stack(
      children: paints,
    );
  }

  @override
  bool get wantKeepAlive => true;
""", """    if (!isWeb) paints.add(Positioned.fill(child: SoniDrawLayer(ffi: _ffi)));
    return Stack(
      children: paints,
    );
  }

  @override
  bool get wantKeepAlive => true;
""", 1),
        (bar, """      toolbarItems.add(_KeyboardMenu(id: widget.id, ffi: widget.ffi));
    }
""", """      toolbarItems.add(_KeyboardMenu(id: widget.id, ffi: widget.ffi));
    }
    if (!isWeb && widget.ffi.connType == ConnType.defaultConn) {
      toolbarItems.add(const _DrawMenu());
    }
""", 1),
        (bar, """class _RecordMenu extends StatelessWidget {
""", """class _DrawMenu extends StatelessWidget {
  const _DrawMenu({Key? key}) : super(key: key);

  @override
  Widget build(BuildContext context) {
    final model = Provider.of<FfiModel>(context);
    final pi = model.pi;
    return AnimatedBuilder(
      animation: model.draw,
      builder: (context, _) {
        final on = model.draw.on;
        final why = model.draw.why(
            platform: pi.platform, version: pi.version, person: pi.username);
        return _IconMenuButton(
          icon: const SizedBox(
            width: _ToolbarTheme.buttonSize,
            height: _ToolbarTheme.buttonSize,
            child: Icon(Icons.edit, color: Colors.white, size: 18),
          ),
          tooltip: why ??
              (on ? 'Put the pencil away' : 'Draw on the other screen'),
          onPressed: why == null ? model.draw.toggle : null,
          color: why != null
              ? _ToolbarTheme.inactiveColor
              : on
                  ? _ToolbarTheme.redColor
                  : _ToolbarTheme.blueColor,
          hoverColor: why != null
              ? _ToolbarTheme.hoverInactiveColor
              : on
                  ? _ToolbarTheme.hoverRedColor
                  : _ToolbarTheme.hoverBlueColor,
        );
      },
    );
  }
}

class _RecordMenu extends StatelessWidget {
""", 1),
        # 14. Windows on several screens. One press brings all of them to the screen on view, and
        # what opens on another screen comes over by itself. The work is done in soni_windows.rs.
        ('src/lib.rs', """mod soni_orders;
mod soni_printer;
""", """mod soni_orders;
mod soni_printer;
#[cfg(any(windows, all(test, target_os = "linux")))]
#[cfg_attr(not(windows), allow(dead_code))]
mod soni_windows;
""", 1),
        ('src/server.rs', """    fn get_subbed_displays_count(&self, conn_id: i32) -> usize {
""", """    /// The numbers of the screens that this visit has on view.
    #[cfg(windows)]
    fn soni_screens_of(&self, conn_id: i32) -> Vec<usize> {
        let prefix = VideoSource::Monitor.service_name_prefix();
        let mut seen: Vec<usize> = self
            .services
            .iter()
            .filter(|(_, service)| service.is_subed(conn_id))
            .filter_map(|(name, _)| name.strip_prefix(prefix)?.parse().ok())
            .collect();
        seen.sort_unstable();
        seen
    }

    fn get_subbed_displays_count(&self, conn_id: i32) -> usize {
""", 1),
        ('src/server/input_service.rs', """fn get_last_input_cursor_pos() -> (i32, i32) {
    let lock = LATEST_PEER_INPUT_CURSOR.lock().unwrap();
    (lock.x, lock.y)
}
""", """fn get_last_input_cursor_pos() -> (i32, i32) {
    let lock = LATEST_PEER_INPUT_CURSOR.lock().unwrap();
    (lock.x, lock.y)
}

/// The visitor who did something here last. LATEST_PEER_INPUT_CURSOR knows only who moved the
/// pointer, not who clicked or typed.
#[cfg(windows)]
static SONI_LAST_VISITOR: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

#[cfg(windows)]
pub fn soni_visitor_did(conn: i32) {
    SONI_LAST_VISITOR.store(conn, Ordering::SeqCst);
}

/// The visitor who did something here last, how long ago that was, and where the pointer went.
#[cfg(windows)]
pub fn soni_last_visitor() -> Option<(i32, Duration, (i32, i32))> {
    let conn = SONI_LAST_VISITOR.load(Ordering::SeqCst);
    let pointer = *LATEST_PEER_INPUT_CURSOR.lock().unwrap();
    let at = CLICK_TIME
        .load(Ordering::SeqCst)
        .max(MOUSE_MOVE_TIME.load(Ordering::SeqCst));
    let since = Duration::from_millis((get_time() - at).max(0) as _);
    (conn != 0).then_some((conn, since, (pointer.x, pointer.y)))
}
""", 1),
        # With the mouse, with the finger, with the keyboard.
        (conn, """                        if is_left_up(&me) {
""", """                        #[cfg(windows)]
                        soni_visitor_did(self.inner.id());
                        if is_left_up(&me) {
""", 1),
        (conn, """                        self.input_pointer(pde, self.inner.id());
""", """                        #[cfg(windows)]
                        soni_visitor_did(self.inner.id());
                        self.input_pointer(pde, self.inner.id());
""", 1),
        (conn, """                        MOUSE_MOVE_TIME.store(get_time(), Ordering::SeqCst);

                        let key = match me.mode.enum_value() {
""", """                        MOUSE_MOVE_TIME.store(get_time(), Ordering::SeqCst);
                        #[cfg(windows)]
                        soni_visitor_did(self.inner.id());

                        let key = match me.mode.enum_value() {
""", 1),
        (conn, """                    conn.tell_drawing(&mut drawing).await;
""", """                    conn.tell_drawing(&mut drawing).await;
                    #[cfg(windows)]
                    conn.soni_on_view();
""", 1),
        (conn, """                        self.handle_switch_display(s).await;
""", """                        self.handle_switch_display(s).await;
                        #[cfg(windows)]
                        self.soni_on_view();
""", 1),
        (conn, """                        self.capture_displays(&add, &sub, &set).await;
""", """                        self.capture_displays(&add, &sub, &set).await;
                        #[cfg(windows)]
                        self.soni_on_view();
""", 1),
        (conn, """    /// Says whether this visitor may draw here, as soon as the console has said it.
""", """    /// Windows that open where this visitor does not look come over to the screen on view. For the
    /// sign-in of Windows it is the other way round, the visitor is taken to it. Not for somebody
    /// who may only watch. Who follows the active window gets there anyway.
    #[cfg(windows)]
    fn soni_on_view(&self) {
        let (mut screens, mut on_view) = (Vec::new(), Vec::new());
        if self.is_authed_remote_conn()
            && self.peer_keyboard_enabled()
            && !self.follow_remote_window
        {
            screens = Self::soni_screens();
            if screens.len() > 1 {
                if let Some(server) = self.server.upgrade() {
                    on_view = server.read().unwrap().soni_screens_of(self.inner.id);
                }
            }
        }
        if let Some(number) = crate::soni_windows::on_view(self.inner.id, on_view, &screens) {
            let mut misc = Misc::new();
            misc.set_follow_current_display(number as i32);
            let mut msg_out = Message::new();
            msg_out.set_misc(misc);
            self.inner.clone().send(Arc::new(msg_out));
        }
    }

    /// The places of all screens, in the order of their numbers.
    #[cfg(windows)]
    fn soni_screens() -> Vec<crate::soni_windows::Area> {
        display_service::get_sync_displays()
            .iter()
            .map(|s| crate::soni_windows::Area::new(s.x, s.y, s.width, s.height))
            .collect()
    }

    /// Brings all windows to one screen or puts them back, and tells the visitor what came of it.
    #[cfg(windows)]
    fn soni_move_windows(&self, asked: &str) {
        use crate::soni_windows::{follow, wish};
        let Some(wish) = wish(asked).filter(|_| self.is_authed_remote_conn()) else {
            return;
        };
        let may = self.peer_keyboard_enabled();
        let mut visitor = self.inner.clone();
        // It waits for the windows, up to half a second.
        std::thread::spawn(move || {
            let told = if may {
                follow(wish, &Self::soni_screens())
            } else {
                Some("no".to_owned())
            };
            let Some(told) = told else {
                return;
            };
            let mut misc = Misc::new();
            misc.set_soni_order(format!("{}{told}", crate::soni_orders::WINDOWS));
            let mut msg_out = Message::new();
            msg_out.set_misc(misc);
            visitor.send(Arc::new(msg_out));
        });
    }

    /// Says whether this visitor may draw here, as soon as the console has said it.
""", 1),
        (conn, """                        } else if self.is_authed_remote_conn() && self.peer_keyboard_enabled() {
                            if let Err(e) = crate::soni_orders::follow(&order) {
""", """                        } else if let Some(asked) =
                            order.strip_prefix(crate::soni_orders::WINDOWS)
                        {
                            self.soni_move_windows(asked);
                        } else if self.is_authed_remote_conn() && self.peer_keyboard_enabled() {
                            if let Err(e) = crate::soni_orders::follow(&order) {
""", 1),
        (conn, """            crate::soni_drawing::gone(self.0);
""", """            crate::soni_drawing::gone(self.0);
            #[cfg(windows)]
            crate::soni_windows::on_view(self.0, Vec::new(), &[]);
""", 1),
        (sync, """                        #[cfg(windows)]
                        if let Some(visits) = rsp.remove("draw") {
""", """                        #[cfg(windows)]
                        if let Some(yes) = rsp.remove("windows") {
                            crate::soni_windows::allow(yes.as_bool().unwrap_or(true));
                        }
                        #[cfg(windows)]
                        if let Some(visits) = rsp.remove("draw") {
""", 1),
        (io, """                            self.handler.set_drawing(may == "yes");
                        }
""", """                            self.handler.set_drawing(may == "yes");
                        } else if let Some(told) = note.strip_prefix(crate::soni_orders::WINDOWS) {
                            self.handler.set_windows(told);
                        }
""", 1),
        ('src/ui_session_interface.rs', """    fn set_drawing(&self, _may: bool) {}
""", """    fn set_drawing(&self, _may: bool) {}
    fn set_windows(&self, _told: &str) {}
""", 1),
        ('src/ui_session_interface.rs', """        // Marks for the other screen go the same way, and nothing breaks off for them.
        if !order.starts_with(crate::soni_orders::DRAW) {
""", """        // Marks for the other screen and the windows there go the same way, and nothing breaks off
        // for them.
        if !order.starts_with(crate::soni_orders::DRAW)
            && !order.starts_with(crate::soni_orders::WINDOWS)
        {
""", 1),
        ('src/flutter.rs', """        self.push_event("soni_draw", &[("may", &may.to_string())], &[]);
    }
""", """        self.push_event("soni_draw", &[("may", &may.to_string())], &[]);
    }

    fn set_windows(&self, told: &str) {
        self.push_event("soni_windows", &[("told", told)], &[]);
    }
""", 1),
        (model, WORDS, WINDOWS + WORDS, 1),
        (model, """  late final draw = SoniDraw(
""", """  late final windows = SoniWindows(
      send: (order) => bind.sessionSetCommon(
          sessionId: sessionId, key: 'soni-order', value: order));
  late final draw = SoniDraw(
""", 1),
        (model, """      } else if (name == 'soni_draw') {
""", """      } else if (name == 'soni_windows') {
        windows.told(evt['told'] ?? '');
      } else if (name == 'soni_draw') {
""", 1),
        (model, """    lastUserDisplay = null;
    _cancelPendingMonitorRestore();
    _secure = null;
""", """    lastUserDisplay = null;
    _cancelPendingMonitorRestore();
    windows.gone();
    _secure = null;
""", 1),
        # Its button stands beside the ones for the screens.
        (bar, CONSTS, WINDOWS + CONSTS, 1),
        (bar, """    toolbarItems
        .add(_ControlMenu(id: widget.id, ffi: widget.ffi, state: widget.state));
""", """    if (!isWeb && widget.ffi.connType == ConnType.defaultConn) {
      toolbarItems.add(Obx(() => pi.displaysCount.value > 1
          ? _WindowsMenu(id: widget.id)
          : const Offstage()));
    }
    toolbarItems
        .add(_ControlMenu(id: widget.id, ffi: widget.ffi, state: widget.state));
""", 1),
        (bar, """class _ControlMenu extends StatelessWidget {
""", """class _WindowsMenu extends StatelessWidget {
  final String id;
  const _WindowsMenu({Key? key, required this.id}) : super(key: key);

  @override
  Widget build(BuildContext context) {
    final model = Provider.of<FfiModel>(context);
    final pi = model.pi;
    final why = SoniWindows.why(platform: pi.platform, version: pi.version);
    return Obx(() {
      final screen = CurrentDisplayState.find(id).value;
      return _IconMenuButton(
        assetName: 'assets/soni_windows.svg',
        tooltip: why ?? SoniWindows.label(screen),
        onPressed: why == null ? () => model.windows.bring(screen) : null,
        color: why == null
            ? _ToolbarTheme.blueColor
            : _ToolbarTheme.inactiveColor,
        hoverColor: why == null
            ? _ToolbarTheme.hoverBlueColor
            : _ToolbarTheme.hoverInactiveColor,
      );
    });
  }
}

class _ControlMenu extends StatelessWidget {
""", 1),
        # On a phone it is in the list of actions.
        (toolbar, WORDS, WINDOWS + WORDS, 1),
        (toolbar, """  if (isDefaultConn && canSignOut(ffiModel)) {
""", """  if (isMobile &&
      isDefaultConn &&
      pi.displays.length > 1 &&
      SoniWindows.why(platform: pi.platform, version: pi.version) == null) {
    final screen = pi.currentDisplay;
    v.add(TTextMenu(
        child: Text(SoniWindows.label(screen)),
        onPressed: () => ffiModel.windows.bring(screen)));
  }
  if (isDefaultConn && canSignOut(ffiModel)) {
""", 1),
        # Every screen has its own button there without a menu in between. It is a setting of the
        # base program; here it is on until somebody switches it off.
        ('libs/hbb_common/src/config.rs',
         """            keys::OPTION_ENABLE_FILE_COPY_PASTE => self.get_string(key, "Y", vec!["", "N"]),
""", """            keys::OPTION_ENABLE_FILE_COPY_PASTE => self.get_string(key, "Y", vec!["", "N"]),
            "show_monitors_toolbar" => self.get_string(key, "Y", vec!["", "N"]),
""", 1),
        (settings, """        b ? 'Y' : (key == kOptionEnableFileCopyPaste ? 'N' : defaultOptionNo),
""", """        b
            ? 'Y'
            : (key == kOptionEnableFileCopyPaste ||
                    key == kKeyShowMonitorsToolbar
                ? 'N'
                : defaultOptionNo),
""", 1),
        # 15. "Restart in safe mode": Windows starts with only its most basic parts, for repairs.
        # The console says whether the visitor is an administrator.
        ('src/lib.rs', 'mod soni_printer;\n',
         'mod soni_printer;\n#[cfg(any(windows, test))]\nmod soni_safemode;\n', 1),
        (conn, """                        } else if self.is_authed_remote_conn() && self.peer_keyboard_enabled() {
                            if let Err(e) = crate::soni_orders::follow(&order) {
""", """                        } else if order == crate::soni_safemode::ORDER {
                            if self.is_authed_remote_conn() && self.restart {
                                if let Err(e) = crate::soni_safemode::go(self.inner.id).await {
                                    self.send_notice("Restart in safe mode", &e.to_string())
                                        .await;
                                }
                            }
                        } else if self.is_authed_remote_conn() && self.peer_keyboard_enabled() {
                            if let Err(e) = crate::soni_orders::follow(&order) {
""", 1),
        (conn, """    async fn send_not_printed(&mut self, why: &str) {
        let mut msg_out = Message::new();
        let res = MessageBox {
            msgtype: "custom-nook-nocancel-hasclose".to_owned(),
            title: "Not printed".to_owned(),
            text: why.to_owned(),
""", """    async fn send_not_printed(&mut self, why: &str) {
        self.send_notice("Not printed", why).await;
    }

    #[cfg(windows)]
    async fn send_notice(&mut self, title: &str, text: &str) {
        let mut msg_out = Message::new();
        let res = MessageBox {
            msgtype: "custom-nook-nocancel-hasclose".to_owned(),
            title: title.to_owned(),
            text: text.to_owned(),
""", 1),
        # The service takes everything back after the next normal start.
        ('src/platform/windows.rs', """    status_handle.set_service_status(next_status)?;

    let mut session_id =""", """    status_handle.set_service_status(next_status)?;
    crate::soni_safemode::guard();

    let mut session_id =""", 1),
        # A visit has its own window. What the app has written down is all it knows there.
        ('flutter/lib/common/hbbs/hbbs.dart', """      'avatar': avatar,
      'status': status""", """      'avatar': avatar,
      'is_admin': isAdmin,
      'status': status""", 1),
        (toolbar, "import 'package:flutter_hbb/common/widgets/soni_sign_out.dart';\n",
         "import 'package:flutter_hbb/common/widgets/soni_safe_mode.dart';\n"
         "import 'package:flutter_hbb/common/widgets/soni_sign_out.dart';\n", 1),
        (toolbar, """          actionId: kShortcutActionRestartRemote),
    );
  }
""", """          actionId: kShortcutActionRestartRemote),
    );
  }
  if (isDefaultConn && canStartSafe(ffiModel)) {
    v.add(TTextMenu(
        child: const Text(kSafeMode),
        onPressed: () => askForSafeMode(pi, sessionId, ffi.dialogManager)));
  }
""", 1),
        (remote, "import 'package:flutter_hbb/desktop/widgets/soni_live.dart';\n",
         "import 'package:flutter_hbb/common/widgets/soni_safe_mode.dart';\n"
         "import 'package:flutter_hbb/desktop/widgets/soni_live.dart';\n", 1),
        (remote, """            pi, peerId ?? '', sessionId, ffi.dialogManager),
        padding: padding,
        dismissOnClicked: true,
        dismissCallback: cancelFunc,
      ));
    }
""", """            pi, peerId ?? '', sessionId, ffi.dialogManager),
        padding: padding,
        dismissOnClicked: true,
        dismissCallback: cancelFunc,
      ));
    }

    if (canStartSafe(ffi.ffiModel)) {
      menu.add(MenuEntryButton<String>(
        childBuilder: (TextStyle? style) => Text(kSafeMode, style: style),
        proc: () => askForSafeMode(pi, sessionId, ffi.dialogManager),
        padding: padding,
        dismissOnClicked: true,
        dismissCallback: cancelFunc,
      ));
    }
""", 1),
        # 16. Other remote access tools, such as AnyDesk: the computer looks for them, and keeps
        # those off that the administrators do not want. Only the talk with the console uses it.
        ('src/lib.rs', '#[cfg(any(windows, test))]\nmod soni_safemode;\n',
         '#[cfg(any(windows, test))]\nmod soni_safemode;\n'
         '#[cfg(any(windows, test))]\nmod soni_tools;\n', 1),
        # Whoever takes this app off a computer gets everything back as it was before. An update
        # does not come along here.
        (win, """                uninstall_printer_cmd = format!("\\"{}\\" --uninstall-remote-printer", &exe_path);
""", """                uninstall_printer_cmd = format!(
                    "\\"{exe_path}\\" --uninstall-remote-printer\\n    \\"{exe_path}\\" --tools-back"
                );
""", 1),
        ('src/core_main.rs', """            } else if args[0] == "--uninstall-remote-printer" {
""", """            } else if args[0] == "--tools-back" {
                #[cfg(windows)]
                crate::soni_tools::give_back();
                return None;
            } else if args[0] == "--uninstall-remote-printer" {
""", 1),
    ]

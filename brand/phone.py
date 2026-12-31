"""The phone apps: what differs from the base program on Android and iPhone.

The phone app opens the team's computers. Nobody can open the phone with it, so
the parts for that are left out, and with them the permissions they ask for.
The pages of our own are in extra/flutter/lib/mobile, own versions of whole files
are in the folder instead. Texts with the old name are written as in changes.py.
"""

ANDROID = 'flutter/android/app/src/main/'
KOTLIN = ANDROID + 'kotlin/com/carriez/flutter_hbb/'
ACTIVITY = KOTLIN + 'MainActivity.kt'
IPHONE = 'flutter/ios/Runner/'

# Our own version of these files is in the folder instead. The number is the sum
# of the base program's file: another sum means that it has to be compared again.
INSTEAD = {
    ANDROID + 'AndroidManifest.xml': 'f2e9ef08e6596886e4ca3c8d31cddbfca9bff935f995c8a9a829431ca16dff8f',
    IPHONE + 'Info.plist': '36c0b2eb22e9485c1ccca0f1d4df0c00ae386f8e540b54644e35b56fae78c0e4',
    IPHONE + 'Runner.entitlements': '0ac91a270289adb1e86510c7428ec4f2867314183dee6cde855796ff6f8171be',
    IPHONE + 'AppDelegate.swift': 'cd028ea971daa92c48e03062fb86ac93ae3587f272bd321c2fcd34747fdb9877',
    IPHONE + 'SceneDelegate.swift': '9155d7a8560eabc5b24bc795a973367970f62c6d287dff24ded0e0405c79e502',
    'flutter/ios/exportOptions.plist': '2b29c52ab946e634f10713bca942e7f377108f018620382f8591b9d0bf718bce',
}

# The folder of the Kotlin files has the name of the package.
MOVES = (
    (ANDROID + 'kotlin/com/carriez/flutter_hbb', ANDROID + 'kotlin/com/soniinteriors/sonidesktop'),
)

# Parts for a phone that somebody else opens.
REMOVED = tuple(KOTLIN + name + '.kt' for name in (
    'AudioRecordHandle', 'BootReceiver', 'FloatingWindowService', 'InputService', 'KeyboardKeyEventMapper',
    'MainService', 'PermissionRequestTransparentActivity', 'VolumeController',
)) + (
    ANDROID + 'res/xml',
    ANDROID + 'res/drawable/check_blue.xml',
    ANDROID + 'res/drawable/close_red.xml',
    ANDROID + 'res/drawable/floating_window.xml',
) + tuple(ANDROID + f'res/mipmap-{size}/ic_stat_logo.png' for size in ('mdpi', 'hdpi', 'xhdpi', 'xxhdpi', 'xxxhdpi'))

# (file, first text of the part, first text behind it, what stands there instead)
# Without a text behind it the part goes to the end of the file.
CUTS = (
    (ACTIVITY, '    private var isAudioStart = false\n', '    override fun configureFlutterEngine(', ''),
    (ACTIVITY, '        if (MainService.isReady) {\n            Intent(', '        flutterMethodChannel = MethodChannel(', ''),
    (ACTIVITY, '    override fun onResume() {\n', '    override fun dispatchKeyEvent(', ''),
    (ACTIVITY, '    private fun requestMediaProjection() {\n', '    override fun onActivityResult(', ''),
    (ACTIVITY, '        if (requestCode == REQ_INVOKE_PERMISSION_ACTIVITY_MEDIA_PROJECTION ',
     '    }\n\n    override fun onCreate(', ''),
    (ACTIVITY, '        mainService?.let {\n            unbindService(', '        super.onDestroy()\n', ''),
    (ACTIVITY, '    private val serviceConnection = object', '    private fun initFlutterChannel(', ''),
    (ACTIVITY, '                "init_service" -> {\n', '                "check_permission" -> {\n', ''),
    (ACTIVITY, '                "check_video_permission" -> {\n', '                "enable_soft_keyboard" -> {\n', ''),
    (ACTIVITY, '                GET_START_ON_BOOT_OPT -> {\n', '                SYNC_APP_DIR_CONFIG_PATH -> {\n', ''),
    (ACTIVITY, '                "on_voice_call_started" -> {\n', '                else -> {\n                    result.error("-1", "No such method", null)', ''),
    (ACTIVITY, '\n    private fun onVoiceCallStarted() {\n', '', '}\n'),
    (ANDROID + 'res/values/strings.xml', '    <string name="accessibility_service_description">', '</resources>', ''),
    (ANDROID + 'res/values/styles.xml', '    <style name="Transparent"', '</resources>', ''),
)


def changes(name):
    """(file, old text, new text, how often the old text is there)"""
    return [
        # Nobody can open the phone. The app does not even tell the server that it is there.
        ('libs/hbb_common/src/config.rs',
         '    pub static ref HARD_SETTINGS: RwLock<HashMap<String, String>> = Default::default();\n',
         '    pub static ref HARD_SETTINGS: RwLock<HashMap<String, String>> = RwLock::new(\n'
         '        if cfg!(any(target_os = "android", target_os = "ios")) {\n'
         '            // The phone app opens computers. It cannot be opened itself.\n'
         '            HashMap::from([("conn-type".to_owned(), "outgoing".to_owned())])\n'
         '        } else {\n'
         '            HashMap::new()\n'
         '        },\n'
         '    );\n', 1),

        # Our own pages, and the lock around everything.
        ('flutter/lib/main.dart',
         "import 'mobile/pages/home_page.dart';\n",
         "import 'mobile/pages/home_page.dart' show WebHomePage;\n"
         "import 'mobile/soni_lock.dart';\nimport 'mobile/soni_phone.dart';\n", 1),
        ('flutter/lib/main.dart',
         '                  ? WebHomePage()\n                  : HomePage(),\n',
         '                  ? WebHomePage()\n                  : const SoniHome(),\n', 1),
        ('flutter/lib/main.dart',
         '  gFFI.userModel.refreshCurrentUser();\n  runApp(App());\n  await initUniLinks();\n',
         '  gFFI.userModel.refreshCurrentUser();\n  runApp(SoniLock(child: App()));\n', 1),

        # The list shows the names that the console gives to the computers.
        ('flutter/lib/common/hbbs/hbbs.dart',
         "  String note = '';\n\n  PeerPayload.fromJson(", "  String note = '';\n  String alias = '';\n\n  PeerPayload.fromJson(", 1),
        ('flutter/lib/common/hbbs/hbbs.dart',
         "        note = json['note'] ?? '';\n\n  static Peer toPeer(",
         "        note = json['note'] ?? '',\n        alias = json['alias'] ?? '';\n\n  static Peer toPeer(", 1),
        ('flutter/lib/common/hbbs/hbbs.dart',
         '      "note": p.note,\n    });\n',
         '      "note": p.note,\n      if (isMobile) "alias": p.alias, // the phone shows the name from the console\n    });\n', 1),
        ('flutter/lib/models/peer_model.dart',
         '      "login_name": loginName,\n      "device_group_name": device_group_name,\n    };\n',
         '      "login_name": loginName,\n      "device_group_name": device_group_name,\n'
         '      if (alias.isNotEmpty) "alias": alias,\n    };\n', 1),

        # Typing during a visit counts as use, else the lock would come in the middle of it.
        ('flutter/lib/mobile/pages/remote_page.dart',
         "import '../widgets/dialog.dart';\n", "import '../soni_used.dart';\nimport '../widgets/dialog.dart';\n", 1),
        ('flutter/lib/mobile/pages/remote_page.dart',
         '  void handleSoftKeyboardInput(String newValue) {\n',
         '  void handleSoftKeyboardInput(String newValue) {\n    soniUsed();\n', 1),
        ('flutter/lib/models/terminal_model.dart',
         "import 'input_modifier_utils.dart';\n",
         "import '../mobile/soni_used.dart';\nimport 'input_modifier_utils.dart';\n", 1),
        ('flutter/lib/models/terminal_model.dart',
         '    terminal.onOutput = (data) {\n', '    terminal.onOutput = (data) {\n      soniUsed();\n', 1),

        # The base program's pages wear the red of Soni Desktop on phones (the desktop keeps its colors).
        ('flutter/lib/common.dart',
         '  static const Color accent80 = Color(0xAA0071FF);\n',
         '  static const Color accent80 = Color(0xAA0071FF);\n'
         '  static const Color soniRed = Color(0xFFA80C0C);\n'
         '  static const Color soniRed80 = Color(0xAAA80C0C);\n'
         '  static const Color soniRedOnDark = Color(0xFFFF8A80);\n', 1),
        ('flutter/lib/common.dart',
         '        primary: Colors.blue, secondary: accent, background: grayBg),\n',
         '        primary: isMobile ? soniRed : Colors.blue,\n'
         '        secondary: isMobile ? soniRed : accent,\n'
         '        background: grayBg),\n', 1),
        ('flutter/lib/common.dart',
         '      primary: Colors.blue,\n      secondary: accent,\n',
         '      primary: isMobile ? soniRedOnDark : Colors.blue,\n'
         '      secondary: isMobile ? soniRedOnDark : accent,\n', 1),
        ('flutter/lib/common.dart',
         '        backgroundColor: MyTheme.accent,\n',
         '        backgroundColor: isMobile ? soniRed : MyTheme.accent,\n', 2),
        ('flutter/lib/mobile/pages/remote_page.dart',
         '                  backgroundColor: MyTheme.accent,\n', '                  backgroundColor: MyTheme.soniRed,\n', 1),
        ('flutter/lib/mobile/pages/remote_page.dart',
         '      color: MyTheme.accent,\n      child: Row(\n', '      color: MyTheme.soniRed,\n      child: Row(\n', 1),
        ('flutter/lib/mobile/pages/remote_page.dart',
         'Icon(Icons.message, color: MyTheme.accent)', 'Icon(Icons.message, color: Theme.of(context).colorScheme.primary)', 1),
        ('flutter/lib/mobile/pages/remote_page.dart',
         'ColorFilter.mode(MyTheme.accent, BlendMode.srcIn)',
         'ColorFilter.mode(\n                    Theme.of(context).colorScheme.primary, BlendMode.srcIn)', 1),
        ('flutter/lib/mobile/pages/remote_page.dart',
         'active == true ? MyTheme.accent80 : null', 'active == true ? MyTheme.soniRed80 : null', 1),
        ('flutter/lib/mobile/widgets/gesture_help.dart',
         'activeBgColor: [MyTheme.accent],', 'activeBgColor: [MyTheme.soniRed],', 1),
        ('flutter/lib/mobile/widgets/gesture_help.dart',
         'color: iconColor,\n', 'color: Theme.of(context).colorScheme.primary,\n', 1),
        # Of the base program's settings only the page about the picture is left.
        ('flutter/lib/mobile/pages/settings_page.dart',
         'class _DisplayPage extends StatefulWidget {\n',
         'Widget soniPicturePage() => const _DisplayPage();\n\nclass _DisplayPage extends StatefulWidget {\n', 1),
        ('flutter/lib/mobile/pages/settings_page.dart',
         '      body: SettingsList(sections: [\n',
         '      body: SettingsList(\n'
         '          lightTheme:\n              const SettingsThemeData(titleTextColor: MyTheme.soniRed),\n'
         '          darkTheme:\n              const SettingsThemeData(titleTextColor: MyTheme.soniRedOnDark),\n'
         '          sections: [\n', 1),

        # Android: name, oldest version (Android 7), and the question for finger, face or code.
        (ANDROID + 'res/values/strings.xml', '>OldName<', f'>{name}<', 1),
        (ANDROID + 'res/values/ic_launcher_background.xml', '#ffffff', '#a80c0c', 1),
        ('flutter/android/app/build.gradle', '        minSdkVersion 22\n', '        minSdkVersion 24\n', 1),
        ('flutter/android/app/build.gradle',
         '        // TODO: Specify your own unique Application ID '
         '(https://developer.android.com/studio/build/application-id.html).\n', '', 1),
        ('flutter/android/app/build.gradle',
         '            // TODO: Add your own signing config for the release build.\n'
         '            // Signing with the debug keys for now, so `flutter run --release` works.\n', '', 1),
        (ACTIVITY, '    private var mainService: MainService? = null\n',
         '    private val soniLock by lazy { SoniLock(this) }\n', 1),
        (ACTIVITY, '        initFlutterChannel(flutterMethodChannel!!)\n',
         '        initFlutterChannel(flutterMethodChannel!!)\n'
         '        soniLock.listen(flutterEngine.dartExecutor.binaryMessenger)\n', 1),
        (ACTIVITY, '        if (documentPicker.onResult(requestCode, resultCode, data)) return\n',
         '        if (soniLock.onResult(requestCode, resultCode)) return\n'
         '        if (documentPicker.onResult(requestCode, resultCode, data)) return\n', 1),
        (ACTIVITY, '                            result.success(isSupportVoiceCall())\n',
         '                            result.success(false) // This app has no use for the microphone.\n', 1),

        # iPhone: the owner's own Apple team, given at build time.
        ('flutter/ios/Runner.xcodeproj/project.pbxproj',
         '\t\t\t\tDEVELOPMENT_TEAM = HZF9JMC8YN;\n', '\t\t\t\tDEVELOPMENT_TEAM = "";\n', 3),
    ]

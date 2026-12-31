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
    # Films are made by the rules in the console, not by hand on a phone.
    ('flutter/lib/common/widgets/toolbar.dart',
     '  // record\n  if (!(isDesktop || isWeb) &&\n', '  // to-do:\n  // 1. Web desktop\n', ''),
    # The base program takes a word that the phone's keyboard corrects for new letters.
    ('flutter/lib/mobile/pages/remote_page.dart',
     '  void _handleNonIOSSoftKeyboardInput(String newValue) {\n', '  // handle mobile virtual keyboard\n',
     '  void _handleNonIOSSoftKeyboardInput(String newValue) {\n'
     '    final typed = SoniTyped.between(_value, newValue);\n'
     '    _value = newValue;\n'
     '    for (var i = 0; i < typed.back; i++) {\n'
     "      inputModel.inputKey('VK_BACK');\n"
     '    }\n'
     '    _type(typed.text);\n'
     '  }\n\n'
     '  // Several letters go over as a text. In a text the Enter key does not count, so it goes alone.\n'
     '  void _type(String text) {\n'
     '    final word = soniBeforeEnter(text) ?? text;\n'
     '    if (word.length > 1) {\n'
     '      bind.sessionInputString(sessionId: sessionId, value: word);\n'
     '    } else if (word.isNotEmpty) {\n'
     '      inputChar(word);\n'
     '    }\n'
     "    if (word.length < text.length) inputChar('\\n');\n"
     '  }\n\n'
     '  // Letters for another place on the computer begin with an empty field. Else the keyboard\n'
     '  // would still correct the word at the old place.\n'
     "  var _emptied = '';\n"
     '  var _emptiedAt = DateTime(0);\n\n'
     '  void _emptyField() {\n'
     '    if (!mounted || _value == initText) return;\n'
     '    _emptied = _value;\n'
     '    _emptiedAt = DateTime.now();\n'
     '    _value = initText;\n'
     '    _textController.value = TextEditingValue(\n'
     '        text: initText,\n'
     '        selection: TextSelection.collapsed(offset: initText.length));\n'
     '  }\n\n'
     '  // The keyboard did not know yet that the field is empty.\n'
     '  bool _isLate(String newValue) =>\n'
     '      soniStillOld(_emptied, newValue) &&\n'
     '      DateTime.now().difference(_emptiedAt) < const Duration(milliseconds: 300);\n\n'),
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

        # With a keyboard at the phone, Android draws a green frame around the whole app.
        *[(ANDROID + folder + '/styles.xml',
           '        <item name="android:windowBackground">@drawable/launch_background</item>\n',
           '        <item name="android:windowBackground">@drawable/launch_background</item>\n'
           '        <item name="android:defaultFocusHighlightEnabled">false</item>\n', 1)
          for folder in ('res/values', 'res/values-night')],

        # Typing during a visit counts as use, else the lock would come in the middle of it.
        ('flutter/lib/mobile/pages/remote_page.dart',
         "import '../widgets/dialog.dart';\n",
         "import '../soni_typed.dart';\nimport '../soni_used.dart';\nimport '../widgets/dialog.dart';\n", 1),
        ('flutter/lib/mobile/pages/remote_page.dart',
         "final initText = '1' * 1024;\n", 'final initText = SoniTyped.start;\n', 1),
        # The finger help has the lower half of the screen. The keys stay with the keyboard.
        ('flutter/lib/mobile/pages/remote_page.dart',
         '              showGestureHelp: _showGestureHelp);\n', '              showGestureHelp: false);\n', 1),
        ('flutter/lib/mobile/pages/remote_page.dart',
         '  void handleSoftKeyboardInput(String newValue) {\n'
         '    if (!inputModel.keyboardInputAllowed) {\n'
         '      return;\n'
         '    }\n'
         '    if (isIOS) {\n'
         '      _handleIOSSoftKeyboardInput(newValue);\n'
         '    } else {\n'
         '      _handleNonIOSSoftKeyboardInput(newValue);\n'
         '    }\n'
         '  }\n',
         '  void handleSoftKeyboardInput(String newValue) {\n'
         '    soniUsed();\n'
         '    if (!inputModel.keyboardInputAllowed) {\n'
         '      return;\n'
         '    }\n'
         '    final late = _isLate(newValue);\n'
         '    if (late) _value = _emptied;\n'
         '    if (isIOS) {\n'
         '      _handleIOSSoftKeyboardInput(newValue);\n'
         '    } else {\n'
         '      _handleNonIOSSoftKeyboardInput(newValue);\n'
         '    }\n'
         '    final shortcut = inputModel.ctrl || inputModel.alt || inputModel.command;\n'
         '    if (late || shortcut || SoniTyped.isUsedUp(_value)) _emptyField();\n'
         '  }\n', 1),
        ('flutter/lib/mobile/pages/remote_page.dart',
         '    if (newStr.length > 1) {\n'
         '      bind.sessionInputString(sessionId: sessionId, value: newStr);\n'
         '    } else {\n'
         '      inputChar(newStr);\n'
         '    }\n', '    _type(newStr);\n', 1),
        ('flutter/lib/mobile/pages/remote_page.dart',
         '    WidgetsBinding.instance.addObserver(this);\n',
         '    WidgetsBinding.instance.addObserver(this);\n    soniNewPlace = _emptyField;\n', 1),
        ('flutter/lib/mobile/pages/remote_page.dart',
         '    WidgetsBinding.instance.removeObserver(this);\n',
         '    WidgetsBinding.instance.removeObserver(this);\n'
         '    if (soniNewPlace == _emptyField) soniNewPlace = null;\n', 1),
        ('flutter/lib/models/input_model.dart',
         "import 'input_modifier_utils.dart';\n",
         "import '../mobile/soni_typed.dart';\nimport 'input_modifier_utils.dart';\n", 1),
        ('flutter/lib/models/input_model.dart',
         '  void inputKey(String name, {bool? down, bool? press}) {\n'
         '    if (!keyboardPerm) return;\n'
         '    if (isViewCamera) return;\n',
         '  void inputKey(String name, {bool? down, bool? press}) {\n'
         '    if (!keyboardPerm) return;\n'
         '    if (isViewCamera) return;\n'
         '    if (soniMoves(name)) soniNewPlace?.call();\n', 1),
        ('flutter/lib/models/input_model.dart',
         '  Future<void> sendMouse(String type, MouseButtons button) async {\n'
         '    if (!keyboardPerm) return;\n'
         '    if (isViewCamera) return;\n',
         '  Future<void> sendMouse(String type, MouseButtons button) async {\n'
         '    if (!keyboardPerm) return;\n'
         '    if (isViewCamera) return;\n'
         "    if (type == 'down') soniNewPlace?.call();\n", 1),
        ('flutter/lib/models/input_modifier_utils.dart',
         "import 'package:flutter/widgets.dart';\n",
         "import 'package:flutter/widgets.dart';\n\nimport '../mobile/soni_typed.dart';\n", 1),
        ('flutter/lib/models/input_modifier_utils.dart',
         "  if (isMobileOrWebMobile && result == '\\n') {\n    result = '\\r';\n  }\n",
         '  if (isMobileOrWebMobile) {\n    result = soniEnter(result);\n  }\n', 1),
        ('flutter/lib/mobile/pages/terminal_page.dart',
         '      final bottomInset = MediaQuery.of(context).viewInsets.bottom;\n      setState(() {\n',
         '      if (!mounted) return;\n'
         '      // The page around this one takes the room of the keyboard away, so the window is asked.\n'
         '      final view = View.of(context);\n'
         '      final bottomInset = view.viewInsets.bottom / view.devicePixelRatio;\n      setState(() {\n', 1),
        (ACTIVITY, 'import android.view.KeyEvent\n',
         'import android.view.KeyEvent\nimport android.view.WindowInsets\n', 1),
        (ACTIVITY, '                        window.addFlags(WindowManager.LayoutParams.FLAG_ALT_FOCUSABLE_IM)\n'
         '                    }\n                    result.success(true)\n',
         '                        // After the phone was turned, the flag alone does not close the keyboard.\n'
         '                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {\n'
         '                            window.insetsController?.hide(WindowInsets.Type.ime())\n'
         '                        }\n'
         '                        window.addFlags(WindowManager.LayoutParams.FLAG_ALT_FOCUSABLE_IM)\n'
         '                    }\n                    result.success(true)\n', 1),

        # Fingers work as on every other page: a tap is a click at that place. The first visit begins with
        # the page that shows it.
        ('flutter/lib/models/model.dart',
         "        _touchMode = optSession != '';\n", "        _touchMode = optSession != '' || isMobile;\n", 1),
        ('flutter/lib/mobile/pages/remote_page.dart',
         '      if (mounted) {\n        toolbarControls(context, widget.id, gFFI);\n',
         '      if (mounted) {\n'
         "        if (bind.mainGetLocalOption(key: 'soni-fingers').isEmpty) {\n"
         "          bind.mainSetLocalOption(key: 'soni-fingers', value: 'Y');\n"
         '          setState(() => _showGestureHelp = true);\n'
         '        }\n'
         '        toolbarControls(context, widget.id, gFFI);\n', 1),

        # Turning the phone while the keyboard is open: the place of the picture from before does not fit any more.
        ('flutter/lib/models/model.dart',
         '  void saveMobileOffsetBeforeSoftKeyboard() {\n'
         '    _timerMobileRestoreCanvasOffset?.cancel();\n',
         '  var _turnedAt = DateTime(0);\n'
         '  var _savedAt = DateTime(0);\n\n'
         '  void phoneTurned() => _turnedAt = DateTime.now();\n\n'
         '  void _fitAfterKeyboard(int tries) {\n'
         '    _timerMobileRestoreCanvasOffset = Timer(const Duration(milliseconds: 100), () {\n'
         '      final keyboard = MediaQueryData.fromView(ui.window).viewInsets.bottom;\n'
         '      if (keyboard > 0 && tries > 1) return _fitAfterKeyboard(tries - 1);\n'
         '      _lastViewStyle = ViewStyle.defaultViewStyle();\n'
         '      updateViewStyle();\n'
         '    });\n'
         '  }\n\n'
         '  void saveMobileOffsetBeforeSoftKeyboard() {\n'
         '    _savedAt = DateTime.now();\n'
         '    _timerMobileRestoreCanvasOffset?.cancel();\n', 1),
        ('flutter/lib/models/model.dart',
         '    if (targetOffset == null || targetScale == null) {\n      return;\n    }\n',
         '    if (targetOffset == null || targetScale == null) {\n      return;\n    }\n'
         '    if (_turnedAt.isAfter(_savedAt.subtract(const Duration(seconds: 1)))) {\n'
         '      _offsetBeforeMobileSoftKeyboard = null;\n'
         '      _scaleBeforeMobileSoftKeyboard = null;\n'
         '      _fitAfterKeyboard(10);\n'
         '      return;\n'
         '    }\n', 1),
        ('flutter/lib/mobile/pages/remote_page.dart',
         '                              if (_currentOrientation != orientation) {\n',
         '                              if (_currentOrientation != orientation) {\n'
         '                                if (_currentOrientation != null) {\n'
         '                                  gFFI.canvasModel.phoneTurned();\n'
         '                                }\n', 1),
        ('flutter/lib/mobile/pages/remote_page.dart',
         '  var _more = true;\n',
         '  // Sideways there is little room for the picture, so the second row comes on request there.\n'
         '  bool? _moreChosen;\n'
         '  bool get _more =>\n'
         '      _moreChosen ??\n'
         '      MediaQuery.of(context).orientation == Orientation.portrait;\n'
         '  set _more(bool on) => _moreChosen = on;\n', 1),

        # Plain words.
        ('flutter/lib/common/widgets/toolbar.dart',
         "        child: Text(translate('Reset canvas')),\n", "        child: const Text('Fit the picture again'),\n", 1),
        ('flutter/lib/mobile/pages/file_manager_page.dart',
         'labels: [translate("Local"), translate("Remote")],', "labels: const ['Phone', 'Computer'],", 1),
        ('flutter/lib/mobile/pages/file_manager_page.dart',
         '${selectedItems!.isLocal ? translate("Local") : translate("Remote")}',
         "${selectedItems!.isLocal ? 'Phone' : 'Computer'}", 1),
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
         '  static const Color soniRedOnDark = Color(0xFFFF8A80);\n'
         '  static Color get soniAccent =>\n'
         '      !isMobile ? accent : (Get.isDarkMode ? soniRedOnDark : soniRed);\n', 1),
        ('flutter/lib/common.dart',
         'style: const TextStyle(\n                                          color: MyTheme.accent)',
         'style: TextStyle(\n                                          color: MyTheme.soniAccent)', 1),
        ('flutter/lib/common.dart',
         'style: TextStyle(color: MyTheme.accent)', 'style: TextStyle(color: MyTheme.soniAccent)', 1),
        ('flutter/lib/common/widgets/dialog.dart',
         'color: MyTheme.accent),', 'color: MyTheme.soniAccent),', 5),
        ('flutter/lib/common/widgets/toolbar.dart',
         'isMobile ? MyTheme.accent : null', 'isMobile ? MyTheme.soniAccent : null', 1),
        ('flutter/lib/common/widgets/chat_page.dart',
         '                          color: MyTheme.accent)\n', '                          color: MyTheme.soniAccent)\n', 1),
        ('flutter/lib/common/widgets/chat_page.dart',
         '                        color: MyTheme.accent,\n', '                        color: MyTheme.soniAccent,\n', 1),
        ('flutter/lib/common/widgets/dialog.dart',
         'color: MyTheme.lightTheme.primaryColor),',
         'color: isMobile\n'
         '                ? MyTheme.soniRed\n'
         '                : MyTheme.lightTheme.primaryColor),', 2),
        ('flutter/lib/common/widgets/chat_page.dart',
         '                              isOwnMessage ? MyTheme.accent : Colors.blueGrey,\n',
         '                              isOwnMessage\n'
         '                                  ? (isMobile ? MyTheme.soniRed : MyTheme.accent)\n'
         '                                  : Colors.blueGrey,\n', 1),
        # The switch in the red bar: the chosen side is the bright one.
        ('flutter/lib/mobile/pages/file_manager_page.dart',
         'activeBgColor: [MyTheme.idColor],\n'
         '            inactiveBgColor: Theme.of(context).brightness == Brightness.light\n'
         '                ? MyTheme.grayBg\n'
         '                : null,\n'
         '            inactiveFgColor: Theme.of(context).brightness == Brightness.light\n'
         '                ? Colors.black54\n'
         '                : null,\n'
         '            totalSwitches: 2,\n'
         '            minWidth: 100,\n',
         'activeBgColor: const [Colors.white],\n'
         '            activeFgColor: MyTheme.soniRed,\n'
         '            inactiveBgColor: Colors.black26,\n'
         '            inactiveFgColor: Colors.white,\n'
         '            totalSwitches: 2,\n'
         '            minWidth: 118,\n', 1),
        ('flutter/lib/mobile/pages/file_manager_page.dart',
         'color: MyTheme.accent50,', 'color: MyTheme.soniAccent.withOpacity(0.2),', 1),
        ('flutter/lib/mobile/pages/terminal_page.dart', '? Colors.blue\n', '? MyTheme.soniRed\n', 1),
        ('flutter/lib/mobile/pages/terminal_page.dart',
         '      bottom: _sysKeyboardHeight,\n      child: Container(\n        key: _keyboardKey,\n',
         '      // The keys stay above the bar that newer phones draw over the page.\n'
         '      bottom: _sysKeyboardHeight + MediaQuery.of(context).padding.bottom,\n'
         '      child: Container(\n        key: _keyboardKey,\n', 1),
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

// Everything Soni Desktop needs from the computer, asked in one place.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/consts.dart';
import 'package:flutter_hbb/models/platform_model.dart';
import 'package:get/get.dart';
import 'package:url_launcher/url_launcher.dart';

const _settingsPane =
    'x-apple.systempreferences:com.apple.preference.security?Privacy_';

enum _Need { screen, control, keyboard, microphone, service }

/// Mac: one list with every permission. The first start asks for each missing
/// one, one after the other. After that the list stays until all are on.
class SoniMacPermissions extends StatefulWidget {
  const SoniMacPermissions({Key? key}) : super(key: key);

  @override
  State<SoniMacPermissions> createState() => _SoniMacPermissionsState();
}

class _SoniMacPermissionsState extends State<SoniMacPermissions>
    with WidgetsBindingObserver {
  final Map<_Need, bool> _on = {};
  final Set<_Need> _asked = {};
  Timer? _timer;
  bool _busy = false;
  _Need? _waitingFor;
  DateTime _askedAt = DateTime.fromMillisecondsSinceEpoch(0);

  static const _names = {
    _Need.screen: 'Screen Recording',
    _Need.control: 'Accessibility',
    _Need.keyboard: 'Input Monitoring',
    _Need.microphone: 'Microphone',
    _Need.service: 'Background',
  };

  static const _reasons = {
    _Need.screen: 'So that others can see this screen',
    _Need.control: 'So that others can use mouse and keyboard here',
    _Need.keyboard: 'So that your keys reach the other computer',
    _Need.microphone: 'For voice calls',
    _Need.service:
        'A background service keeps this Mac reachable. Asks for the Mac password',
  };

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _check().then((_) {
      Future.delayed(const Duration(seconds: 2), _askNext);
    });
    _timer = Timer.periodic(const Duration(seconds: 2), (_) => _check());
  }

  @override
  void dispose() {
    _timer?.cancel();
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    super.didChangeAppLifecycleState(state);
    if (state != AppLifecycleState.resumed || _waitingFor == null) return;
    // Back from a question or from the System Settings.
    if (DateTime.now().difference(_askedAt).inMilliseconds < 900) return;
    _check().then((_) => _askNext());
  }

  bool get _serviceWanted => !mainGetBoolOptionSync(kOptionStopService);

  Future<void> _check() async {
    if (_busy) return;
    _busy = true;
    try {
      final before = Map<_Need, bool>.from(_on);
      _on[_Need.screen] = bind.mainIsCanScreenRecording(prompt: false);
      _on[_Need.control] = bind.mainIsProcessTrusted(prompt: false);
      _on[_Need.keyboard] = bind.mainIsCanInputMonitoring(prompt: false);
      _on[_Need.service] =
          !_serviceWanted || bind.mainIsInstalledDaemon(prompt: false);
      try {
        _on[_Need.microphone] =
            await osxCanRecordAudio() == PermissionAuthorizeType.authorized;
      } catch (_) {
        _on[_Need.microphone] = true;
      }
      if (!mounted) return;
      if (_Need.values.any((n) => before[n] != _on[n])) setState(() {});
      final waiting = _waitingFor;
      if (waiting != null && _on[waiting] == true) {
        _waitingFor = null;
        Future.delayed(const Duration(milliseconds: 800), _askNext);
      }
    } finally {
      _busy = false;
    }
  }

  // Each new version is a new app for macOS, so the questions come again once.
  String _askedKey(_Need need) => 'soni-asked-${need.name}';

  Future<void> _askNext() async {
    // macOS forgets permissions of an app that runs from the disk image.
    if (!mounted || !bind.mainIsInstalled()) return;
    final build = await bind.mainGetBuildDate();
    for (final need in _Need.values) {
      if (_on[need] == true || _asked.contains(need)) continue;
      _asked.add(need);
      final key = _askedKey(need);
      if (bind.mainGetLocalOption(key: key) == build) continue;
      await bind.mainSetLocalOption(key: key, value: build);
      await _ask(need, byHand: false);
      return;
    }
    _waitingFor = null;
  }

  Future<void> _ask(_Need need, {required bool byHand}) async {
    _askedAt = DateTime.now();
    _waitingFor = need;
    void open(String pane) => launchUrl(Uri.parse('$_settingsPane$pane'));
    switch (need) {
      case _Need.screen:
        bind.mainIsCanScreenRecording(prompt: true);
        // macOS shows its own question only once for each app. After that only
        // the settings page helps.
        if (byHand) open('ScreenCapture');
        break;
      case _Need.control:
        bind.mainIsProcessTrusted(prompt: true);
        if (byHand) open('Accessibility');
        break;
      case _Need.keyboard:
        bind.mainIsCanInputMonitoring(prompt: true);
        if (byHand) open('ListenEvent');
        break;
      case _Need.microphone:
        if (await osxCanRecordAudio() == PermissionAuthorizeType.undetermined) {
          await osxRequestAudio();
        } else if (byHand) {
          open('Microphone');
        }
        break;
      case _Need.service:
        bind.mainIsInstalledDaemon(prompt: true);
        break;
    }
  }

  Widget _row(_Need need) {
    final on = _on[need] == true;
    return Tooltip(
      message: _reasons[need]!,
      child: SizedBox(
        height: 30,
        child: Row(
          children: [
            Icon(on ? Icons.check_circle : Icons.radio_button_unchecked,
                size: 16, color: Colors.white),
            const SizedBox(width: 6),
            Expanded(
              child: Text(
                _names[need]!,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(
                    color: Colors.white.withOpacity(on ? 0.75 : 1),
                    fontSize: 12),
              ),
            ),
            if (!on && bind.mainIsInstalled())
              InkWell(
                borderRadius: BorderRadius.circular(9),
                onTap: () => _ask(need, byHand: true),
                child: Container(
                  padding:
                      const EdgeInsets.symmetric(horizontal: 9, vertical: 3),
                  decoration: BoxDecoration(
                    color: Colors.white,
                    borderRadius: BorderRadius.circular(9),
                  ),
                  child: const Text('Allow',
                      style: TextStyle(
                          color: Color(0xFFA80C0C),
                          fontSize: 11.5,
                          fontWeight: FontWeight.w600)),
                ),
              ),
          ],
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    if (_on.length < _Need.values.length || !_on.containsValue(false)) {
      return const SizedBox.shrink();
    }
    final done = _on.values.where((v) => v).length;
    return Container(
      margin: const EdgeInsets.only(top: 20),
      padding: const EdgeInsets.fromLTRB(12, 14, 10, 12),
      color: const Color(0xFFA80C0C),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text('Permissions ($done of ${_Need.values.length} on)',
                  style: const TextStyle(
                      color: Colors.white,
                      fontWeight: FontWeight.bold,
                      fontSize: 14))
              .marginOnly(bottom: 4),
          Text(
                  bind.mainIsInstalled()
                      ? 'Soni Desktop needs these on this Mac.'
                      : 'First drag Soni Desktop into the Applications folder '
                          'and open it there.',
                  style: const TextStyle(color: Colors.white, fontSize: 12))
              .marginOnly(bottom: 6),
          for (final need in _Need.values) _row(need),
        ],
      ),
    );
  }
}

/// Windows: what one press on "Accept and Install" allows.
class SoniInstallPermissions extends StatelessWidget {
  const SoniInstallPermissions({Key? key}) : super(key: key);

  static const _lines = [
    'Show and control the screen, also at the Windows sign-in screen',
    'Open PowerShell and move files for people who have the password',
    'Start together with Windows and pass the Windows firewall',
  ];

  @override
  Widget build(BuildContext context) => Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const Text('Installing allows Soni Desktop to:',
                  style: TextStyle(fontWeight: FontWeight.w600))
              .marginOnly(bottom: 5),
          for (final line in _lines)
            Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                const Icon(Icons.check_rounded,
                        size: 15, color: Color(0xFFA80C0C))
                    .marginOnly(right: 6),
                Text(line),
              ],
            ).marginOnly(bottom: 3),
          const Text('Windows asks you once. After that nothing else is needed.')
              .marginOnly(top: 3, bottom: 9),
        ],
      );
}

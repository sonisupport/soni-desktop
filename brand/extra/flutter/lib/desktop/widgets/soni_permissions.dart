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

/// What is in front on this Mac.
enum _Front { soni, other, question }

/// A question that waits for its answer.
class _Question {
  _Question(this.need, {this.patience = 20, this.page, this.seen = false});

  final _Need? need;

  /// How many seconds a slow Mac may take to show it.
  final int patience;

  /// macOS asks only once. After that only this page of its settings helps.
  String? page;

  bool seen;
  int seconds = 0;

  /// macOS has not told the answer yet. Only the microphone tells it.
  bool open = false;
}

/// Mac: one list with every permission. The first start asks for each missing
/// one, one after the other. After that the list stays until all are on.
class SoniMacPermissions extends StatefulWidget {
  const SoniMacPermissions({Key? key}) : super(key: key);

  @override
  State<SoniMacPermissions> createState() => _SoniMacPermissionsState();
}

class _SoniMacPermissionsState extends State<SoniMacPermissions> {
  final Map<_Need, bool> _on = {};
  final Set<_Need> _asked = {};
  Timer? _timer;
  _Question? _question;
  bool _microphoneAnswered = false;
  bool _busy = false;
  int _seconds = 0;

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

  static const _pages = {
    _Need.screen: 'ScreenCapture',
    _Need.control: 'Accessibility',
    _Need.keyboard: 'ListenEvent',
    _Need.microphone: 'Microphone',
  };

  @override
  void initState() {
    super.initState();
    _check();
    _timer = Timer.periodic(const Duration(seconds: 1), (_) => _everySecond());
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  // macOS tells an app nothing about its questions, so look every second.
  Future<void> _everySecond() async {
    if (_busy) return;
    _busy = true;
    try {
      _seconds++;
      final question = _question;
      // Everything is on: a look now and then is enough.
      final calm = question == null && !_on.containsValue(false);
      if (_seconds % (calm ? 30 : 2) == 0) await _check();
      if (question != null) {
        await _follow(question);
      } else if (_seconds == 3) {
        await _askNext();
      }
    } finally {
      _busy = false;
    }
  }

  Future<void> _check() async {
    final now = {
      _Need.screen: bind.mainIsCanScreenRecording(prompt: false),
      _Need.control: bind.mainIsProcessTrusted(prompt: false),
      _Need.keyboard: bind.mainIsCanInputMonitoring(prompt: false),
      _Need.microphone: true,
      _Need.service: mainGetBoolOptionSync(kOptionStopService) ||
          bind.mainIsInstalledDaemon(prompt: false),
    };
    try {
      final microphone = await osxCanRecordAudio();
      now[_Need.microphone] = microphone == PermissionAuthorizeType.authorized;
      _microphoneAnswered = microphone != PermissionAuthorizeType.undetermined;
    } catch (_) {}
    if (!mounted || _Need.values.every((n) => _on[n] == now[n])) return;
    setState(() => _on.addAll(now));
  }

  Future<_Front> _front() async {
    try {
      final n = await kMacOSPermChannel.invokeMethod<int>('soniInFront') ?? 0;
      return _Front.values[n];
    } catch (_) {
      return _Front.soni;
    }
  }

  // Each new version is a new app for macOS, so the questions come again once.
  String _askedKey(_Need need) => 'soni-asked-${need.name}';

  /// Waits until the question is answered. Two questions at the same time
  /// would cover each other.
  Future<void> _follow(_Question question) async {
    question.seconds++;
    final front = await _front();
    if (!mounted || !identical(question, _question)) return;
    if (front == _Front.question) {
      question.seen = true;
      return;
    }
    final need = question.need;
    if (_on[need] != true) {
      // The person is in the System Settings or does something else.
      if (front == _Front.other) return;
      if (question.open && question.seconds < 120) return;
      if (!question.seen) {
        final page = question.page;
        if (page != null && question.seconds >= 3) {
          question.page = null;
          launchUrl(Uri.parse('$_settingsPane$page')).catchError((_) => false);
        }
        if (question.seconds < question.patience) return;
      }
    }
    _question = null;
    // Only now: when macOS ends the app for the new permission, the person
    // has not answered the next question yet.
    if (need != null) {
      await bind.mainSetLocalOption(
          key: _askedKey(need), value: await bind.mainGetBuildDate());
    }
    await _askNext();
  }

  Future<void> _askNext() async {
    // macOS forgets permissions of an app that runs from the disk image.
    if (!mounted || !bind.mainIsInstalled()) return;
    final front = await _front();
    final build = await bind.mainGetBuildDate();
    if (!mounted || _question != null) return;
    if (front == _Front.question) {
      _question = _Question(null, seen: true);
      return;
    }
    if (_on[_Need.screen] == true && _recordIsDue(build)) {
      await bind.mainSetLocalOption(
          key: _recordedKey,
          value: '$build|${DateTime.now().millisecondsSinceEpoch}');
      _question = _Question(null, patience: 15);
      bind.mainIsCanScreenRecording(prompt: true);
      return;
    }
    for (final need in _Need.values) {
      if (_on[need] == true || _asked.contains(need)) continue;
      // Accessibility brings Input Monitoring along.
      if (need == _Need.keyboard && _on[_Need.control] != true) continue;
      if (need == _Need.microphone && _microphoneAnswered) continue;
      if (bind.mainGetLocalOption(key: _askedKey(need)) == build) continue;
      _asked.add(need);
      _ask(need, byHand: false);
      return;
    }
    // Looks for computers in the same office. macOS asks once whether that is
    // allowed.
    if (bind.mainGetLocalOption(key: _nearbyKey) == build) return;
    await bind.mainSetLocalOption(key: _nearbyKey, value: build);
    bind.mainDiscover();
  }

  static const _nearbyKey = 'soni-asked-nearby';
  static const _recordedKey = 'soni-recorded';

  /// From version 15 on macOS asks a second time when the screen is really
  /// recorded, and again about once a month. That would be the moment when a
  /// helper connects and maybe nobody sits here. So record it once now.
  bool _recordIsDue(String build) {
    final last = bind.mainGetLocalOption(key: _recordedKey).split('|');
    if (last.first != build) return true;
    final age = DateTime.now().millisecondsSinceEpoch -
        (int.tryParse(last.last) ?? 0);
    return age.abs() > const Duration(days: 31).inMilliseconds;
  }

  void _ask(_Need need, {required bool byHand}) {
    if (need == _Need.keyboard && _on[_Need.control] != true) {
      need = _Need.control;
    }
    final question = _Question(need, page: byHand ? _pages[need] : null);
    _question = question;
    switch (need) {
      case _Need.screen:
        bind.mainIsCanScreenRecording(prompt: true);
        break;
      case _Need.control:
        bind.mainIsProcessTrusted(prompt: true);
        break;
      case _Need.keyboard:
        bind.mainIsCanInputMonitoring(prompt: true);
        break;
      case _Need.microphone:
        question.open = true;
        osxRequestAudio()
            .catchError((_) => false)
            .whenComplete(() => question.open = false);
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

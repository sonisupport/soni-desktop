// The lock of the phone app.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:get/get.dart';
import 'package:wakelock_plus/wakelock_plus.dart';

import '../common.dart';
import '../models/platform_model.dart';
import 'soni_phone.dart';
import 'soni_rules.dart';
import 'soni_used.dart';

const _kLastUse = 'soni-last-use';
const _kPhone = MethodChannel('soni_lock');

/// Lies around the whole app. After five minutes without use it covers
/// everything until the phone has seen its owner: fingerprint, face or code.
/// An open visit stays open behind it.
class SoniLock extends StatefulWidget {
  const SoniLock({Key? key, required this.child}) : super(key: key);
  final Widget child;

  @override
  State<SoniLock> createState() => _SoniLockState();
}

class _SoniLockState extends State<SoniLock> with WidgetsBindingObserver {
  var _locked = false;
  var _asking = false;
  var _asked = false;
  var _noScreenLock = false;
  var _last = 0;
  var _stored = 0;
  Timer? _clock;
  Worker? _person;

  bool get _signedIn =>
      bind.mainGetLocalOption(key: 'access_token').isNotEmpty;

  @override
  void initState() {
    super.initState();
    soniOnUse = _used;
    WidgetsBinding.instance.addObserver(this);
    HardwareKeyboard.instance.addHandler(_key);
    final before = bind.mainGetLocalOption(key: _kLastUse);
    _last = int.tryParse(before) ?? 0;
    _locked = _signedIn && soniTooLongAgo(before, DateTime.now());
    _clock = Timer.periodic(const Duration(seconds: 10), (_) => _look());
    _person = ever(gFFI.userModel.userName, (String name) {
      if (name.isNotEmpty) _checkPhone();
    });
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (_signedIn) _checkPhone();
      if (_locked) _ask();
    });
  }

  @override
  void dispose() {
    soniOnUse = null;
    _clock?.cancel();
    _person?.dispose();
    HardwareKeyboard.instance.removeHandler(_key);
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  bool _key(KeyEvent event) {
    _used();
    return _locked;
  }

  void _used() {
    if (_locked) return;
    final now = DateTime.now().millisecondsSinceEpoch;
    _last = now;
    if ((now - _stored).abs() > 15000) _store();
  }

  void _store() {
    _stored = _last;
    bind.mainSetLocalOption(key: _kLastUse, value: '$_last');
  }

  /// Locks when it is time. Nothing to lock while nobody is signed in.
  void _look() {
    if (_locked || !_signedIn) return;
    if (soniTooLongAgo('$_last', DateTime.now())) _cover();
  }

  void _cover() {
    FocusManager.instance.primaryFocus?.unfocus();
    SystemChannels.textInput.invokeMethod('TextInput.hide');
    // The screen may go dark by itself again, also during a visit.
    WakelockPlus.disable();
    if (mounted) {
      setState(() {
        _locked = true;
        _asked = false;
      });
    }
  }

  void _uncover() {
    _last = DateTime.now().millisecondsSinceEpoch;
    _store();
    if (gFFI.id.isNotEmpty) WakelockPlus.enable();
    if (mounted) {
      setState(() {
        _locked = false;
        _noScreenLock = false;
      });
    }
  }

  /// A phone without a code, fingerprint or face cannot protect the app.
  Future<bool> _checkPhone() async {
    final ready = await _call('ready');
    if (!mounted || !_signedIn) return ready;
    if (ready) {
      if (_noScreenLock) setState(() => _noScreenLock = false);
    } else {
      _cover();
      setState(() => _noScreenLock = true);
    }
    return ready;
  }

  Future<bool> _call(String what, [Object? more]) async {
    try {
      return await _kPhone.invokeMethod<bool>(what, more) ?? false;
    } catch (e) {
      debugPrint('Screen lock: $e');
      return false;
    }
  }

  Future<void> _ask() async {
    if (_asking) return;
    if (!_signedIn) {
      _uncover();
      return;
    }
    _asking = true;
    _asked = true;
    try {
      if (await _checkPhone() && await _call('ask', 'Unlock Soni Desktop')) {
        _uncover();
      }
    } finally {
      _asking = false;
    }
  }

  Future<void> _signOut() async {
    globalKey.currentState?.popUntil((route) => route.isFirst);
    await gFFI.userModel.logOut();
    _uncover();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) {
      _look();
      if (_noScreenLock) {
        _checkPhone().then((ready) {
          if (ready && _locked) _ask();
        });
      } else if (_locked && !_asked) {
        _ask();
      }
    } else if (state == AppLifecycleState.paused && !_locked) {
      _store();
    }
  }

  /// "Back" does nothing while the app is locked.
  @override
  Future<bool> didPopRoute() async => _locked;

  @override
  Widget build(BuildContext context) => Directionality(
        textDirection: TextDirection.ltr,
        child: Listener(
          behavior: HitTestBehavior.translucent,
          onPointerDown: (_) => _used(),
          onPointerMove: (_) => _used(),
          onPointerSignal: (_) => _used(),
          child: Stack(
            fit: StackFit.expand,
            children: [
              ExcludeSemantics(
                excluding: _locked,
                child: ExcludeFocus(
                  excluding: _locked,
                  child:
                      AbsorbPointer(absorbing: _locked, child: widget.child),
                ),
              ),
              if (_locked) _lockPage(context),
            ],
          ),
        ),
      );

  Widget _lockPage(BuildContext context) => MediaQuery.fromView(
        view: View.of(context),
        child: Builder(builder: (context) {
          final mode = MyTheme.getThemeModePreference();
          final dark = mode == ThemeMode.dark ||
              (mode == ThemeMode.system &&
                  MediaQuery.platformBrightnessOf(context) == Brightness.dark);
          return Theme(
            data: dark ? MyTheme.darkTheme : MyTheme.lightTheme,
            child: Builder(
                builder: (context) =>
                    SoniBars(soniCard(context), child: _page(context))),
          );
        }),
      );

  Widget _page(BuildContext context) {
    final words = _noScreenLock
        ? 'Soni Desktop needs a phone with a screen lock. Set a code, a fingerprint '
            'or your face in the settings of this phone, then come back.'
        : 'Unlock with your fingerprint, your face or the code of this phone.';
    return Material(
      color: soniCard(context),
      child: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(28),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 360),
              child: Column(
                children: [
                  const SoniSign(64),
                  const SizedBox(height: 20),
                  Text(
                      _noScreenLock
                          ? 'This phone has no screen lock'
                          : 'Soni Desktop is locked',
                      textAlign: TextAlign.center,
                      style: const TextStyle(
                          fontSize: 22, fontWeight: FontWeight.w600)),
                  const SizedBox(height: 8),
                  Text(words,
                      textAlign: TextAlign.center,
                      style: TextStyle(
                          fontSize: 15,
                          height: 1.4,
                          color: soniSoft(context))),
                  const SizedBox(height: 26),
                  SoniButton(_noScreenLock ? 'Open phone settings' : 'Unlock',
                      onPressed: _noScreenLock ? () => _call('settings') : _ask),
                  const SizedBox(height: 8),
                  TextButton(
                    onPressed: _signOut,
                    child: Text('Sign out',
                        style:
                            TextStyle(fontSize: 15, color: soniRed(context))),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

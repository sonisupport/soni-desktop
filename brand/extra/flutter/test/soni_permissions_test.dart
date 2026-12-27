// The permissions of a Mac: one question after the other, on a pretended Mac.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/desktop/widgets/soni_permissions.dart';
import 'package:flutter_hbb/generated_bridge.dart';
import 'package:flutter_hbb/models/platform_model.dart';
import 'package:flutter_test/flutter_test.dart';

/// Shows its questions like macOS does. The tests are the person.
class _Mac extends Fake implements SonidesktopImpl {
  String build = '2026-12-27';
  bool installed = true;

  /// The permissions that are on.
  final on = <String>{};

  /// macOS asks these only once.
  final once = <String>{};
  final saved = <String, String>{};

  /// Every question that came on the screen.
  final shown = <String>[];
  final pages = <String>[];
  String? open;
  bool inFront = true;
  int slow = 1;
  int twoAtOnce = 0;
  int looks = 0;
  Completer<bool>? _microphone;

  void _ask(String what) => Timer(Duration(seconds: slow), () {
        if (open != null) twoAtOnce++;
        shown.add(what);
        open = what;
      });

  void deny() => _answer(false);
  void allow() => _answer(true);

  void _answer(bool yes) {
    final what = open!;
    open = null;
    if (yes) on.add(what);
    if (what == 'microphone') _microphone!.complete(yes);
  }

  void openSettings() {
    open = null;
    inFront = false;
  }

  /// The switch of Accessibility counts for Input Monitoring too.
  void switchOn(String what) =>
      on.addAll([what, if (what == 'control') 'keyboard']);

  Future<Object?> channel(MethodCall call) async {
    switch (call.method) {
      case 'soniInFront':
        return open != null ? 2 : (inFront ? 0 : 1);
      case 'canRecordAudio':
        if (on.contains('microphone')) return 1;
        return once.contains('microphone') ? -1 : 0;
      case 'requestRecordAudio':
        if (!once.add('microphone')) return on.contains('microphone');
        _ask('microphone');
        return (_microphone = Completer<bool>()).future;
    }
    return null;
  }

  @override
  bool mainIsCanScreenRecording({required bool prompt, dynamic hint}) {
    final yes = on.contains('screen');
    final what = yes ? 'recording' : 'screen';
    if (prompt && !on.contains(what) && once.add(what)) _ask(what);
    return yes;
  }

  @override
  bool mainIsProcessTrusted({required bool prompt, dynamic hint}) {
    if (prompt && !on.contains('control')) _ask('control');
    return on.contains('control');
  }

  @override
  bool mainIsCanInputMonitoring({required bool prompt, dynamic hint}) {
    if (prompt) shown.add('keyboard');
    return on.contains('keyboard');
  }

  @override
  bool mainIsInstalledDaemon({required bool prompt, dynamic hint}) {
    if (prompt) _ask('service');
    return on.contains('service');
  }

  @override
  bool mainIsInstalled({dynamic hint}) => installed;

  @override
  Future<String> mainGetBuildDate({dynamic hint}) async => build;

  @override
  Future<void> mainDiscover({dynamic hint}) async => looks++;

  @override
  String mainGetOptionSync({required String key, dynamic hint}) => '';

  @override
  String mainGetLocalOption({required String key, dynamic hint}) =>
      saved[key] ?? '';

  @override
  Future<void> mainSetLocalOption(
          {required String key, required String value, dynamic hint}) async =>
      saved[key] = value;
}

void main() {
  late _Mac mac;

  Future<void> wait(WidgetTester tester, int seconds) async {
    for (var i = 0; i < seconds; i++) {
      await tester.pump(const Duration(seconds: 1));
    }
  }

  Future<void> start(WidgetTester tester) => tester.pumpWidget(MaterialApp(
      home: Material(
          child: SizedBox(
              width: 200, child: SoniMacPermissions(key: UniqueKey())))));

  Future<void> quit(WidgetTester tester) =>
      tester.pumpWidget(const SizedBox.shrink());

  /// Waits for the next question and says which one it is.
  Future<String?> next(WidgetTester tester, [int seconds = 60]) async {
    for (var i = 0; i < seconds && mac.open == null; i++) {
      await wait(tester, 1);
    }
    return mac.open;
  }

  setUp(() {
    isTest = true;
    mac = _Mac();
    platformFFI.setBindingForTesting(mac);
    final messenger =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(kMacOSPermChannel, mac.channel);
    messenger.setMockMethodCallHandler(
        const MethodChannel('plugins.flutter.io/url_launcher'), (call) async {
      mac.pages.add('${(call.arguments as Map)['url']}'.split('Privacy_').last);
      mac.inFront = false;
      return true;
    });
  });

  testWidgets('every question comes once, also after Deny', (tester) async {
    await start(tester);
    for (final what in ['screen', 'control', 'microphone', 'service']) {
      expect(mac.looks, 0);
      expect(await next(tester), what);
      await wait(tester, 7);
      mac.deny();
    }
    await wait(tester, 90);
    expect(mac.shown, ['screen', 'control', 'microphone', 'service']);
    expect(mac.looks, 1);
    expect(find.text('Permissions (0 of 5 on)'), findsOneWidget);

    // The next start asks nothing.
    await quit(tester);
    await start(tester);
    await wait(tester, 90);
    expect(mac.shown.length, 4);
    expect(mac.looks, 1);

    // A new version asks again. The answer about the microphone stays.
    await quit(tester);
    mac
      ..build = '2027-01-15'
      ..once.remove('screen');
    await start(tester);
    for (final what in ['screen', 'control', 'service']) {
      expect(await next(tester), what);
      mac.deny();
    }
    await wait(tester, 60);
    expect(mac.shown.length, 7);
    expect(mac.looks, 2);
    expect(mac.twoAtOnce, 0);
    await quit(tester);
  });

  testWidgets('with every permission on the list goes away', (tester) async {
    await start(tester);
    expect(await next(tester), 'screen');
    mac.openSettings();
    await wait(tester, 40);
    expect(mac.open, null, reason: 'the person is still in the settings');
    mac.switchOn('screen');
    expect(await next(tester, 5), 'recording');
    mac.allow();
    // Still in the settings: the next question comes on top of them.
    mac.inFront = true;
    expect(await next(tester), 'control');
    expect(find.text('Permissions (1 of 5 on)'), findsOneWidget);
    mac.openSettings();
    await wait(tester, 3);
    mac.switchOn('control');
    expect(await next(tester, 5), 'microphone');
    expect(find.text('Permissions (3 of 5 on)'), findsOneWidget);
    mac.inFront = true;
    mac.allow();
    expect(await next(tester), 'service');
    mac.allow();
    await wait(tester, 5);
    expect(find.textContaining('Permissions'), findsNothing);
    expect(mac.looks, 1);
    expect(mac.shown,
        ['screen', 'recording', 'control', 'microphone', 'service']);

    // A permission that is taken away later shows the list again.
    mac.on.remove('control');
    await wait(tester, 31);
    expect(find.text('Permissions (4 of 5 on)'), findsOneWidget);
    await quit(tester);
  });

  testWidgets('back from the settings without a change', (tester) async {
    await start(tester);
    expect(await next(tester), 'screen');
    mac.openSettings();
    await wait(tester, 60);
    expect(mac.open, null);
    mac.inFront = true;
    expect(await next(tester, 5), 'control');
    await quit(tester);
  });

  testWidgets('macOS starts the app again for the screen', (tester) async {
    await start(tester);
    expect(await next(tester), 'screen');
    mac.openSettings();
    await wait(tester, 5);
    await quit(tester);
    mac.switchOn('screen');
    await start(tester);
    expect(await next(tester), 'recording');
    mac.allow();
    mac.inFront = true;
    expect(await next(tester), 'control');

    // Ended while a question was open: it comes again.
    mac.open = null;
    await quit(tester);
    await start(tester);
    expect(await next(tester), 'control');
    expect(mac.shown.where((what) => what == 'recording').length, 1);
    expect(mac.twoAtOnce, 0);
    await quit(tester);
  });

  testWidgets('a slow Mac gets the time it needs', (tester) async {
    mac.slow = 14;
    await start(tester);
    for (final what in ['screen', 'control', 'microphone', 'service']) {
      expect(await next(tester), what);
      await wait(tester, 30);
      mac.deny();
    }
    await wait(tester, 60);
    expect(mac.shown.length, 4);
    expect(mac.twoAtOnce, 0);
    await quit(tester);
  });

  testWidgets('a question of another program is waited for', (tester) async {
    mac.open = 'something else';
    await start(tester);
    await wait(tester, 60);
    expect(mac.shown, isEmpty);
    mac.open = null;
    expect(await next(tester, 5), 'screen');
    await quit(tester);
  });

  testWidgets('everything is on: quiet, but the recording once a month',
      (tester) async {
    mac.on.addAll(
        ['screen', 'recording', 'control', 'keyboard', 'microphone', 'service']);
    await start(tester);
    await wait(tester, 90);
    expect(mac.shown, isEmpty);
    expect(find.textContaining('Permissions'), findsNothing);
    expect(mac.looks, 1);

    // macOS forgets its second answer after a month.
    mac.on.remove('recording');
    await quit(tester);
    await start(tester);
    await wait(tester, 60);
    expect(mac.shown, isEmpty);
    await quit(tester);
    final old = DateTime.now().subtract(const Duration(days: 32));
    mac.saved['soni-recorded'] = '${mac.build}|${old.millisecondsSinceEpoch}';
    await start(tester);
    expect(await next(tester), 'recording');
    await quit(tester);
  });

  testWidgets('"Allow" opens the page of the settings that helps',
      (tester) async {
    for (final need in ['screen', 'control', 'microphone', 'service']) {
      mac.saved['soni-asked-$need'] = mac.build;
    }
    mac.once.addAll(['screen', 'microphone']);
    await start(tester);
    await wait(tester, 10);
    expect(mac.shown, isEmpty);
    expect(find.text('Allow'), findsNWidgets(5));

    // macOS does not ask about the screen again, so its page opens.
    await tester.tap(find.text('Allow').at(0));
    await wait(tester, 5);
    expect(mac.shown, isEmpty);
    expect(mac.pages, ['ScreenCapture']);
    mac.inFront = true;
    await wait(tester, 25);

    // Input Monitoring comes with Accessibility. There macOS asks itself.
    await tester.tap(find.text('Allow').at(2));
    await wait(tester, 10);
    expect(mac.shown, ['control']);
    expect(mac.pages, ['ScreenCapture']);
    mac.deny();
    await wait(tester, 5);

    await tester.tap(find.text('Allow').at(3));
    await wait(tester, 5);
    expect(mac.pages, ['ScreenCapture', 'Microphone']);
    mac.inFront = true;
    await wait(tester, 25);

    await tester.tap(find.text('Allow').at(4));
    await wait(tester, 5);
    expect(mac.open, 'service');
    mac.allow();
    await wait(tester, 5);
    expect(find.text('Allow'), findsNWidgets(4));
    expect(mac.shown, ['control', 'service']);
    await quit(tester);
  });

  testWidgets('from the disk image it asks nothing', (tester) async {
    mac.installed = false;
    await start(tester);
    await wait(tester, 60);
    expect(mac.shown, isEmpty);
    expect(mac.looks, 0);
    expect(find.text('Allow'), findsNothing);
    expect(find.textContaining('Applications folder'), findsOneWidget);
    await quit(tester);
  });
}

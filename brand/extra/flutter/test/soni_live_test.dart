// The live light of the main window, the dots on the cards, and the message
// with the button Retry.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/common/widgets/soni_dot.dart';
import 'package:flutter_hbb/consts.dart';
import 'package:flutter_hbb/desktop/widgets/soni_live.dart';
import 'package:flutter_hbb/desktop/widgets/tabbar_widget.dart';
import 'package:flutter_hbb/generated_bridge.dart';
import 'package:flutter_hbb/models/model.dart';
import 'package:flutter_hbb/models/platform_model.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:get/get.dart';
import 'package:uuid/uuid.dart';

class _Bridge extends Fake implements SonidesktopImpl {
  Map<String, dynamic> status = {};
  bool off = false;
  bool broken = false;

  @override
  Future<String> mainGetConnectStatus({dynamic hint}) async =>
      broken ? throw 'no answer' : jsonEncode(status);

  @override
  Future<String> mainGetOption({required String key, dynamic hint}) async =>
      key == kOptionStopService && off ? 'Y' : '';

  @override
  String mainGetLocalOption({required String key, dynamic hint}) => '';

  @override
  String translate(
          {required String name, required String locale, dynamic hint}) =>
      name;
}

class _Session extends Fake implements FFI {
  @override
  final sessionId = Uuid().v4obj();
}

void main() {
  final bridge = _Bridge();
  var closed = 0;

  setUpAll(() {
    isTest = true;
    platformFFI.setBindingForTesting(bridge);
    final tabs = DesktopTabController(tabType: DesktopTabType.terminal);
    tabs.onCloseWindow = () async => closed++;
    Get.put<DesktopTabController>(tabs);
  });

  Color dot(WidgetTester tester, String key) => tester
      .widget<CircleAvatar>(find.descendant(
          of: find.byKey(Key(key)), matching: find.byType(CircleAvatar)))
      .backgroundColor!;
  String tip(WidgetTester tester, String key) => tester
      .widget<Tooltip>(find.descendant(
          of: find.byKey(Key(key)), matching: find.byType(Tooltip)))
      .message!;

  const green = Colors.green;
  const grey = Color(0xFF8A8F94);

  Future<void> show(WidgetTester tester) => tester.pumpWidget(MaterialApp(
        navigatorKey: globalKey,
        home: Scaffold(
          body: Column(children: [
            const MainLive(),
            SizedBox(key: const Key('on'), child: onlineDot(8, true)),
            SizedBox(key: const Key('off'), child: onlineDot(8, false)),
          ]),
        ),
      ));

  // The light reads once a second.
  Future<void> wait(WidgetTester tester, int seconds) async {
    for (var i = 0; i < seconds; i++) {
      await tester.pump(const Duration(seconds: 1));
      await tester.pump();
    }
  }

  testWidgets('light and dots follow the answers of the server',
      (tester) async {
    bridge
      ..off = false
      ..broken = false
      ..status = {'status_num': 1, 'latency_ms': 34, 'seen_ms': 900};
    await show(tester);
    await wait(tester, 2);
    expect(find.text('Connected · 34 ms'), findsOneWidget);
    expect(dot(tester, 'on'), green);
    expect(dot(tester, 'off'), kColorWarn);
    expect(tip(tester, 'on'), 'Online');
    expect(tip(tester, 'off'), 'Offline');

    // No answer for longer than nine seconds: nobody knows what is online now.
    bridge.status = {'status_num': 1, 'latency_ms': 34, 'seen_ms': 9500};
    await wait(tester, 2);
    expect(find.text('Connecting'), findsOneWidget);
    expect(dot(tester, 'on'), grey);
    expect(dot(tester, 'off'), grey);
    expect(tip(tester, 'on'), contains('Not known'));

    // The service says so itself.
    bridge.status = {'status_num': -1, 'latency_ms': 0, 'seen_ms': 30000};
    await wait(tester, 2);
    expect(find.text('Not connected'), findsOneWidget);
    expect(dot(tester, 'on'), grey);

    // Back again.
    bridge.status = {'status_num': 1, 'latency_ms': 41, 'seen_ms': 20};
    await wait(tester, 2);
    expect(find.text('Connected · 41 ms'), findsOneWidget);
    expect(dot(tester, 'on'), green);
    expect(dot(tester, 'off'), kColorWarn);
  });

  testWidgets('with the service off the dots stay true', (tester) async {
    bridge
      ..off = true
      ..broken = false
      ..status = {'status_num': 0, 'latency_ms': 0, 'seen_ms': -1};
    await show(tester);
    await wait(tester, 2);
    expect(find.text('Switched off'), findsOneWidget);
    expect(dot(tester, 'on'), green);
    bridge.off = false;
  });

  testWidgets('a light that cannot be read is no crash', (tester) async {
    bridge.broken = true;
    await show(tester);
    await wait(tester, 3);
    expect(tester.takeException(), isNull);
    bridge.broken = false;
  });

  testWidgets('Close and Retry come instead of the box before',
      (tester) async {
    closed = 0;
    await tester.pumpWidget(
        MaterialApp(navigatorKey: globalKey, home: const Scaffold()));
    final session = _Session();
    final model = FfiModel(WeakReference(session));
    final messages = OverlayDialogManager();
    messages.showLoading('Connecting...', onCancel: () {});
    await tester.pump(const Duration(milliseconds: 100));
    expect(find.text('Connecting...'), findsOneWidget);
    model.showRelayHintDialog(session.sessionId, 'error', 'Connection Error',
        'Remote desktop is offline', messages, '123456789');
    await tester.pump(const Duration(milliseconds: 100));
    expect(find.text('Connecting...'), findsNothing);
    expect(find.text('Retry'), findsOneWidget);
    expect(find.text('Connect via relay'), findsNothing);
    await tester.tap(find.text('Close'));
    await tester.pump(const Duration(seconds: 1));
    expect(find.text('Retry'), findsNothing);
    expect(closed, 1);
  });
}
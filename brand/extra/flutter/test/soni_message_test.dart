// The message while a lost connection is tried again: Enter must not close the
// window, because the message can show up while a person types.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/desktop/widgets/tabbar_widget.dart';
import 'package:flutter_hbb/generated_bridge.dart';
import 'package:flutter_hbb/models/platform_model.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:get/get.dart';
import 'package:uuid/uuid.dart';

class _Bridge extends Fake implements SonidesktopImpl {
  @override
  String translate(
          {required String name, required String locale, dynamic hint}) =>
      name;
}

void main() {
  final session = Uuid().v4obj();
  final messages = OverlayDialogManager();
  var tries = 0;
  var closed = 0;

  setUpAll(() {
    isTest = true;
    platformFFI.setBindingForTesting(_Bridge());
    final tabs = DesktopTabController(tabType: DesktopTabType.terminal);
    tabs.onCloseWindow = () async => closed++;
    Get.put<DesktopTabController>(tabs);
  });

  Future<void> show(WidgetTester tester,
      {String type = 'error',
      String title = 'Connection Error',
      bool triesAgain = true}) async {
    tries = 0;
    closed = 0;
    await tester.pumpWidget(MaterialApp(
      navigatorKey: globalKey,
      home: const Scaffold(),
    ));
    msgBox(session, type, title, 'The connection was cut.', '', messages,
        reconnect: triesAgain ? (_, __, relay) => tries++ : null,
        reconnectTimeout: triesAgain ? 8 : null);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));
  }

  Future<void> leave(WidgetTester tester) async {
    messages.dismissAll();
    await tester.pump(const Duration(seconds: 1));
  }

  bool filled(WidgetTester tester, String label) => tester.any(
      find.ancestor(of: find.text(label), matching: find.byType(ElevatedButton)));

  testWidgets('the two buttons', (tester) async {
    await show(tester);
    expect(find.text('OK'), findsNothing);
    expect(filled(tester, 'Close'), isFalse);
    expect(filled(tester, 'Reconnect (8s)'), isTrue);
    expect(tester.getCenter(find.text('Close')).dx,
        lessThan(tester.getCenter(find.text('Reconnect (8s)')).dx));
    await tester.pump(const Duration(seconds: 3));
    expect(find.text('Reconnect (5s)'), findsOneWidget);
    expect(tries, 0);
    expect(closed, 0);
    await leave(tester);
  });

  for (final key in [LogicalKeyboardKey.enter, LogicalKeyboardKey.numpadEnter]) {
    testWidgets('${key.debugName} tries again once and does not close',
        (tester) async {
      await show(tester);
      for (var i = 0; i < 3; i++) {
        await tester.sendKeyEvent(key);
        await tester.pump();
      }
      expect(tries, 1);
      expect(closed, 0);
      await leave(tester);
    });
  }

  testWidgets('Reconnect tries again once', (tester) async {
    await show(tester);
    await tester.tap(find.text('Reconnect (8s)'));
    await tester.pump();
    await tester.tap(find.text('Reconnect (8s)'), warnIfMissed: false);
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pump();
    expect(tries, 1);
    expect(closed, 0);
    await leave(tester);
  });

  testWidgets('Close closes the window', (tester) async {
    await show(tester);
    await tester.tap(find.text('Close'));
    await tester.pump(const Duration(seconds: 1));
    expect(closed, 1);
    expect(tries, 0);
    expect(find.text('Close'), findsNothing);
  });

  testWidgets('a message without another try keeps OK and Enter',
      (tester) async {
    await show(tester, triesAgain: false);
    expect(find.text('Close'), findsNothing);
    expect(filled(tester, 'OK'), isTrue);
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pump(const Duration(seconds: 1));
    expect(closed, 1);
    expect(find.text('OK'), findsNothing);
  });

  testWidgets('other messages are as before', (tester) async {
    await show(tester, type: 'info', title: 'Prompt');
    expect(filled(tester, 'OK'), isTrue);
    expect(filled(tester, 'Cancel'), isFalse);
    expect(find.textContaining('Reconnect'), findsNothing);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump(const Duration(seconds: 1));
    expect(find.text('OK'), findsNothing);
    expect(closed, 0);
  });
}
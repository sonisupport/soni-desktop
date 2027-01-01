import 'package:flutter/material.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/common/widgets/soni_windows.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  late List<String> sent;
  late SoniWindows windows;

  Future<void> visit(WidgetTester tester) async {
    sent = [];
    windows = SoniWindows(send: (order) async => sent.add(order));
    await tester.pumpWidget(
        MaterialApp(navigatorKey: globalKey, home: const SizedBox()));
  }

  /// What stands in the note after the other computer said [told].
  Future<String?> said(WidgetTester tester, String told) async {
    windows.told(told);
    await tester.pump();
    final texts = tester.widgetList<Text>(find.byType(Text));
    return texts.isEmpty ? null : texts.first.data;
  }

  final back = find.text('Put them back');

  testWidgets('one press brings them, the next one puts them back',
      (tester) async {
    await visit(tester);
    windows.bring(1);
    expect(sent, ['windows 1']);
    expect(await said(tester, '1 7 0 7'), '7 windows came to screen 2.');

    await tester.tap(back);
    expect(sent.last, 'windows back');
    expect(await said(tester, 'back 7'),
        'The windows are back in their places.');
    expect(back, findsNothing);

    await tester.pump(const Duration(seconds: 7));
    expect(find.byType(Text), findsNothing);
  });

  testWidgets('it counts in whole sentences', (tester) async {
    await visit(tester);
    for (final (told, words, button) in [
      ('0 1 0 1', '1 window came to screen 1.', true),
      ('0 0 0 7', 'All windows are on screen 1 already.', true),
      ('0 0 0 0', 'All windows are on screen 1 already.', false),
      (
        '0 3 1 3',
        '3 windows came to screen 1. One stayed, it fills a screen of its own.',
        true
      ),
      (
        '0 0 2 0',
        'All other windows are on screen 1 already. '
            '2 stayed, each fills a screen of its own.',
        false
      ),
      (
        'no',
        'In this visit you can only watch, so the windows stay where they are.',
        false
      ),
    ]) {
      windows.bring(0);
      expect(await said(tester, told), words);
      expect(back, button ? findsOneWidget : findsNothing);
    }
    windows.gone();
    await tester.pump();
    expect(find.byType(Text), findsNothing);
  });

  testWidgets('only the window that asked says a word', (tester) async {
    await visit(tester);
    expect(await said(tester, '1 7 0 7'), isNull);

    // Two presses in a row are one question, and an older answer is not the one it waits for.
    windows.bring(1);
    windows.bring(1);
    windows.bring(2);
    expect(sent, ['windows 1', 'windows 2']);
    expect(await said(tester, '1 7 0 7'), isNull);
    expect(await said(tester, '2 7 0 7'), '7 windows came to screen 3.');
    windows.gone();
  });

  testWidgets('with all screens in one picture the other computer picks one',
      (tester) async {
    await visit(tester);
    windows.bring(-1);
    expect(sent, ['windows here']);
    expect(await said(tester, '3 2 0 2'), '2 windows came to screen 4.');
    windows.gone();
  });

  testWidgets('no answer is said too', (tester) async {
    await visit(tester);
    windows.bring(0);
    await tester.pump(const Duration(seconds: 6));
    expect(find.text('The other computer does not answer.'), findsOneWidget);
    // Too late, and the next press asks again.
    expect(await said(tester, '0 7 0 7'),
        'The other computer does not answer.');
    windows.bring(0);
    expect(sent, ['windows 0', 'windows 0']);
    windows.gone();
  });

  test('the button says why it is gray', () {
    String? why(String platform, String version) =>
        SoniWindows.why(platform: platform, version: version);
    expect(why('Windows', '1.6.0'), isNull);
    expect(why('Windows', '1.5.9'), endsWith('It has 1.5.9.'));
    expect(why('Mac OS', '1.6.0'),
        'Bringing all windows to one screen works on Windows computers.');
    expect(SoniWindows.label(1), 'Bring all windows to screen 2');
    expect(SoniWindows.label(-1), contains('the screen you work on'));
  });
}

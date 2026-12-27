// Tests for the new command line after a lost connection.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'package:flutter/material.dart';
import 'package:flutter_hbb/common/widgets/soni_new_shell.dart';
import 'package:flutter_hbb/models/model.dart';
import 'package:flutter_hbb/models/terminal_model.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:xterm/xterm.dart';

class _FakeFFI implements FFI {
  @override
  String id = 'test-peer';

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

// Everything a program can switch on in the window.
Map<String, Object> modes(Terminal t) => {
      'own screen': t.isUsingAltBuffer,
      'insert': t.insertMode,
      'line feed': t.lineFeedMode,
      'cursor keys': t.cursorKeysMode,
      'reverse': t.reverseDisplayMode,
      'origin': t.originMode,
      'wrap': t.autoWrapMode,
      'mouse': t.mouseMode,
      'mouse report': t.mouseReportMode,
      'blink': t.cursorBlinkMode,
      'cursor': t.cursorVisibleMode,
      'keypad': t.appKeypadMode,
      'focus': t.reportFocusMode,
      'scroll': t.altBufferMouseScrollMode,
      'paste': t.bracketedPasteMode,
      'top': t.buffer.marginTop,
      'bottom': t.buffer.marginBottom,
      'color': t.cursor.foreground,
      'background': t.cursor.background,
      'attributes': t.cursor.attrs,
    };

const everythingOn = '\x1b[?1049h\x1b[?1003h\x1b[?1006h\x1b[?1004h\x1b[?1007h'
    '\x1b[?2004h\x1b[?1h\x1b[?66h\x1b[?5h\x1b[?7l\x1b[?12h\x1b[?25l'
    '\x1b[4h\x1b[20h\x1b[3;9r\x1b[?6h\x1b[1;31;44m\x1b(0\x1b)0\x0e';

String row(Terminal t, int index) =>
    t.buffer.lines[index].getText().trimRight();

String screenRow(Terminal t, int index) => row(t, t.buffer.scrollBack + index);

void main() {
  group('the window of a new command line', () {
    test('is as clean as a fresh one', () {
      final fresh = Terminal()..resize(60, 12);
      final used = Terminal()..resize(60, 12);
      final sent = <String>[];
      used.onOutput = sent.add;
      used.write('one\r\ntwo');
      used.write(everythingOn);
      used.write('a program with its own screen');
      final before = modes(used);
      final clean = modes(fresh);
      final same = clean.keys.where((k) => before[k] == clean[k]).toList();
      expect(same, isEmpty, reason: 'the test must switch on everything');

      startNewShell(used);
      expect(modes(used), clean);
      expect(sent, isEmpty);
      // Lines, not the drawing signs of the old program.
      used.write('lqk');
      expect(screenRow(used, 0), 'lqk');
    });

    test('keeps the old text above an empty screen', () {
      final t = Terminal()..resize(40, 10);
      t.write('C:\\> one\r\nfirst\r\nC:\\> two\r\nsecond\r\nC:\\> ');
      startNewShell(t);
      for (var i = 0; i < 10; i++) {
        expect(screenRow(t, i), '', reason: 'row $i');
      }
      expect(t.buffer.cursorX, 0);
      expect(t.buffer.cursorY, 0);
      expect(t.buffer.scrollBack, 5, reason: 'no empty rows in between');
      expect([for (var i = 0; i < 5; i++) row(t, i)],
          ['C:\\> one', 'first', 'C:\\> two', 'second', 'C:\\>']);
      t.write('C:\\> new');
      expect(screenRow(t, 0), 'C:\\> new');
    });

    test('keeps the old text when the screen was full', () {
      final t = Terminal()..resize(40, 6);
      for (var i = 1; i <= 30; i++) {
        t.write('row $i\r\n');
      }
      t.write('last');
      final before = t.buffer.height;
      startNewShell(t);
      expect(t.buffer.height, before + 6);
      expect([for (var i = 0; i < 30; i++) row(t, i)],
          [for (var i = 1; i <= 30; i++) 'row $i']);
      expect(row(t, 30), 'last');
      for (var i = 0; i < 6; i++) {
        expect(screenRow(t, i), '');
      }
    });

    test('shows the old text behind a program with its own screen', () {
      final t = Terminal()..resize(40, 8);
      t.write('\$ top\r\n\x1b[?1049h\x1b[H\x1b[2Jtasks: 5\x1b[8;1Hfoot');
      startNewShell(t);
      expect(t.isUsingAltBuffer, false);
      expect(row(t, 0), '\$ top');
      expect(screenRow(t, 0), '');
    });

    test('starts at the top when nothing was written yet', () {
      final t = Terminal()..resize(40, 8);
      startNewShell(t);
      expect(t.buffer.scrollBack, 0);
      expect(t.buffer.cursorY, 0);
    });

    test('is not confused by half a code at the moment of the cut', () {
      const cuts = {
        'nothing': '',
        'the first sign': '\x1b',
        'a color': '\x1b[38;5;',
        'a setting': '\x1b[?100',
        'a title': '\x1b]0;C:\\Win',
        'the end of a title': '\x1b]0;C:\\Win\x1b',
        'a set of letters': '\x1b(',
      };
      cuts.forEach((name, cut) {
        final fresh = Terminal()..resize(40, 8);
        final t = Terminal()..resize(40, 8);
        t.write('old$cut');
        startNewShell(t);
        expect(modes(t), modes(fresh), reason: name);
        t.write('new');
        expect(screenRow(t, 0), 'new', reason: name);
        expect(row(t, 0), startsWith('old'), reason: name);
      });
    });
  });

  group('the notice', () {
    Map<String, dynamic> opened(String message, {bool success = true}) => {
          'type': 'opened',
          'terminal_id': 0,
          'success': success,
          'message': message,
        };

    testWidgets('comes only with a new command line after an old one',
        (tester) async {
      final model = TerminalModel(_FakeFFI());
      model.terminal.resize(40, 8);
      model.handleTerminalResponse(opened('Terminal opened'));
      await tester.pump();
      expect(model.isNewShell.value, false, reason: 'the first one');

      model.terminal.write('old text');
      model.handleTerminalResponse(opened('Reconnected to existing terminal'));
      model.handleTerminalResponse(
          opened('Reconnected to existing terminal with pending output'));
      model.handleTerminalResponse(opened('no', success: false));
      expect(model.isNewShell.value, false, reason: 'still the old one');
      expect(row(model.terminal, 0), startsWith('old text'));

      model.handleTerminalResponse(opened('Terminal opened'));
      expect(model.isNewShell.value, true);
      expect(screenRow(model.terminal, 0), '');

      model.hideNewShell();
      expect(model.isNewShell.value, false);
      model.handleTerminalResponse(opened('Terminal opened (helper mode)'));
      expect(model.isNewShell.value, true, reason: 'the next interruption');
      await tester.pump();
      model.dispose();
    });

    testWidgets('goes away ten seconds after the person goes on typing',
        (tester) async {
      final model = TerminalModel(_FakeFFI());
      model.terminal.resize(40, 8);
      model.handleTerminalResponse(opened('Terminal opened'));
      model.handleTerminalResponse(opened('Terminal opened'));
      await tester.pump(const Duration(minutes: 5));
      expect(model.isNewShell.value, true, reason: 'nobody was there');

      // The window itself answers a question of the other computer.
      model.terminal.write('\x1b[6n');
      await tester.pump(const Duration(seconds: 11));
      expect(model.isNewShell.value, true, reason: 'nobody typed');

      model.terminal.textInput('d');
      await tester.pump(const Duration(seconds: 6));
      model.terminal.textInput('i');
      expect(model.isNewShell.value, true);
      await tester.pump(const Duration(seconds: 5));
      expect(model.isNewShell.value, false);

      // The next interruption starts from the beginning.
      model.handleTerminalResponse(opened('Terminal opened'));
      await tester.pump(const Duration(seconds: 30));
      expect(model.isNewShell.value, true);
      model.terminal.textInput('d');
      model.dispose();
      await tester.pump(const Duration(seconds: 30));
    });

    testWidgets('lies on top, keeps the keyboard and closes', (tester) async {
      final shown = ValueNotifier<bool>(false);
      final keyboard = FocusNode();
      final sizes = <Size>{};
      var below = 0;
      for (final width in [320.0, 620.0, 1400.0]) {
        tester.view.physicalSize = Size(width, 400);
        tester.view.devicePixelRatio = 1;
        await tester.pumpWidget(MaterialApp(
          home: Scaffold(
            body: NewShellNotice(
              shown: shown,
              onClose: () => shown.value = false,
              child: LayoutBuilder(builder: (context, box) {
                sizes.add(box.biggest);
                return Focus(
                  focusNode: keyboard,
                  child: GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    onTap: () => below++,
                    child: const SizedBox.expand(),
                  ),
                );
              }),
            ),
          ),
        ));
        keyboard.requestFocus();
        await tester.pump();
        expect(find.text(kNewShell), findsNothing);

        shown.value = true;
        await tester.pump();
        expect(find.text(kNewShell), findsOneWidget);
        expect(tester.takeException(), isNull, reason: 'width $width');
        expect(sizes, {Size(width, 400)}, reason: 'the size stays');
        sizes.clear();
        final bar = tester.getRect(find
            .ancestor(
                of: find.text(kNewShell), matching: find.byType(Material))
            .first);
        expect(bar.left, greaterThanOrEqualTo(12));
        expect(bar.right, lessThanOrEqualTo(width - 12));

        below = 0;
        await tester.tap(find.text(kNewShell));
        expect(below, 0, reason: 'a click on the notice is not for the window');
        await tester.tapAt(Offset(6, bar.center.dy));
        await tester.tapAt(Offset(width / 2, bar.bottom + 20));
        expect(below, 2, reason: 'clicks next to it reach the window');

        await tester.tap(find.byTooltip('Close'));
        await tester.pump();
        expect(find.text(kNewShell), findsNothing);
        expect(keyboard.hasFocus, true);
        await tester.pumpAndSettle();
      }
      addTearDown(tester.view.reset);
      keyboard.dispose();
    });
  });
}
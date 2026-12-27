// Checks that the command line window sends exactly what was typed, however busy
// the computer is. Run it with: flutter test test/soni_typing_test.dart

import 'dart:collection';
import 'dart:math';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:xterm/src/ui/typing_order.dart';
import 'package:xterm/xterm.dart';

/// The text field of the system. It keeps the letters and gets every message
/// late, in the order in which the messages were sent.
class SlowField {
  SlowField(this.tester) {
    tester.binding.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.textInput, (call) async {
      if (call.method == 'TextInput.setClient') {
        client = (call.arguments as List).first as int;
      } else if (call.method == 'TextInput.setEditingState') {
        final text = (call.arguments as Map)['text'] as String;
        toField.add(() => value = text);
      }
      return null;
    });
  }

  final WidgetTester tester;
  int client = 0;
  String value = '';
  final toField = Queue<void Function()>();
  final toWindow = Queue<Future<void> Function()>();

  /// The key goes to the window first. Only when the window does not want it, the
  /// field writes the letter and tells the window.
  void press(LogicalKeyboardKey key, {String? letter, bool ctrl = false}) {
    toWindow.add(() async {
      if (ctrl) {
        await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft,
            platform: 'linux');
      }
      final used =
          await tester.sendKeyDownEvent(key, character: letter, platform: 'linux');
      if (!used && letter != null) {
        toField.add(() {
          value += letter;
          final text = value;
          toWindow.add(() => tellWindow(text));
        });
      }
    });
    toWindow.add(() async {
      await tester.sendKeyUpEvent(key, platform: 'linux');
      if (ctrl) {
        await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft,
            platform: 'linux');
      }
    });
  }

  Future<void> tellWindow(String text) =>
      tester.binding.defaultBinaryMessenger.handlePlatformMessage(
        SystemChannels.textInput.name,
        SystemChannels.textInput.codec.encodeMethodCall(MethodCall(
          'TextInputClient.updateEditingState',
          [
            client,
            TextEditingValue(
              text: text,
              selection: TextSelection.collapsed(offset: text.length),
            ).toJSON(),
          ],
        )),
        (_) {},
      );

  Future<void> drain() async {
    while (toField.isNotEmpty || toWindow.isNotEmpty) {
      while (toField.isNotEmpty) {
        toField.removeFirst()();
      }
      if (toWindow.isNotEmpty) {
        await toWindow.removeFirst()();
      }
    }
  }
}

void main() {
  final linux = TargetPlatformVariant.only(TargetPlatform.linux);

  Future<(SlowField, List<String>)> open(WidgetTester tester) async {
    final field = SlowField(tester);
    final sent = <String>[];
    final terminal = Terminal(onOutput: sent.add);
    await tester.pumpWidget(MaterialApp(
      home: Scaffold(body: TerminalView(terminal, autofocus: true)),
    ));
    await tester.pump();
    await field.drain();
    return (field, sent);
  }

  const keys = {
    '\r': LogicalKeyboardKey.enter,
    '\t': LogicalKeyboardKey.tab,
    '\x7f': LogicalKeyboardKey.backspace,
    '\x1b': LogicalKeyboardKey.escape,
    '\x1b[A': LogicalKeyboardKey.arrowUp,
    '\x1b[D': LogicalKeyboardKey.arrowLeft,
  };

  testWidgets('any order of messages gives what was typed', (tester) async {
    final (field, sent) = await open(tester);
    var letters = 0;
    for (var round = 0; round < 400; round++) {
      final chance = Random(round);
      final typed = StringBuffer();
      sent.clear();
      var left = 1 + chance.nextInt(14);
      while (left > 0 || field.toField.isNotEmpty || field.toWindow.isNotEmpty) {
        switch (chance.nextInt(3)) {
          case 0:
            if (left == 0) break;
            left--;
            switch (chance.nextInt(8)) {
              case 0:
              case 1:
                final (code, key) = keys.entries
                    .map((e) => (e.key, e.value))
                    .elementAt(chance.nextInt(keys.length));
                typed.write(code);
                field.press(key);
                break;
              case 2:
                typed.write('\x03');
                field.press(LogicalKeyboardKey.keyC, letter: 'c', ctrl: true);
                break;
              default:
                const all = 'aab c1\$äß€漢😀';
                final letter = String.fromCharCode(
                    all.runes.elementAt(chance.nextInt(all.runes.length)));
                typed.write(letter);
                letters++;
                field.press(LogicalKeyboardKey.keyA, letter: letter);
                break;
            }
            break;
          case 1:
            if (field.toWindow.isNotEmpty) {
              await field.toWindow.removeFirst()();
            }
            break;
          case 2:
            if (field.toField.isNotEmpty) field.toField.removeFirst()();
            break;
        }
      }
      expect(sent.join(), typed.toString(), reason: 'round $round');
    }
    expect(letters, greaterThan(1000));
  }, variant: linux);

  testWidgets('a key waits for the letters before it, not longer',
      (tester) async {
    final (field, sent) = await open(tester);
    field.press(LogicalKeyboardKey.keyA, letter: 'a');
    field.press(LogicalKeyboardKey.enter);
    while (field.toWindow.isNotEmpty) {
      await field.toWindow.removeFirst()();
    }
    expect(sent, isEmpty);
    field.toField.removeFirst()();
    await field.toWindow.removeFirst()();
    expect(sent, ['a', '\r']);

    // The next key has nothing to wait for.
    field.press(LogicalKeyboardKey.enter);
    await field.toWindow.removeFirst()();
    expect(sent, ['a', '\r', '\r']);
  }, variant: linux);

  testWidgets('a letter that never arrives does not block the keys',
      (tester) async {
    final (field, sent) = await open(tester);
    field.press(LogicalKeyboardKey.keyA, letter: '´');
    field.press(LogicalKeyboardKey.enter);
    field.press(LogicalKeyboardKey.tab);
    while (field.toWindow.isNotEmpty) {
      await field.toWindow.removeFirst()();
    }
    field.toField.clear();
    expect(sent, isEmpty);
    await tester.pump(TypingOrder.patience);
    expect(sent, ['\r', '\t']);

    // Later that letter is forgotten.
    sent.clear();
    field.press(LogicalKeyboardKey.keyA, letter: '´');
    while (field.toWindow.isNotEmpty) {
      await field.toWindow.removeFirst()();
    }
    field.toField.clear();
    await tester.pump(TypingOrder.memory);
    field.press(LogicalKeyboardKey.enter);
    await field.toWindow.removeFirst()();
    expect(sent, ['\r']);
  }, variant: linux);

  testWidgets('letters that arrive together keep the key between them',
      (tester) async {
    final sent = <String>[];
    final order = TypingOrder(sent.add);
    order.letters(2);
    order.key(() => sent.add('<Enter>'));
    order.key(() => sent.add('<Up>'));
    order.letters(1);
    order.key(() => sent.add('<Tab>'));
    order.text('ab');
    expect(sent, ['ab', '<Enter>', '<Up>']);
    order.text('cd');
    expect(sent, ['ab', '<Enter>', '<Up>', 'c', '<Tab>', 'd']);
    order.key(() => sent.add('<End>'));
    expect(sent.last, '<End>');
    order.dispose();
  });

  test('pasted lines end with the Enter key', () {
    final sent = <String>[];
    final terminal = Terminal(onOutput: sent.add);
    for (final (text, expected) in [
      ('one\ntwo\n', 'one\rtwo\r'),
      ('one\r\ntwo\r\n', 'one\rtwo\r'),
      ('one\rtwo', 'one\rtwo'),
      ('one\n\r\n\ntwo', 'one\r\r\rtwo'),
      ('ä€漢😀 | \$x', 'ä€漢😀 | \$x'),
    ]) {
      sent.clear();
      terminal.paste(text);
      expect(sent, [expected]);

      sent.clear();
      terminal.write('\x1b[?2004h');
      terminal.paste(text);
      expect(sent, ['\x1b[200~$expected\x1b[201~']);
      terminal.write('\x1b[?2004l');
    }

    // Pasted text cannot end the paste and go on as if it was typed.
    sent.clear();
    terminal.write('\x1b[?2004h');
    terminal.paste('a\x1b[201~\nb');
    expect(sent, ['\x1b[200~a\rb\x1b[201~']);
  });
}

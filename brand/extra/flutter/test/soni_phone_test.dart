// Tests for the phone app: names, order, search, numbers and the time of the lock.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'package:flutter_hbb/mobile/soni_rules.dart';
import 'package:flutter_hbb/mobile/soni_typed.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  const front = SoniComputer(
      id: '123456789',
      alias: 'Front desk',
      hostname: 'DESKTOP-7',
      store: 'North',
      platform: 'Windows',
      online: true);
  const back = SoniComputer(id: '223456789', hostname: 'BACK', store: 'North');
  const lone = SoniComputer(id: '1534567890', platform: 'Mac OS');

  group('Name of a computer', () {
    test('comes from the console, else from the computer, else its number', () {
      expect(front.name, 'Front desk');
      expect(back.name, 'BACK');
      expect(lone.name, '1 534 567 890');
      expect(const SoniComputer(id: '1', alias: '  ', hostname: ' x ').name, 'x');
    });

    test('only Windows computers have PowerShell', () {
      expect(front.isWindows, true);
      expect(lone.isWindows, false);
    });
  });

  group('Computer number', () {
    test('is shown in groups of three', () {
      expect(soniNumber('123456789'), '123 456 789');
      expect(soniNumber('1234567'), '1 234 567');
      expect(soniNumber('office-pc'), 'office-pc');
    });

    test('may be typed with blanks and dashes', () {
      expect(soniTyped(' 123 456-789 '), '123456789');
      expect(soniTyped('123.456.789'), '123456789');
      expect(soniTyped('12345'), '');
      expect(soniTyped('12345678901234567'), '');
      expect(soniTyped('123 456 78a'), '');
      expect(soniTyped(''), '');
    });
  });

  group('List', () {
    test('is sorted by store and name, computers without a store come last', () {
      final stores = soniStores([lone, front, back,
        const SoniComputer(id: '3', hostname: 'zeta', store: 'alpha')]);
      expect(stores.map((s) => s.name), ['alpha', 'North', 'Other computers']);
      expect(stores[1].computers.map((c) => c.name), ['BACK', 'Front desk']);
    });

    test('is empty without computers', () => expect(soniStores([]), isEmpty));

    test('search looks at name, store and number', () {
      expect(front.fits(''), true);
      expect(front.fits('desk'), true);
      expect(front.fits('north front'), true);
      expect(front.fits('desktop-7'), true);
      expect(front.fits('3456'), true);
      expect(front.fits('south'), false);
      expect(front.fits('front south'), false);
    });
  });

  group('Lock', () {
    final now = DateTime.fromMillisecondsSinceEpoch(1800000000000);
    String ago(Duration time) =>
        '${now.millisecondsSinceEpoch - time.inMilliseconds}';

    test('comes after five minutes', () {
      expect(soniTooLongAgo(ago(Duration.zero), now), false);
      expect(soniTooLongAgo(ago(const Duration(minutes: 4, seconds: 59)), now), false);
      expect(soniTooLongAgo(ago(const Duration(minutes: 5)), now), true);
      expect(soniTooLongAgo(ago(const Duration(days: 3)), now), true);
    });

    test('comes when the time is missing, broken or in the future', () {
      expect(soniTooLongAgo('', now), true);
      expect(soniTooLongAgo('soon', now), true);
      expect(soniTooLongAgo(ago(const Duration(seconds: -20)), now), false);
      expect(soniTooLongAgo(ago(const Duration(hours: -1)), now), true);
    });
  });

  group('Typing on the phone', () {
    final empty = SoniTyped.start;

    /// The computer's side: takes letters back and adds the new ones.
    String after(String there, String before, String now) {
      final typed = SoniTyped.between(before, now);
      final letters = there.runes.toList();
      final left = letters.length > typed.back ? letters.length - typed.back : 0;
      return String.fromCharCodes(letters.take(left)) + typed.text;
    }

    /// Every state of the hidden field, one after the other.
    String typed(List<String> states, {String there = ''}) {
      var before = empty;
      for (final state in states) {
        there = after(there, before, empty + state);
        before = empty + state;
      }
      return there;
    }

    test('letter by letter', () {
      expect(typed(['l', 'li', 'lin', 'line']), 'line');
      expect(typed(['l'], there: 'already there '), 'already there l');
    });

    test('a word that the keyboard corrects', () {
      expect(typed(['line', 'linet', 'lineth', 'linethe', 'line the ']), 'line the ');
      expect(typed(['recieve', 'receive ']), 'receive ');
      expect(typed(['teh', 'the ', 'the b']), 'the b');
    });

    test('a word that is deleted at once', () {
      expect(typed(['one', 'one two', 'one ']), 'one ');
      expect(typed(['one', '']), '');
    });

    test('Backspace in the untouched field takes back what was there before', () {
      final typed = SoniTyped.between(empty, empty.substring(1));
      expect((typed.back, typed.text), (1, ''));
    });

    test('the digit 1 is a letter as every other', () {
      expect(typed(['1', '11', '11 ', '11 1']), '11 1');
      expect(typed(['1', '']), '');
    });

    test('little pictures count as one letter', () {
      expect(typed(['a', 'a\u{1F600}', 'a\u{1F601}']), 'a\u{1F601}');
      expect(typed(['\u{1F600}', '']), '');
    });

    test('brackets that the keyboard closes by itself', () {
      expect(typed(['(', '()', '(a)']), '(a)');
    });

    test('something pasted over everything', () {
      final typed = SoniTyped.between('${empty}abc', 'pasted');
      expect((typed.back, typed.text), (0, 'pasted'));
    });

    test('a letter in front of the field is not lost', () {
      final typed = SoniTyped.between('${empty}abc', '${'1' * (SoniTyped.filler - 5)}x11111\nabc');
      expect((typed.back, typed.text), (0, 'x'));
    });

    test('the field starts afresh before Backspace has nothing left', () {
      expect(SoniTyped.isUsedUp(empty), isFalse);
      expect(SoniTyped.isUsedUp('${empty}hello'), isFalse);
      expect(SoniTyped.isUsedUp(empty.substring(0, SoniTyped.filler)), isTrue);
      expect(SoniTyped.isUsedUp('1' * 500), isTrue);
    });

    test('the keyboard sees the first word as a word of its own', () {
      expect(empty.endsWith('1\n'), isTrue);
    });

    test('Backspace takes one letter back, also many times in a row', () {
      final once = empty.substring(0, empty.length - 1);
      final twice = empty.substring(0, empty.length - 2);
      for (final now in [once, twice]) {
        final typed = SoniTyped.between(empty, now);
        expect((typed.back, typed.text), (1, ''));
      }
    });

    test('a letter that comes while the field starts afresh', () {
      final once = empty.substring(0, empty.length - 1);
      expect(soniStillOld(once, '${once}a'), isTrue);
      expect(soniStillOld(once, '${empty}a'), isFalse);
      expect(soniStillOld('${empty}word', '${empty}words'), isTrue);
      expect(soniStillOld('${empty}word', '${empty}a'), isFalse);
      expect(soniStillOld('', '${empty}a'), isFalse);
      final typed = SoniTyped.between(once, '${once}a');
      expect((typed.back, typed.text), (0, 'a'));
    });

    test('Enter behind a word is a key of its own', () {
      expect(soniBeforeEnter('line\n'), 'line');
      expect(soniBeforeEnter('\n'), '');
      expect(soniBeforeEnter('line\r\n'), 'line');
      expect(soniBeforeEnter('line'), isNull);
      expect(soniBeforeEnter('two\nlines\n'), isNull);
      expect(soniBeforeEnter(''), isNull);
    });

    test('PowerShell runs a command with Enter', () {
      expect(soniEnter('whoami\n'), 'whoami\r');
      expect(soniEnter('\n'), '\r');
      expect(soniEnter('two\nlines\n'), 'two\nlines\n');
      expect(soniEnter('\x1b[200~pasted\n'), '\x1b[200~pasted\n');
      expect(soniEnter('whoami'), 'whoami');
    });

    test('keys that lead to another place', () {
      for (final key in ['VK_TAB', 'VK_LEFT', 'VK_ESCAPE', 'VK_F5', 'VK_DELETE']) {
        expect(soniMoves(key), isTrue, reason: key);
      }
      for (final key in ['VK_BACK', 'VK_RETURN', 'VK_SPACE', 'a', '']) {
        expect(soniMoves(key), isFalse, reason: key);
      }
    });
  });
}

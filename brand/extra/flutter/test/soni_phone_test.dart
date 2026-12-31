// Tests for the phone app: names, order, search, numbers and the time of the lock.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'package:flutter_hbb/mobile/soni_rules.dart';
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
}

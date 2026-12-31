// The plain words for messages of the system, and which lost sessions come back.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'package:flutter_hbb/common/widgets/soni_words.dart';
import 'package:flutter_test/flutter_test.dart';

const _cut = 'The connection was cut. The other computer or the network in '
    'between closed it.';
const _late = 'The other computer did not answer in time.';
const _noWay = 'There is no way to the other computer. Check the internet '
    'connection of both computers.';
const _refused = 'The other computer does not take connections right now. It '
    'may be restarting. Try again in a minute.';
const _noAddress = 'The address of the Soni Desktop server was not found. '
    'Check the internet connection of this computer.';
const _unsafe = 'The secure connection could not be made. Try again. If it '
    'stays like this, update Soni Desktop on both computers.';

void main() {
  final reasons = <String, String>{
    // Linux
    'Connection reset by peer (os error 104)': _cut,
    'Broken pipe (os error 32)': _cut,
    'Software caused connection abort (os error 103)': _cut,
    'Connection timed out (os error 110)': _late,
    'Connection refused (os error 111)': _refused,
    'No route to host (os error 113)': _noWay,
    'Network is unreachable (os error 101)': _noWay,
    // Mac
    'Connection reset by peer (os error 54)': _cut,
    'Operation timed out (os error 60)': _late,
    'Connection refused (os error 61)': _refused,
    'Network is down (os error 50)': _noWay,
    "Can't assign requested address (os error 49)": _noWay,
    // Windows
    'An existing connection was forcibly closed by the remote host. '
        '(os error 10054)': _cut,
    'An established connection was aborted by the software in your host '
        'machine. (os error 10053)': _cut,
    'A connection attempt failed because the connected party did not properly '
        'respond after a period of time, or established connection failed '
        'because connected host has failed to respond. (os error 10060)': _late,
    'No connection could be made because the target machine actively refused '
        'it. (os error 10061)': _refused,
    'A socket operation was attempted to an unreachable network. '
        '(os error 10051)': _noWay,
    'A socket operation was attempted to an unreachable host. '
        '(os error 10065)': _noWay,
    // The language of Windows does not matter.
    'Se ha forzado la interrupcion de una conexion existente. '
        '(os error 10054)': _cut,
    'No such host is known. (os error 11001)': _noAddress,
    // The program itself
    'deadline has elapsed': _late,
    'Failed to secure tcp: deadline has elapsed: Please try later': _late,
    'failed to lookup address information: Temporary failure in name '
        'resolution': _noAddress,
    'Failed to look up host for soni.example:52155: Please try later':
        _noAddress,
    'Handshake failed: invalid public key from rendezvous server': _unsafe,
    'WebRTC handshake id mismatch (possible MITM)': _unsafe,
    'other punch hole failure':
        'The other computer did not answer. Try again in a minute.',
    'No direct transport available':
        'The other computer did not answer. Try again in a minute.',
    'Failed to connect via relay server: Remote desktop is offline: Please '
        'try later': 'Remote desktop is offline',
    // These have their own words in the list of messages.
    'Failed to connect via rendezvous server: Please try later':
        'Failed to connect via rendezvous server',
    'Failed to make direct connection to remote desktop: Please try later':
        'Failed to make direct connection to remote desktop',
    'Failed to connect via relay server: Failed to connect to relay server: '
        'Please try later': 'Failed to connect to relay server',
  };

  group('plain words', () {
    reasons.forEach((technical, plain) {
      test(technical, () => expect(plainReason(technical), plain));
    });

    test('problems with the server name the server', () {
      expect(
          plainReason('ClientException with SocketException: Connection '
              'refused (OS Error: Connection refused, errno = 111), address = '
              'api.example.com, port = 443, uri=https://api.example.com/x'),
          'The Soni Desktop server does not take connections right now. It may '
          'be restarting. Try again in a minute.');
      expect(
          plainReason("ClientException with SocketException: Failed host "
              "lookup: 'api.example.com' (OS Error: No such host is known., "
              'errno = 11001), uri=https://api.example.com/x'),
          _noAddress);
      expect(
          plainReason('HandshakeException: Handshake error in client (OS '
              'Error: CERTIFICATE_VERIFY_FAILED: certificate has expired)'),
          'The secure connection to the Soni Desktop server could not be '
          'checked. Check the date and time of this computer.');
      expect(
          plainReason('SocketException: Network is unreachable (OS Error: '
              'Network is unreachable, errno = 101), address = x, port = 443'),
          'There is no way to the Soni Desktop server. Check the internet '
          'connection of this computer.');
      expect(
          plainReason('error sending request for url '
              '(https://api.example.com/api/login)'),
          'The Soni Desktop server did not answer. Check the internet '
          'connection of this computer.');
    });

    test('file problems keep their reason and lose the number', () {
      expect(plainReason('No such file or directory (os error 2)'),
          'No such file or directory');
      expect(plainReason('There is not enough space on the disk. (os error 112)'),
          'There is not enough space on the disk.');
      expect(plainReason('Access is denied. (os error 5)'), 'Access is denied.');
      expect(
          plainReason('The process cannot access the file because it is being '
              'used by another process. (os error 32)'),
          'The process cannot access the file because it is being used by '
          'another process.');
    });

    test('everything else stays as it is', () {
      for (final text in const [
        '',
        'Timeout',
        'Reset by the peer',
        'Remote desktop is offline',
        'ID does not exist',
        'Key mismatch',
        'Connection Error',
        'Enable WebRTC',
        'Closed manually by the peer',
        'relay_hint_tip',
        'Too many wrong attempts',
        kTriesAgain,
        kNobodyAnswered,
        kNewPassword,
        _cut,
        _late,
        _noWay,
        _refused,
        _noAddress,
        _unsafe,
      ]) {
        expect(plainReason(text), text);
      }
    });

    test('no plain sentence has a number of the system in it', () {
      for (final text in reasons.keys) {
        expect(plainReason(text), isNot(contains('os error')));
        expect(plainReason(text), isNot(contains('Exception')));
        // Twice gives the same.
        expect(plainReason(plainReason(text)), plainReason(text));
      }
    });
  });

  test('a lost session comes back, an ended one does not', () {
    for (final reason in const [
      'Timeout',
      'Reset by the peer',
      'Remote desktop is offline',
      'Connection reset by peer (os error 104)',
      'deadline has elapsed',
      'Failed to connect to rendezvous server: Please try later',
      'Failed to look up host for soni.example:52155: Please try later',
      kNobodyAnswered,
    ]) {
      expect(comesBack(reason), isTrue, reason: reason);
    }
    for (final reason in const [
      '',
      'Closed manually by the peer',
      'Closed manually by web console',
      'Connection not allowed',
      'Connection failed due to inactivity',
      'ID does not exist',
      'Key mismatch',
      'Your ip is blocked by the peer',
      'The main window is not open',
      'Someone turns on privacy mode, exit',
      'WebRTC handshake id mismatch (possible MITM)',
      'Too many wrong attempts',
      // The end of a visit that somebody at the computer had agreed to.
      'The hour is over. Staying longer is not allowed. Somebody at the '
          'computer can let you in again.',
      'The visit was ended manually at the computer.',
      'The visit was ended manually in the console.',
    ]) {
      expect(comesBack(reason), isFalse, reason: reason);
    }
  });

  test('what a visit is called', () {
    String? nameOf(String id) => {
          '123456789': 'Front desk',
          'office_12': 'Office',
        }[id];
    expect(visitName('123456789', nameOf), 'Front desk');
    // Several PowerShell windows to one computer.
    expect(visitName('123456789 #2', nameOf), 'Front desk #2');
    expect(visitName('123456789_2', nameOf), 'Front desk #2');
    // An ID may look like the key of such a window.
    expect(visitName('office_12', nameOf), 'Office');
    // Nobody told a name yet.
    expect(visitName('987654321', nameOf), '987654321');
    expect(visitName('987654321 #1', nameOf), '987654321 #1');
    expect(visitName('Till #1', nameOf), 'Till #1');
  });

  test('names of the remote command line', () {
    expect(shellName('Windows'), 'PowerShell');
    expect(shellName('Windows', admin: true), 'PowerShell as administrator');
    expect(shellName('Mac OS'), 'Terminal');
    expect(shellName('Linux'), 'Terminal');
    expect(shellName(''), kAnyShell);
  });
}

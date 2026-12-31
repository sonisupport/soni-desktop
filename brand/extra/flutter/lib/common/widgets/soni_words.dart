// Names for the remote command line, and plain words for messages.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'dart:io';

import 'package:flutter_hbb/consts.dart';

const String kAnyShell = 'PowerShell / Terminal';

/// Windows computers open PowerShell, Mac and Linux computers their terminal.
String shellName(String platform, {bool admin = false}) {
  final name = platform == kPeerPlatformWindows
      ? 'PowerShell'
      : (platform.isEmpty ? kAnyShell : 'Terminal');
  return admin ? '$name as administrator' : name;
}

/// A lost session tries again after 1, 2, 4, 8 and then every 15 seconds.
const int kLongestPause = 15;

/// It does so for half an hour. That is enough for a router or a computer
/// that restarts.
const int kComesBackSeconds = 30 * 60;

/// How long the other computer waits for a password (a little less).
const int kQuestionSeconds = 170;

const String kTriesAgain =
    'Soni Desktop keeps trying by itself. You can leave this window open.';

const String kNobodyAnswered =
    'The other computer waits 3 minutes for the password, then it ends the '
    'connection.';

const String kNewPasswordTitle = 'The password has changed';

const String kNewPassword =
    'The connection is back, but that computer has a new one-time password '
    'now. Press Retry and type the new one.';

final _technical = RegExp(
  r'\(os error -?\d+\)|errno = \d+|'
  r'(Socket|Client|Handshake|Timeout|Http|Tls)Exception|'
  r'deadline has elapsed|failed to look ?up|name resolution|'
  r'handshake failed|key exchange|failed to secure tcp|'
  r'WebRTC (failed|handshake|peer|DTLS)|'
  r'punch hole failure|UDP punch is|No direct transport|'
  r'error sending request|error trying to connect|'
  r'invalid peer certificate|certificate verify failed|'
  r'Please try later$',
  caseSensitive: false,
);

/// The system describes a problem in its own language, for example
/// "Connection reset by peer (os error 104)". This gives the same reason in
/// plain words. Every other text comes back as it was.
String plainReason(String text) {
  final here = Platform.isAndroid || Platform.isIOS ? 'this phone' : 'this computer';
  if (!_technical.hasMatch(text)) return text;
  bool has(String marks) => RegExp(marks, caseSensitive: false).hasMatch(text);

  // The program has its own words for these, also in the middle of a text.
  for (final known in const [
    'Remote desktop is offline',
    'ID does not exist',
    'Key mismatch',
  ]) {
    if (text.contains(known)) return known;
  }

  final server = has(r'(Socket|Client|Handshake|Http|Tls)Exception|https?:|'
      r'rendezvous|relay server');
  final other = server ? 'The Soni Desktop server' : 'The other computer';
  if (has(r'certificate|CERT_')) {
    return 'The secure connection to the Soni Desktop server could not be '
        'checked. Check the date and time of $here.';
  }
  if (has(r'look ?up|no such host|name resolution|nodename nor servname|'
      r'failed to resolve|(error|errno =) 1100[1-4]\b')) {
    return 'The address of the Soni Desktop server was not found. Check the '
        'internet connection of $here.';
  }
  if (has(r'network is unreachable|no route to host|(host|network) is down|'
      r'assign requested address|unreachable (host|network)|'
      r'cannot be reached|'
      r'(error|errno =) 100(49|50|51|64|65)\b')) {
    return server
        ? 'There is no way to the Soni Desktop server. Check the internet '
            'connection of $here.'
        : 'There is no way to the other computer. Check the internet '
            'connection of both computers.';
  }
  if (has(r'refused|(error|errno =) 10061\b')) {
    return '$other does not take connections right now. It may be '
        'restarting. Try again in a minute.';
  }
  if (has(r'reset by|connection reset|forcibly closed|broken pipe|'
      r'connection abort|aborted|connection closed|no longer available|'
      r'(error|errno =) 1005[34]\b')) {
    return 'The connection was cut. $other or the network in between closed '
        'it.';
  }
  if (has(r'timed out|deadline has elapsed|TimeoutException|semaphore|'
      r'(error|errno =) 10060\b')) {
    return '$other did not answer in time.';
  }
  if (has(r'error sending request|error trying to connect')) {
    return 'The Soni Desktop server did not answer. Check the internet '
        'connection of $here.';
  }
  if (has(r'WebRTC|handshake|signature|key exchange|secure tcp')) {
    return 'The secure connection could not be made. Try again. If it stays '
        'like this, update Soni Desktop on both computers.';
  }
  if (has(r'punch|No direct transport')) {
    return 'The other computer did not answer. Try again in a minute.';
  }
  if (has(r'^Failed.*relay server')) return 'Failed to connect to relay server';

  // Nothing known. Show it at least without the numbers.
  return text
      .replaceFirst(RegExp(r': Please try later$'), '')
      .replaceFirst(RegExp(r'^Exception: '), '')
      .replaceAll(RegExp(r'\s*\(os error -?\d+\)'), '');
}

final _stays = RegExp(
  r'not exist|mismatch|overuse|manually|restricted|incoming only|'
  r'not allowed|inactivity|too many|blocked|main window|privacy mode|'
  r'no permission|not supported|MITM|could not be verified',
  caseSensitive: false,
);

/// Whether another try can help after a connection ended for this [reason].
bool comesBack(String reason) => reason.isNotEmpty && !_stays.hasMatch(reason);

/// The tab of a PowerShell window has the ID and which one it is: "123456789 #2". Its key has
/// them too: "123456789_2".
final _oneOfMore = RegExp(r'^(.+)(?: #|_)(\d+)$');

/// What a visit is called. [nameOf] knows the name of a computer by its ID. Without a name
/// the [label] stays as it is.
String visitName(String label, String? Function(String id) nameOf) {
  final name = nameOf(label);
  if (name != null) return name;
  final parts = _oneOfMore.firstMatch(label);
  final its = parts == null ? null : nameOf(parts[1]!);
  return its == null ? label : '$its #${parts![2]}';
}

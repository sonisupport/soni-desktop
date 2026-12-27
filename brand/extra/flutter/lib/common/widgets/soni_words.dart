// Names for the remote command line. Windows computers open PowerShell,
// Mac and Linux computers open their own terminal.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'package:flutter_hbb/consts.dart';

const String kAnyShell = 'PowerShell / Terminal';

String shellName(String platform, {bool admin = false}) {
  final name = platform == kPeerPlatformWindows
      ? 'PowerShell'
      : (platform.isEmpty ? kAnyShell : 'Terminal');
  return admin ? '$name as administrator' : name;
}

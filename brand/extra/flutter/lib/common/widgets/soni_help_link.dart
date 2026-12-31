// "Ask for help" in the small menu next to the clock opens the window with a link.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'package:flutter/foundation.dart';

/// The same word stands in src/soni_help.rs.
const _kPlace = 'ask-for-help';

/// True until the main window has opened the question.
final ValueNotifier<bool> soniHelpWanted = ValueNotifier(false);

/// Remembers the wish when this is that link.
bool soniTakesHelpLink({List<String>? args, Uri? uri, String? text}) {
  final link =
      uri ?? Uri.tryParse(text ?? (args?.isNotEmpty == true ? args![0] : ''));
  if (link == null || link.scheme.isEmpty || link.host != _kPlace) {
    return false;
  }
  soniHelpWanted.value = true;
  return true;
}

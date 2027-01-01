import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/common/widgets/soni_draw.dart';

/// Brings all windows of the other computer to the screen on view, and back to their places.
///
/// The other computer answers to every window of this visit, so only the one that asked says what
/// came of it.
class SoniWindows {
  SoniWindows({required Future<void> Function(String order) send})
      : _send = send;

  final Future<void> Function(String order) _send;

  /// What this window waits for: the number of a screen, "here" or "back".
  String? _asked;
  Timer? _patience;

  OverlayEntry? _note;
  Timer? _reading;

  /// Why the button is gray, in its own words.
  static String? why({required String platform, required String version}) {
    const what = 'Bringing all windows to one screen';
    if (platform != 'Windows') return '$what works on Windows computers.';
    if (!soniNewEnough(version, const [1, 6, 0])) {
      return '$what needs Soni Desktop 1.6.0 or newer on the other computer.'
          '${version.isEmpty ? '' : ' It has $version.'}';
    }
    return null;
  }

  /// The words of the button. [screen] counts from 0; it is below 0 with all screens in one
  /// picture, then the other computer takes the one with the window in front.
  static String label(int screen) => screen < 0
      ? 'Bring all windows to the screen you work on'
      : 'Bring all windows to screen ${screen + 1}';

  void bring(int screen) => _ask(screen < 0 ? 'here' : '$screen');

  void _ask(String what) {
    if (_asked == what) return;
    _asked = what;
    _patience?.cancel();
    _patience = Timer(const Duration(seconds: 5), () {
      _asked = null;
      _say('The other computer does not answer.');
    });
    _send('windows $what');
  }

  /// The other computer did what a window of this visit asked for.
  void told(String text) {
    final words = text.split(' ');
    final screen = int.tryParse(words.first);
    final asked = _asked;
    final mine = asked != null &&
        (words.first == asked ||
            words.first == 'no' ||
            (asked == 'here' && screen != null));
    if (!mine) return;
    _asked = null;
    _patience?.cancel();
    final counts = [for (final word in words.skip(1)) int.tryParse(word) ?? 0];
    if (screen != null && counts.length == 3) {
      _say(_came(screen + 1, counts[0], counts[1]), back: counts[2] > 0);
    } else if (words.first == 'no') {
      _say('In this visit you can only watch, so the windows stay where they '
          'are.');
    } else {
      _say(counts.any((count) => count > 0)
          ? 'The windows are back in their places.'
          : 'There is nothing to put back.');
    }
  }

  static String _came(int screen, int came, int stayed) {
    final text = came == 1
        ? '1 window came to screen $screen.'
        : came > 1
            ? '$came windows came to screen $screen.'
            : stayed > 0
                ? 'All other windows are on screen $screen already.'
                : 'All windows are on screen $screen already.';
    return stayed == 0
        ? text
        : stayed == 1
            ? '$text One stayed, it fills a screen of its own.'
            : '$text $stayed stayed, each fills a screen of its own.';
  }

  void _say(String text, {bool back = false}) {
    _away();
    final overlay = globalKey.currentState?.overlay;
    if (overlay == null) return;
    final note = OverlayEntry(
        builder: (_) => _Note(text, onBack: back ? () => _ask('back') : null));
    _note = note;
    overlay.insert(note);
    _reading = Timer(Duration(seconds: back ? 10 : 6), _away);
  }

  void _away() {
    _reading?.cancel();
    _note?.remove();
    _note = null;
  }

  /// The visit is over.
  void gone() {
    _asked = null;
    _patience?.cancel();
    _away();
  }
}

/// A line over the picture. It does not take the keyboard away from the other computer.
class _Note extends StatelessWidget {
  const _Note(this.text, {this.onBack});

  final String text;
  final VoidCallback? onBack;

  @override
  Widget build(BuildContext context) {
    const style = TextStyle(color: Colors.white, fontSize: 14);
    return SafeArea(
      child: Align(
        alignment: const Alignment(0, 0.8),
        child: Padding(
          padding: const EdgeInsets.all(12),
          child: Material(
            color: const Color(0xF21A1A1A),
            borderRadius: BorderRadius.circular(10),
            child: Padding(
              padding: EdgeInsets.fromLTRB(16, 6, onBack == null ? 16 : 6, 6),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Flexible(
                    child: Padding(
                      padding: const EdgeInsets.symmetric(vertical: 8),
                      child: Text(text, style: style),
                    ),
                  ),
                  if (onBack != null)
                    Padding(
                      padding: const EdgeInsets.only(left: 12),
                      child: Material(
                        color: const Color(0xFF3A3A3A),
                        borderRadius: BorderRadius.circular(8),
                        child: InkWell(
                          canRequestFocus: false,
                          borderRadius: BorderRadius.circular(8),
                          onTap: onBack,
                          child: const Padding(
                            padding: EdgeInsets.symmetric(
                                horizontal: 12, vertical: 10),
                            child: Text('Put them back', style: style),
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

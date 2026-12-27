// Added by Soni Interiors, December 2026.

import 'dart:async';
import 'dart:collection';

/// Sends what is typed in the order in which the keys were pressed.
///
/// Letters take a detour through the text field of the system. Enter, the arrow
/// keys and the like do not. When somebody typed fast on a busy computer, such a
/// key was sent before the letters that were typed before it. Now it waits until
/// they have arrived.
class TypingOrder {
  TypingOrder(this._sendText);

  /// How long a key waits. A letter may never arrive, for example an accent that
  /// changes the next letter.
  static const patience = Duration(milliseconds: 200);

  /// A letter that did not arrive in this time is not coming any more.
  static const memory = Duration(seconds: 1);

  final void Function(String text) _sendText;

  /// What was pressed and not sent yet, the oldest first. Null stands for a
  /// letter that is still on its way, a function sends a key. The first one is
  /// always a letter, because a key with nothing before it is sent at once.
  final _pressed = Queue<void Function()?>();

  Timer? _limit;

  bool get _keyWaits => _pressed.any((send) => send != null);

  /// [count] letters were typed that come later through the text field.
  void letters(int count) {
    for (var i = 0; i < count; i++) {
      _pressed.add(null);
    }
    if (!_keyWaits) {
      _setLimit();
    }
  }

  /// A key was pressed that does not come through the text field.
  void key(void Function() send) {
    if (_pressed.isEmpty) {
      send();
      return;
    }
    final first = !_keyWaits;
    _pressed.add(send);
    if (first) {
      _setLimit();
    }
  }

  /// The text field brought [text].
  void text(String text) {
    var ready = StringBuffer();
    for (final letter in text.runes) {
      ready.writeCharCode(letter);
      if (_pressed.isNotEmpty) {
        _pressed.removeFirst();
      }
      if (_pressed.isNotEmpty && _pressed.first != null) {
        _sendText(ready.toString());
        ready = StringBuffer();
        while (_pressed.isNotEmpty && _pressed.first != null) {
          _pressed.removeFirst()!();
        }
      }
    }
    if (ready.isNotEmpty) {
      _sendText(ready.toString());
    }
    _setLimit();
  }

  void _setLimit() {
    _limit?.cancel();
    _limit = _pressed.isEmpty
        ? null
        : Timer(_keyWaits ? patience : memory, _stopWaiting);
  }

  void _stopWaiting() {
    final keys = _pressed.whereType<void Function()>().toList();
    _pressed.clear();
    _limit = null;
    for (final send in keys) {
      send();
    }
  }

  void dispose() {
    _limit?.cancel();
    _pressed.clear();
  }
}

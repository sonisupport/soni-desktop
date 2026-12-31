import 'dart:math';

/// Called when the next letters go to another place on the computer: a tap there, an arrow key and
/// so on. The visit page empties its text field then.
void Function()? soniNewPlace;

/// What the phone's keyboard changed in the hidden text field of a visit, as keys for the computer:
/// so many letters back, then the new ones.
///
/// The keyboard of a phone does not only add letters at the end. It corrects a word when the next
/// one begins, and it can delete a whole word at once.
class SoniTyped {
  const SoniTyped(this.back, this.text);

  /// How many letters the computer has to take back first.
  final int back;

  /// The new letters.
  final String text;

  /// The field is never empty, else the keyboard has nothing to delete: it starts with this many
  /// digits 1. They are never sent.
  static const filler = 1024;

  /// What stands in the field at the start. The line break keeps the digits apart from the first
  /// word, else the keyboard takes both for one word and corrects nothing.
  static final start = '${'1' * filler}\n';

  factory SoniTyped.between(String before, String now) {
    if (before.startsWith('1') && now.isNotEmpty && !now.startsWith('1')) {
      return SoniTyped(0, now); // Something was pasted over the whole field.
    }
    final first = _filler(before);
    final most = min(before.length, now.length);
    var same = 0;
    while (same < most && before.codeUnitAt(same) == now.codeUnitAt(same)) {
      same++;
    }
    if (same >= first) {
      // Some letters, for example most of the little pictures, have two halves.
      if (same > first && _isFirstHalf(before.codeUnitAt(same - 1))) same--;
      return SoniTyped(before.substring(same).runes.length, now.substring(same));
    }

    // The change reaches into the filler.
    var end = 0;
    while (end < most - same &&
        before.codeUnitAt(before.length - 1 - end) == now.codeUnitAt(now.length - 1 - end)) {
      end++;
    }
    final text = now.substring(same, now.length - end);
    if (text.isNotEmpty) return SoniTyped(0, text); // Typed further ahead in the field.
    return SoniTyped(max(1, before.substring(first).runes.length), '');
  }

  /// The start of the field is no longer whole: it has to begin afresh.
  static bool isUsedUp(String field) => !field.startsWith(start);

  static int _filler(String field) {
    final most = min(field.length, filler);
    var n = 0;
    while (n < most && field.codeUnitAt(n) == 0x31) {
      n++;
    }
    return n;
  }

  static bool _isFirstHalf(int unit) => unit >= 0xD800 && unit < 0xDC00;
}

/// The field was just emptied, but the keyboard did not know it yet: the new text goes on from the
/// old one.
bool soniStillOld(String old, String now) =>
    now.length > old.length &&
    now.startsWith(old) &&
    (old.length > SoniTyped.start.length || !now.startsWith(SoniTyped.start));

/// A phone's keyboard can hand over a word together with the Enter key behind it. Returns the word,
/// or null when that is not the case (several lines are a pasted text).
String? soniBeforeEnter(String text) {
  if (text.indexOf('\n') != text.length - 1 || text.isEmpty || text.contains('\x1b')) return null;
  return text.substring(0, text.length - (text.endsWith('\r\n') ? 2 : 1));
}

/// The same for PowerShell, where the Enter key is another sign.
String soniEnter(String text) {
  final word = soniBeforeEnter(text);
  return word == null ? text : '$word\r';
}

/// A key that leads to another place on the computer, such as Tab or an arrow.
bool soniMoves(String key) =>
    key.startsWith('VK_') && !const {'VK_BACK', 'VK_RETURN', 'VK_SPACE'}.contains(key);

// Names, order, search and the time of the lock, for the phone app.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
/// One computer as the phone shows it.
class SoniComputer {
  const SoniComputer({
    required this.id,
    this.alias = '',
    this.hostname = '',
    this.store = '',
    this.platform = '',
    this.online = false,
  });

  final String id;
  final String alias;
  final String hostname;
  final String store;
  final String platform;
  final bool online;

  bool get isWindows => platform.toLowerCase() == 'windows';

  /// The name from the console, else the computer's own name, else its number.
  String get name {
    if (alias.trim().isNotEmpty) return alias.trim();
    if (hostname.trim().isNotEmpty) return hostname.trim();
    return soniNumber(id);
  }

  /// True when every word that was typed is somewhere in this computer.
  bool fits(String typed) {
    final all = '$name $hostname $store $id'.toLowerCase();
    return typed
        .toLowerCase()
        .split(RegExp(r'\s+'))
        .where((word) => word.isNotEmpty)
        .every(all.contains);
  }
}

class SoniStore {
  const SoniStore(this.name, this.computers);
  final String name;
  final List<SoniComputer> computers;
}

/// 123456789 becomes "123 456 789". Everything else stays as it is.
String soniNumber(String id) {
  if (!RegExp(r'^\d{6,}$').hasMatch(id)) return id;
  final parts = <String>[];
  for (var end = id.length; end > 0; end -= 3) {
    parts.insert(0, id.substring(end > 3 ? end - 3 : 0, end));
  }
  return parts.join(' ');
}

/// What was typed as a computer number, without blanks and dashes. Empty when it is none.
String soniTyped(String text) {
  final number = text.replaceAll(RegExp(r'[\s\-.]'), '');
  return RegExp(r'^\d{6,16}$').hasMatch(number) ? number : '';
}

/// The computers by store, both in the order of the alphabet.
/// Computers without a store come last.
List<SoniStore> soniStores(Iterable<SoniComputer> computers) {
  final stores = <String, List<SoniComputer>>{};
  for (final one in computers) {
    stores.putIfAbsent(one.store.trim(), () => []).add(one);
  }
  int order(String a, String b) => a.toLowerCase().compareTo(b.toLowerCase());
  final names = stores.keys.toList()
    ..sort((a, b) => a.isEmpty == b.isEmpty ? order(a, b) : (a.isEmpty ? 1 : -1));
  return [
    for (final name in names)
      SoniStore(name.isEmpty ? 'Other computers' : name,
          stores[name]!..sort((a, b) => order(a.name, b.name)))
  ];
}

const soniLockAfter = Duration(minutes: 5);

/// True when the app was not used for five minutes. A time that is missing,
/// cannot be read or lies in the future counts as too long ago.
bool soniTooLongAgo(String lastUse, DateTime now) {
  final last = int.tryParse(lastUse);
  if (last == null) return true;
  final gone = now.millisecondsSinceEpoch - last;
  return gone < -60000 || gone >= soniLockAfter.inMilliseconds;
}

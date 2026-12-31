import 'dart:async';
import 'dart:convert';
import 'dart:math';

import 'package:flutter/material.dart';

/// What the visitor can draw on the screen of the other computer.
enum SoniMark { free, line, arrow, box, circle }

/// Red, yellow, green, blue, black: the same five as in soni_drawing.rs.
const soniDrawColors = [
  Color(0xFFE5262A),
  Color(0xFFFFC400),
  Color(0xFF1E9E4A),
  Color(0xFF1A73E8),
  Color(0xFF202124),
];

/// A mark as this window shows it, until the picture of the other computer brings it.
class SoniLine {
  SoniLine(this.kind, this.color, this.width, this.points);

  final SoniMark kind;
  final Color color;
  final double width;
  final List<Offset> points;
}

/// The pencil of one visit.
///
/// Every mark goes to the other computer in small packets and is drawn there, on the screen of
/// the person who is being helped. So it comes back with the picture, and is in a recording too.
/// Until then this window shows its own copy of it.
class SoniDraw extends ChangeNotifier {
  SoniDraw({required Future<void> Function(String order) send}) : _send = send;

  final Future<void> Function(String order) _send;

  /// Whether the console allows it in this visit; null as long as it was not heard.
  bool? may;

  /// The pencil is in the hand.
  bool on = false;

  SoniMark kind = SoniMark.free;
  int color = 0;

  /// Marks stay until they are cleared. Otherwise they fade after some seconds.
  bool stay = false;

  /// What this window shows itself at the moment, and a sign that it changed.
  final lines = <SoniLine>[];
  final drawn = ValueNotifier<int>(0);

  static const _pause = Duration(milliseconds: 40);
  static const _back = Duration(milliseconds: 700);
  static const _most = 400;

  SoniLine? _line;
  int _n = Random().nextInt(1 << 30);
  double _width = 5;
  bool _stays = false;
  int _color = 0;
  Offset _first = Offset.zero, _last = Offset.zero;
  final _fresh = <Offset>[];
  Timer? _timer;
  Future<void> _way = Future.value();
  bool _gone = false;

  /// Why nobody can draw on that computer, whatever the console says.
  String? never(
      {required String platform,
      required String version,
      required String person}) {
    if (platform != 'Windows') return 'Drawing works on Windows computers.';
    if (!soniNewEnough(version, const [1, 6, 0])) {
      return 'Drawing needs Soni Desktop 1.6.0 or newer on the other computer.'
          '${version.isEmpty ? '' : ' It has $version.'}';
    }
    if (person.isEmpty) {
      return 'Nobody is signed in there, so nobody would see a drawing.';
    }
    return null;
  }

  /// Why the pencil is gray, in the words of the button.
  String? why(
      {required String platform,
      required String version,
      required String person}) {
    final reason = never(platform: platform, version: version, person: person);
    if (reason != null) return reason;
    if (may == null) return 'One moment, the console is being asked.';
    return may! ? null : 'The console does not allow drawing in this visit.';
  }

  /// The other computer said whether drawing is allowed.
  void told(bool yes) {
    may = yes;
    if (yes && on) {
      // The visit broke off and came back while the pencil was in the hand.
      _say({'do': 'on'});
    }
    if (!yes) _drop();
    notifyListeners();
  }

  /// A visit begins, or comes back after a break. [known] is what another window of the same
  /// visit heard already.
  void renew([Object? known]) {
    _forget();
    may = null;
    if (known != null) {
      told(known == 'true');
    } else {
      notifyListeners();
    }
  }

  void toggle() => on ? putAway() : takeUp();

  void takeUp() {
    if (on || may != true) return;
    on = true;
    _say({'do': 'on'});
    notifyListeners();
  }

  void putAway() {
    if (!on) return;
    end();
    on = false;
    if (may == true) _say({'do': 'off'});
    notifyListeners();
  }

  void choose({SoniMark? kind, int? color, bool? stay}) {
    this.kind = kind ?? this.kind;
    this.color = color ?? this.color;
    this.stay = stay ?? this.stay;
    notifyListeners();
  }

  void undo() => _take('undo');

  void clear() => _take('clear');

  void _take(String what) {
    if (may != true) return;
    end();
    lines.clear();
    drawn.value++;
    _say({'do': what});
  }

  /// The mouse was pressed: [here] in this window, [there] on the other screen. [scale] is the
  /// size of the picture in this window, [high] the height of the other screen.
  void begin(Offset here, Offset there,
      {required double scale, required double high}) {
    if (!on || may != true) return;
    end();
    _n++;
    _width = (5 * high / 1080).clamp(4.0, 12.0).toDouble();
    _color = color;
    _stays = stay;
    _first = _last = there;
    _fresh
      ..clear()
      ..add(there);
    final line =
        SoniLine(kind, soniDrawColors[color], _width * scale, [here]);
    if (kind != SoniMark.free) line.points.add(here);
    _line = line;
    lines.add(line);
    drawn.value++;
    _hand(false);
  }

  void move(Offset here, Offset there) {
    final line = _line;
    if (line == null) return;
    if (line.kind == SoniMark.free) {
      // The mouse reports much more often than anybody can see.
      if ((there - _last).distance < 2) return;
      _fresh.add(there);
      line.points.add(here);
    } else {
      line.points.last = here;
    }
    _last = there;
    drawn.value++;
    _timer ??= Timer(_pause, () {
      _timer = null;
      _hand(false);
    });
  }

  void end() {
    final line = _line;
    if (line == null) return;
    _timer?.cancel();
    _timer = null;
    _hand(true);
    _line = null;
    Timer(_back, () {
      if (!_gone && lines.remove(line)) drawn.value++;
    });
  }

  /// Hands over what is new since the last packet.
  void _hand(bool end) {
    final line = _line;
    if (line == null) return;
    final at = <double>[];
    for (final point
        in line.kind == SoniMark.free ? _fresh : [_first, _last]) {
      at
        ..add((point.dx * 10).roundToDouble() / 10)
        ..add((point.dy * 10).roundToDouble() / 10);
    }
    _fresh.clear();
    do {
      final part = at.take(_most).toList();
      at.removeRange(0, part.length);
      if (part.isEmpty && !end) return;
      _say({
        'do': 'line',
        'n': _n,
        'kind': line.kind.name,
        'color': _color,
        'width': _width,
        'at': part,
        'end': end && at.isEmpty,
        'stay': _stays,
      });
    } while (at.isNotEmpty);
  }

  /// One packet after the other, in the order in which they were drawn.
  void _say(Map<String, Object> packet) {
    final order = 'draw ${jsonEncode(packet)}';
    _way = _way.then((_) => _send(order)).catchError((_) {});
  }

  void _drop() {
    on = false;
    _forget();
  }

  void _forget() {
    _timer?.cancel();
    _timer = null;
    _line = null;
    _fresh.clear();
    lines.clear();
    drawn.value++;
  }

  @override
  void dispose() {
    _gone = true;
    _timer?.cancel();
    drawn.dispose();
    super.dispose();
  }
}

/// Whether a version like 1.5.10 is at least [wanted].
bool soniNewEnough(String version, List<int> wanted) {
  final parts = version.split(RegExp(r'[^0-9]+'));
  for (var i = 0; i < wanted.length; i++) {
    final part = i < parts.length ? int.tryParse(parts[i]) ?? 0 : 0;
    if (part != wanted[i]) return part > wanted[i];
  }
  return true;
}

/// Draws marks the same way as the other computer does.
class SoniLinePainter extends CustomPainter {
  SoniLinePainter(this.lines, {super.repaint});

  final List<SoniLine> lines;

  static const _head = 4.5;

  @override
  void paint(Canvas canvas, Size size) {
    for (final line in lines) {
      final rim = 3 * line.width / 5;
      _draw(canvas, line, Colors.white.withOpacity(0.75), rim);
      _draw(canvas, line, line.color, 0);
    }
  }

  void _draw(Canvas canvas, SoniLine line, Color color, double rim) {
    final first = line.points.first, last = line.points.last;
    final filled = Paint()..color = color;
    final along = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = line.width + rim
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    // The mouse was pressed and did not move: a dot.
    if (line.points.every((point) => (point - first).distance < 1)) {
      canvas.drawCircle(first, line.width + rim / 2, filled);
      return;
    }
    switch (line.kind) {
      case SoniMark.free:
        canvas.drawPath(_through(line.points), along);
        break;
      case SoniMark.line:
        canvas.drawLine(first, last, along);
        break;
      case SoniMark.arrow:
        final length = (last - first).distance;
        final way = (last - first) / length;
        final head = min(line.width * _head, length);
        final neck = last - way * head;
        final side = Offset(-way.dy, way.dx) * (head / 2);
        if (length > head) canvas.drawLine(first, neck, along);
        final tip = Path()
          ..addPolygon([last, neck + side, neck - side], true);
        canvas.drawPath(tip, filled);
        if (rim > 0) canvas.drawPath(tip, along..strokeWidth = rim);
        break;
      case SoniMark.box:
        canvas.drawRect(Rect.fromPoints(first, last), along);
        break;
      case SoniMark.circle:
        canvas.drawOval(Rect.fromPoints(first, last), along);
        break;
    }
  }

  static Path _through(List<Offset> points) {
    final path = Path()..moveTo(points.first.dx, points.first.dy);
    for (var i = 1; i + 1 < points.length; i++) {
      final half = (points[i] + points[i + 1]) / 2;
      path.quadraticBezierTo(points[i].dx, points[i].dy, half.dx, half.dy);
    }
    return path..lineTo(points.last.dx, points.last.dy);
  }

  @override
  bool shouldRepaint(SoniLinePainter oldDelegate) =>
      oldDelegate.lines != lines;
}

import 'dart:convert';

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter_hbb/common/widgets/soni_draw.dart';
import 'package:flutter_hbb/desktop/widgets/soni_draw_layer.dart';
import 'package:flutter_test/flutter_test.dart';

/// A pencil whose packets are only written down.
class _Sent {
  _Sent() {
    draw = SoniDraw(send: (order) async {
      // No expect() here, it does not work while the time of a test is running.
      if (!order.startsWith('draw ')) throw order;
      all.add(jsonDecode(order.substring(5)) as Map<String, dynamic>);
    });
  }

  late final SoniDraw draw;
  final all = <Map<String, dynamic>>[];

  List<String> get what => [for (final packet in all) packet['do'] as String];
}

void _go(SoniDraw draw, List<double> at, {double scale = 0.5}) {
  final there = Offset(at[0], at[1]);
  draw.begin(there * scale, there, scale: scale, high: 1080);
}

void _to(SoniDraw draw, double x, double y, {double scale = 0.5}) =>
    draw.move(Offset(x, y) * scale, Offset(x, y));

const _here = (platform: 'Windows', version: '1.6.0', person: 'QB');

String? _why(SoniDraw draw,
        {String platform = 'Windows',
        String version = '1.6.0',
        String person = 'QB'}) =>
    draw.why(platform: platform, version: version, person: person);

void main() {
  test('versions are compared by their numbers', () {
    for (final good in ['1.6.0', '1.6.1', '1.10.0', '2.0', '1.6.0-2']) {
      expect(soniNewEnough(good, const [1, 6, 0]), true, reason: good);
    }
    for (final old in ['1.5.9', '1.5.10', '0.9.9', '', '1', 'x']) {
      expect(soniNewEnough(old, const [1, 6, 0]), false, reason: old);
    }
  });

  test('a gray pencil says why', () {
    final draw = _Sent().draw;
    expect(_why(draw, platform: 'Mac OS'),
        'Drawing works on Windows computers.');
    expect(_why(draw, version: '1.5.9'),
        'Drawing needs Soni Desktop 1.6.0 or newer on the other computer. It has 1.5.9.');
    expect(_why(draw, person: ''), startsWith('Nobody is signed in there'));
    expect(_why(draw), 'One moment, the console is being asked.');
    draw.told(false);
    expect(_why(draw), 'The console does not allow drawing in this visit.');
    draw.told(true);
    expect(_why(draw), null);
    expect(
        draw.never(
            platform: _here.platform,
            version: _here.version,
            person: _here.person),
        null);
  });

  test('nobody draws before the console has said yes', () async {
    final sent = _Sent();
    final draw = sent.draw;
    draw.toggle();
    expect(draw.on, false);
    draw.told(false);
    draw.toggle();
    expect(draw.on, false);
    draw.told(true);
    _go(draw, [1, 1]);
    draw
      ..end()
      ..putAway();
    await pumpEventQueue();
    expect(sent.all, isEmpty);
    draw.toggle();
    expect(draw.on, true);
    draw.toggle();
    expect(draw.on, false);
    await pumpEventQueue();
    expect(sent.what, ['on', 'off']);
  });

  testWidgets('a freehand line goes over in small pieces', (tester) async {
    final sent = _Sent();
    final draw = sent.draw
      ..told(true)
      ..takeUp();
    _go(draw, [10, 20]);
    await tester.pump();
    expect(sent.all.last, {
      'do': 'line',
      'n': sent.all.last['n'],
      'kind': 'free',
      'color': 0,
      'width': 5,
      'at': [10, 20],
      'end': false,
      'stay': false,
    });
    // Less than two pixels are no new point.
    _to(draw, 11, 21);
    _to(draw, 14, 20);
    _to(draw, 18.26, 20.04);
    await tester.pump(const Duration(milliseconds: 20));
    expect(sent.all.length, 2);
    await tester.pump(const Duration(milliseconds: 30));
    expect(sent.all.last['at'], [14, 20, 18.3, 20]);
    expect(draw.lines.single.points,
        const [Offset(5, 10), Offset(7, 10), Offset(9.13, 10.02)]);
    expect(draw.lines.single.width, 2.5);
    // The end is sent at once, with what is still missing or with nothing.
    _to(draw, 30, 20);
    draw.end();
    await tester.pump();
    expect(sent.all.last['at'], [30, 20]);
    expect(sent.all.last['end'], true);
    expect(sent.what, ['on', 'line', 'line', 'line']);
    // The own copy goes when the picture has brought the mark.
    expect(draw.lines.length, 1);
    await tester.pump(const Duration(milliseconds: 750));
    expect(draw.lines, isEmpty);

    _go(draw, [5, 5]);
    draw.end();
    await tester.pump(const Duration(seconds: 1));
    expect(sent.all[4]['n'], sent.all[3]['n'] + 1);
    expect(sent.all[5]['at'], isEmpty);
    expect(sent.all[5]['end'], true);
  });

  testWidgets('every other mark has a beginning and an end', (tester) async {
    final sent = _Sent();
    final draw = sent.draw
      ..told(true)
      ..takeUp()
      ..choose(kind: SoniMark.arrow, color: 3, stay: true);
    _go(draw, [10, 20]);
    // What is chosen while the mouse is down is for the next mark.
    draw.choose(color: 1, stay: false);
    _to(draw, 11, 20);
    _to(draw, 50, 60);
    await tester.pump(const Duration(milliseconds: 45));
    _to(draw, 70, 80);
    draw.end();
    await tester.pump();
    final lines = sent.all.skip(1).toList();
    expect([for (final packet in lines) packet['at']], [
      [10, 20, 10, 20],
      [10, 20, 50, 60],
      [10, 20, 70, 80],
    ]);
    expect([for (final packet in lines) packet['end']], [false, false, true]);
    for (final packet in lines) {
      expect(packet['kind'], 'arrow');
      expect(packet['color'], 3);
      expect(packet['stay'], true);
    }
    expect(draw.lines.single.points, const [Offset(5, 10), Offset(35, 40)]);
    await tester.pump(const Duration(seconds: 1));
  });

  testWidgets('a very fast line is sent in parts that fit', (tester) async {
    final sent = _Sent();
    final draw = sent.draw
      ..told(true)
      ..takeUp();
    _go(draw, [0, 0]);
    for (var i = 1; i <= 450; i++) {
      _to(draw, i * 3.0, 0);
    }
    draw.end();
    await tester.pump(const Duration(seconds: 1));
    final lines = sent.all.skip(2).toList();
    expect([for (final packet in lines) (packet['at'] as List).length],
        [400, 400, 100]);
    expect([for (final packet in lines) packet['end']], [false, false, true]);
    expect((lines.last['at'] as List)[98], 1350);
  });

  testWidgets('the packets arrive in the order they were drawn',
      (tester) async {
    final got = <int>[];
    var slow = 90;
    final draw = SoniDraw(send: (order) async {
      final packet = jsonDecode(order.substring(5)) as Map<String, dynamic>;
      // The first ones take the longest, and one gets lost.
      await Future.delayed(Duration(milliseconds: slow -= 20));
      if (packet['do'] == 'undo') throw 'lost';
      got.add((packet['at'] as List?)?.length ?? 0);
    });
    draw
      ..told(true)
      ..takeUp();
    _go(draw, [0, 0]);
    draw.undo();
    draw.choose(kind: SoniMark.line);
    _go(draw, [5, 5]);
    draw.end();
    await tester.pump(const Duration(seconds: 2));
    expect(got, [0, 2, 0, 4, 4]);
  });

  test('a line is as wide as the other screen needs it', () async {
    for (final (high, width) in [(1080.0, 5), (2160.0, 10), (600.0, 4), (9000.0, 12)]) {
      final sent = _Sent();
      sent.draw
        ..told(true)
        ..takeUp()
        ..begin(Offset.zero, Offset.zero, scale: 1, high: high)
        ..undo();
      await pumpEventQueue();
      expect(sent.all[1]['width'], width);
    }
  });

  testWidgets('after a break the pencil waits for the other computer',
      (tester) async {
    final sent = _Sent();
    final draw = sent.draw
      ..told(true)
      ..takeUp();
    _go(draw, [1, 1]);
    draw.renew();
    expect(draw.on, true);
    expect(draw.lines, isEmpty);
    await tester.pump();
    sent.all.clear();
    _go(draw, [2, 2]);
    _to(draw, 50, 50);
    draw
      ..undo()
      ..clear();
    await tester.pump(const Duration(seconds: 1));
    expect(sent.all, isEmpty);
    draw.told(true);
    _go(draw, [3, 3]);
    draw.end();
    await tester.pump(const Duration(seconds: 1));
    expect(sent.what, ['on', 'line', 'line']);
    // The console took the permission away.
    draw.told(false);
    expect(draw.on, false);
  });

  test('another window of the same visit knows it already', () {
    final draw = _Sent().draw;
    draw.renew('true');
    expect(draw.may, true);
    draw.renew('false');
    expect(draw.may, false);
    draw.renew(null);
    expect(draw.may, null);
  });

  group('the sheet', () {
    late _Sent sent;
    late List<String> below;

    Future<void> show(WidgetTester tester,
        {Size size = const Size(1000, 600), bool dark = false}) async {
      tester.view.physicalSize = size;
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      sent = _Sent();
      below = [];
      sent.draw
        ..told(true)
        ..takeUp();
      await tester.pumpWidget(MaterialApp(
        theme: dark ? ThemeData.dark() : ThemeData.light(),
        home: Scaffold(
          body: Stack(children: [
            Positioned.fill(
              child: Listener(
                behavior: HitTestBehavior.opaque,
                onPointerDown: (_) => below.add('press'),
                onPointerSignal: (_) => below.add('wheel'),
              ),
            ),
            Positioned.fill(
              child: AnimatedBuilder(
                animation: sent.draw,
                builder: (context, _) => sent.draw.on
                    ? SoniDrawSheet(
                        draw: sent.draw,
                        there: (at) => at * 2,
                        scale: () => 0.5,
                        high: (_) => 1080,
                      )
                    : const SizedBox.shrink(),
              ),
            ),
          ]),
        ),
      ));
      await tester.pump();
      sent.all.clear();
    }

    testWidgets('draws, and nothing under it is clicked', (tester) async {
      await show(tester);
      await tester.dragFrom(const Offset(300, 300), const Offset(100, 50),
          touchSlopX: 0, touchSlopY: 0);
      await tester.pump(const Duration(seconds: 1));
      expect(sent.all.first['at'], [600, 600]);
      expect(sent.all.last['at'], [800, 700]);
      expect(sent.all.last['end'], true);
      sent.all.clear();
      // The right button and the wheel do nothing.
      await tester.tapAt(const Offset(300, 300), buttons: kSecondaryButton);
      await tester.sendEventToBinding(const PointerScrollEvent(
          position: Offset(300, 300), scrollDelta: Offset(0, 40)));
      await tester.pump(const Duration(seconds: 1));
      expect(sent.all, isEmpty);
      expect(below, isEmpty);
      // The pencil is put away: the mouse is for the other computer again.
      await tester.tap(find.text('Done'));
      await tester.pump(const Duration(seconds: 1));
      expect(sent.what, ['off']);
      await tester.tapAt(const Offset(300, 300));
      expect(below, ['press']);
    });

    testWidgets('has all tools in its bar', (tester) async {
      await show(tester);
      for (final (name, kind) in [
        ('Line', 'line'),
        ('Arrow', 'arrow'),
        ('Box', 'box'),
        ('Circle', 'circle'),
        ('Freehand', 'free'),
      ]) {
        await tester.tap(find.byTooltip(name));
        await tester.pump();
        sent.all.clear();
        await tester.tapAt(const Offset(300, 300));
        await tester.pump(const Duration(seconds: 1));
        expect(sent.all.first['kind'], kind);
      }
      for (final (i, name)
          in ['Red', 'Yellow', 'Green', 'Blue', 'Black'].indexed) {
        await tester.tap(find.byTooltip(name));
        await tester.pump();
        expect(sent.draw.color, i);
      }
      await tester.tap(find.byTooltip('Marks fade after a few seconds'));
      await tester.pump(const Duration(seconds: 1));
      expect(sent.draw.stay, true);
      expect(find.byTooltip('Marks stay until you clear them'), findsOneWidget);
      sent.all.clear();
      await tester.tap(find.byTooltip('Take back the last mark'));
      await tester.tap(find.byTooltip('Clear everything'));
      await tester.pump(const Duration(seconds: 1));
      expect(sent.what, ['undo', 'clear']);
      expect(below, isEmpty);
    });

    testWidgets('can be moved, and stays in the window', (tester) async {
      await show(tester, dark: true);
      Rect bar() => tester.getRect(find.byType(FittedBox));
      expect(bar().top, 72);
      expect(bar().center.dx, 500);
      final grip = find.byTooltip('Move this bar');
      await tester.drag(grip, const Offset(-60, 200), warnIfMissed: false);
      await tester.pump();
      expect(bar().top, greaterThan(200));
      expect(bar().center.dx, lessThan(480));
      await tester.drag(grip, const Offset(-2000, 2000), warnIfMissed: false);
      await tester.pump();
      expect(bar().left, 8);
      expect(bar().bottom, 592);
      // It does not have to come back from far outside.
      await tester.drag(grip, const Offset(100, -100), warnIfMissed: false);
      await tester.pump();
      expect(bar().left, greaterThan(60));
      expect(sent.all, isEmpty);
    });

    testWidgets('fits into a small window', (tester) async {
      await show(tester, size: const Size(320, 240));
      final bar = tester.getRect(find.byType(FittedBox));
      expect(bar.left, greaterThanOrEqualTo(8));
      expect(bar.right, lessThanOrEqualTo(312));
      await tester.tap(find.text('Done'));
      await tester.pump(const Duration(seconds: 1));
      expect(sent.draw.on, false);
    });

    testWidgets('says so while the console is being asked', (tester) async {
      await show(tester);
      sent.draw.renew();
      await tester.pump();
      expect(find.text('One moment, the console is being asked.'),
          findsOneWidget);
      expect(find.byTooltip('Arrow'), findsNothing);
      await tester.tapAt(const Offset(300, 300));
      await tester.pump(const Duration(seconds: 1));
      expect(sent.all, isEmpty);
      expect(below, isEmpty);
      expect(find.text('Done'), findsOneWidget);
    });

    testWidgets('shows every kind at once', (tester) async {
      await show(tester);
      for (final kind in SoniMark.values) {
        sent.draw.choose(kind: kind);
        for (final to in [
          const Offset(400, 400),
          const Offset(300, 400),
          const Offset(301, 300),
          const Offset(300, 300),
        ]) {
          final mouse =
              await tester.startGesture(const Offset(300, 300), kind: PointerDeviceKind.mouse);
          await mouse.moveTo(to);
          await tester.pump();
          expect(tester.takeException(), null, reason: '$kind $to');
          await mouse.up();
          await tester.pump();
        }
      }
      expect(sent.draw.lines.length, 20);
      await tester.pump(const Duration(seconds: 1));
      expect(sent.draw.lines, isEmpty);
    });
  });
}

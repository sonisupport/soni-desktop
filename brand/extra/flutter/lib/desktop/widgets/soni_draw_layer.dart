import 'dart:math';

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter_hbb/common/widgets/soni_draw.dart';
import 'package:flutter_hbb/consts.dart';
import 'package:flutter_hbb/models/model.dart';

/// The pencil over the picture of the other computer. While it is in the hand, the mouse draws
/// and does not move anything there.
class SoniDrawLayer extends StatelessWidget {
  const SoniDrawLayer({super.key, required this.ffi});

  final FFI ffi;

  @override
  Widget build(BuildContext context) {
    final model = ffi.ffiModel;
    final draw = model.draw;
    return AnimatedBuilder(
      animation: Listenable.merge([model, draw]),
      builder: (context, _) {
        if (!draw.on) return const SizedBox.shrink();
        final pi = model.pi;
        if (draw.never(
                platform: pi.platform,
                version: pi.version,
                person: pi.username) !=
            null) {
          // The person there signed out.
          WidgetsBinding.instance.addPostFrameCallback((_) => draw.putAway());
          return const SizedBox.shrink();
        }
        return SoniDrawSheet(
          draw: draw,
          there: _there,
          scale: () => ffi.canvasModel.scale,
          high: _high,
        );
      },
    );
  }

  /// Which place of the other screen lies under a place of this window.
  Offset? _there(Offset at) {
    // "Up" gives an answer outside of the picture too.
    final found = ffi.inputModel.handlePointerDevicePos(
        kPointerEventKindMouse,
        at.dx,
        max(0.0, at.dy),
        false,
        kMouseEventTypeUp);
    if (found == null) return null;
    return Offset(found.x.toDouble(), found.y.toDouble());
  }

  /// The height of the screen on which a place lies.
  double _high(Offset there) {
    for (final display in ffi.ffiModel.pi.displays) {
      final screen = Rect.fromLTWH(display.x, display.y,
          display.width.toDouble(), display.height.toDouble());
      if (screen.contains(there)) return screen.height;
    }
    return ffi.ffiModel.rect?.height ?? 1080;
  }
}

/// The sheet that takes the mouse, and the small bar with the tools.
class SoniDrawSheet extends StatelessWidget {
  const SoniDrawSheet(
      {super.key,
      required this.draw,
      required this.there,
      required this.scale,
      required this.high});

  final SoniDraw draw;
  final Offset? Function(Offset at) there;
  final double Function() scale;
  final double Function(Offset there) high;

  void _press(PointerDownEvent event) {
    final to = there(event.position);
    if (event.buttons != kPrimaryButton || to == null) return;
    draw.begin(event.localPosition, to, scale: scale(), high: high(to));
  }

  void _move(PointerMoveEvent event) {
    final to = there(event.position);
    if (to != null) draw.move(event.localPosition, to);
  }

  @override
  Widget build(BuildContext context) {
    return Stack(
      fit: StackFit.expand,
      children: [
        MouseRegion(
          cursor: draw.may == true
              ? SystemMouseCursors.precise
              : SystemMouseCursors.wait,
          child: Listener(
            behavior: HitTestBehavior.opaque,
            onPointerDown: _press,
            onPointerMove: _move,
            onPointerUp: (_) => draw.end(),
            onPointerCancel: (_) => draw.end(),
            child: ClipRect(
              child: CustomPaint(
                painter: SoniLinePainter(draw.lines, repaint: draw.drawn),
                size: Size.infinite,
              ),
            ),
          ),
        ),
        _Bar(draw: draw),
      ],
    );
  }
}

class _Bar extends StatefulWidget {
  const _Bar({required this.draw});

  final SoniDraw draw;

  @override
  State<_Bar> createState() => _BarState();
}

class _BarState extends State<_Bar> {
  /// How far the bar was moved from its place under the toolbar.
  final _moved = ValueNotifier(Offset.zero);
  final _bar = GlobalKey();
  Size? _page, _size;

  static const _kinds = {
    SoniMark.free: ('Freehand', Icons.gesture),
    SoniMark.line: ('Line', Icons.horizontal_rule),
    SoniMark.arrow: ('Arrow', Icons.north_east),
    SoniMark.box: ('Box', Icons.crop_square),
    SoniMark.circle: ('Circle', Icons.circle_outlined),
  };
  static const _colors = ['Red', 'Yellow', 'Green', 'Blue', 'Black'];

  @override
  void dispose() {
    _moved.dispose();
    super.dispose();
  }

  /// The sizes are asked for before the first move: after it, the bar waits to be placed anew.
  void _grip(DragDownDetails _) {
    _page = context.size;
    _size = _bar.currentContext?.size;
  }

  void _drag(DragUpdateDetails details) {
    final page = _page, bar = _size;
    if (page == null || bar == null) return;
    final at = _Place.at(page, bar, _moved.value + details.delta);
    _moved.value = at - _Place.home(page, bar);
  }

  @override
  Widget build(BuildContext context) {
    final draw = widget.draw;
    final dark = Theme.of(context).brightness == Brightness.dark;
    final ink = dark ? Colors.white70 : const Color(0xFF444444);
    final line = Container(
        width: 1,
        height: 20,
        margin: const EdgeInsets.symmetric(horizontal: 6),
        color: ink.withOpacity(0.25));
    return CustomSingleChildLayout(
      delegate: _Place(_moved),
      child: FittedBox(
        key: _bar,
        fit: BoxFit.scaleDown,
        child: MouseRegion(
          child: Material(
            elevation: 6,
            color: dark ? const Color(0xFF2B2B2F) : Colors.white,
            borderRadius: BorderRadius.circular(10),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 4),
              child: Row(mainAxisSize: MainAxisSize.min, children: [
                Tooltip(
                  message: 'Move this bar',
                  child: MouseRegion(
                    cursor: SystemMouseCursors.move,
                    child: GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onPanDown: _grip,
                      onPanUpdate: _drag,
                      child: SizedBox(
                        width: 20,
                        height: 32,
                        child: Icon(Icons.drag_indicator,
                            size: 18, color: ink.withOpacity(0.6)),
                      ),
                    ),
                  ),
                ),
                if (draw.may != true)
                  Padding(
                    padding: const EdgeInsets.symmetric(horizontal: 8),
                    child: Text('One moment, the console is being asked.',
                        style: TextStyle(fontSize: 13, color: ink)),
                  )
                else ...[
                  for (final kind in _kinds.entries)
                    _Tool(
                      name: kind.value.$1,
                      chosen: draw.kind == kind.key,
                      onTap: () => draw.choose(kind: kind.key),
                      child: Icon(kind.value.$2,
                          size: 18,
                          color: draw.kind == kind.key ? Colors.white : ink),
                    ),
                  line,
                  for (var i = 0; i < soniDrawColors.length; i++)
                    _Tool(
                      name: _colors[i],
                      onTap: () => draw.choose(color: i),
                      child: Container(
                        width: draw.color == i ? 22 : 16,
                        height: draw.color == i ? 22 : 16,
                        decoration: BoxDecoration(
                          shape: BoxShape.circle,
                          color: soniDrawColors[i],
                          border: Border.all(
                              color: draw.color == i ? ink : Colors.white70,
                              width: draw.color == i ? 2 : 1),
                        ),
                      ),
                    ),
                  line,
                  _Tool(
                    name: draw.stay
                        ? 'Marks stay until you clear them'
                        : 'Marks fade after a few seconds',
                    chosen: draw.stay,
                    onTap: () => draw.choose(stay: !draw.stay),
                    child: Icon(
                        draw.stay ? Icons.push_pin : Icons.push_pin_outlined,
                        size: 18,
                        color: draw.stay ? Colors.white : ink),
                  ),
                  _Tool(
                    name: 'Take back the last mark',
                    onTap: draw.undo,
                    child: Icon(Icons.undo, size: 18, color: ink),
                  ),
                  _Tool(
                    name: 'Clear everything',
                    onTap: draw.clear,
                    child: Icon(Icons.delete_outline, size: 18, color: ink),
                  ),
                ],
                const SizedBox(width: 6),
                TextButton(
                  onPressed: draw.putAway,
                  style: TextButton.styleFrom(
                      minimumSize: const Size(56, 32),
                      padding: const EdgeInsets.symmetric(horizontal: 12)),
                  child: const Text('Done'),
                ),
              ]),
            ),
          ),
        ),
      ),
    );
  }
}

/// In the middle under the toolbar, or where the person moved it, and never out of the window.
class _Place extends SingleChildLayoutDelegate {
  _Place(this.moved) : super(relayout: moved);

  final ValueNotifier<Offset> moved;

  static const _gap = 8.0, _top = 72.0;

  static Offset home(Size page, Size bar) =>
      Offset((page.width - bar.width) / 2, _top);

  static Offset at(Size page, Size bar, Offset moved) {
    final wanted = home(page, bar) + moved;
    return Offset(
      min(max(wanted.dx, _gap), max(_gap, page.width - bar.width - _gap)),
      min(max(wanted.dy, _gap), max(_gap, page.height - bar.height - _gap)),
    );
  }

  @override
  BoxConstraints getConstraintsForChild(BoxConstraints constraints) =>
      constraints.deflate(const EdgeInsets.all(_gap)).loosen();

  @override
  Offset getPositionForChild(Size size, Size childSize) =>
      at(size, childSize, moved.value);

  @override
  bool shouldRelayout(_Place oldDelegate) => oldDelegate.moved != moved;
}

class _Tool extends StatelessWidget {
  const _Tool(
      {required this.name,
      required this.onTap,
      required this.child,
      this.chosen = false});

  final String name;
  final VoidCallback onTap;
  final Widget child;
  final bool chosen;

  @override
  Widget build(BuildContext context) {
    return Tooltip(
      message: name,
      child: InkWell(
        borderRadius: BorderRadius.circular(6),
        onTap: onTap,
        child: Ink(
          width: 32,
          height: 32,
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(6),
            color: chosen ? const Color(0xFF0071FF) : null,
          ),
          child: Center(child: child),
        ),
      ),
    );
  }
}

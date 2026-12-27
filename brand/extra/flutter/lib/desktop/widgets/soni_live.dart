// The live connection light in the corner of the window.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
//
// Nothing here is a guess. The background service asks the server every five
// seconds and writes down when the last answer came in and how long it took.
// In a remote session the other computer sends a small test every second.
import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/common/widgets/soni_dot.dart';
import 'package:flutter_hbb/consts.dart';
import 'package:flutter_hbb/desktop/pages/remote_page.dart';
import 'package:flutter_hbb/desktop/pages/terminal_page.dart';
import 'package:flutter_hbb/desktop/widgets/tabbar_widget.dart';
import 'package:flutter_hbb/models/model.dart';
import 'package:flutter_hbb/models/platform_model.dart';
import 'package:get/get.dart';

enum LiveState { connected, waiting, lost, off }

Color liveColor(LiveState state) {
  switch (state) {
    case LiveState.connected:
      return const Color(0xFF1E9E4A);
    case LiveState.waiting:
      return const Color(0xFFE59400);
    case LiveState.lost:
      return const Color(0xFFD93025);
    case LiveState.off:
      return const Color(0xFF8A8F94);
  }
}

/// A small light with a text. The ring moves once for each real answer.
class LivePill extends StatefulWidget {
  const LivePill({
    Key? key,
    required this.state,
    required this.text,
    required this.tip,
    required this.beat,
    this.onTap,
  }) : super(key: key);

  final LiveState state;
  final String text;
  final String tip;
  final int beat;
  final VoidCallback? onTap;

  @override
  State<LivePill> createState() => _LivePillState();
}

class _LivePillState extends State<LivePill> {
  // The ring grows in three steps. A smooth ring would draw the whole window
  // sixty times a second, all day, and a computer without a strong graphics
  // chip has better things to do.
  static const _steps = 3;
  final ValueNotifier<int> _step = ValueNotifier<int>(_steps);
  Timer? _timer;

  @override
  void didUpdateWidget(LivePill oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.beat == widget.beat) return;
    _timer?.cancel();
    if (MediaQuery.of(context).disableAnimations) return;
    _step.value = 0;
    _timer = Timer.periodic(const Duration(milliseconds: 170), (timer) {
      _step.value += 1;
      if (_step.value >= _steps) timer.cancel();
    });
  }

  @override
  void dispose() {
    _timer?.cancel();
    _step.dispose();
    super.dispose();
  }

  Widget _light(Color color) => SizedBox(
        width: 16,
        height: 16,
        child: ValueListenableBuilder<int>(
          valueListenable: _step,
          builder: (context, step, child) {
            final grown = (step + 1) / (_steps + 1);
            return Stack(
              alignment: Alignment.center,
              children: [
                if (step < _steps)
                  Container(
                    width: 8 + 8 * grown,
                    height: 8 + 8 * grown,
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      color: color.withOpacity(0.6 * (1 - grown)),
                    ),
                  ),
                child!,
              ],
            );
          },
          child: Container(
            width: 8,
            height: 8,
            decoration: BoxDecoration(shape: BoxShape.circle, color: color),
          ),
        ),
      );

  @override
  Widget build(BuildContext context) {
    final color = liveColor(widget.state);
    final dark = Theme.of(context).brightness == Brightness.dark;
    return Tooltip(
      message: widget.tip,
      waitDuration: const Duration(milliseconds: 300),
      child: InkWell(
        borderRadius: BorderRadius.circular(11),
        onTap: widget.onTap,
        child: Container(
          height: 22,
          padding: const EdgeInsets.only(left: 4, right: 9),
          decoration: BoxDecoration(
            color: color.withOpacity(dark ? 0.22 : 0.10),
            border: Border.all(color: color.withOpacity(0.5)),
            borderRadius: BorderRadius.circular(11),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              _light(color),
              const SizedBox(width: 3),
              Text(
                widget.text,
                maxLines: 1,
                style: TextStyle(
                  fontSize: 11.5,
                  height: 1.1,
                  fontWeight: FontWeight.w600,
                  color: dark ? Colors.white : const Color(0xFF26292C),
                ),
              ),
            ],
          ),
        ),
      ),
    ).marginSymmetric(horizontal: 6);
  }
}

/// What the background service last said about the server.
class LiveInfo {
  const LiveInfo({
    this.state = LiveState.waiting,
    this.delayMs = 0,
    this.seenMs = -1,
    this.visitors = 0,
    this.beat = 0,
  });

  final LiveState state;
  final int delayMs;
  final int seenMs;
  final int visitors;
  final int beat;

  String get text {
    switch (state) {
      case LiveState.connected:
        return delayMs > 0 ? 'Connected · $delayMs ms' : 'Connected';
      case LiveState.waiting:
        return 'Connecting';
      case LiveState.lost:
        return 'Not connected';
      case LiveState.off:
        return 'Switched off';
    }
  }

  String get seenText {
    if (seenMs < 0) return 'no answer yet';
    final seconds = seenMs ~/ 1000;
    if (seconds < 1) return 'just now';
    if (seconds < 120) return '$seconds s ago';
    return '${seconds ~/ 60} min ago';
  }

  String get visitorsText => visitors == 0
      ? 'nobody'
      : (visitors == 1 ? '1 person' : '$visitors people');
}

/// The light for the main window: this computer and the Soni Desktop server.
class MainLive extends StatefulWidget {
  const MainLive({Key? key}) : super(key: key);

  @override
  State<MainLive> createState() => _MainLiveState();
}

class _MainLiveState extends State<MainLive> {
  final Rx<LiveInfo> _info = const LiveInfo().obs;
  Timer? _timer;
  bool _busy = false;
  // When the answers stopped, as long as none came back.
  DateTime? _silentSince;

  @override
  void initState() {
    super.initState();
    _read();
    _timer = Timer.periodic(const Duration(seconds: 1), (_) => _read());
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  Future<void> _read() async {
    if (_busy) return;
    _busy = true;
    try {
      final status =
          jsonDecode(await bind.mainGetConnectStatus()) as Map<String, dynamic>;
      final off = await mainGetBoolOption(kOptionStopService);
      final number = status['status_num'] as int? ?? -1;
      final seen = status['seen_ms'] as int? ?? -1;
      final old = _info.value;
      LiveState state;
      if (off) {
        state = LiveState.off;
        _silentSince = null;
      } else if (number > 0 && seen <= 9000) {
        state = LiveState.connected;
        _silentSince = null;
      } else {
        // The service asks every 5 seconds, so 9 seconds is one lost answer.
        final since = _silentSince ??= DateTime.now();
        final long = DateTime.now().difference(since).inSeconds >= 15;
        state = number < 0 || long ? LiveState.lost : LiveState.waiting;
      }
      // With the service off this window still asks the server itself.
      dotsAreTrue.value =
          state == LiveState.connected || state == LiveState.off;
      final fresh = state == LiveState.connected &&
          seen >= 0 &&
          (old.seenMs < 0 || seen < old.seenMs);
      _info.value = LiveInfo(
        state: state,
        delayMs: status['latency_ms'] as int? ?? 0,
        seenMs: seen,
        visitors: status['video_conn_count'] as int? ?? 0,
        beat: old.beat + (fresh ? 1 : 0),
      );
    } catch (e) {
      debugPrint('live light: $e');
    } finally {
      _busy = false;
    }
  }

  @override
  Widget build(BuildContext context) => Obx(() {
        final info = _info.value;
        return LivePill(
          state: info.state,
          text: info.text,
          tip: 'Soni Desktop server: ${info.text}\n'
              'Last answer: ${info.seenText}\n'
              'Click for details',
          beat: info.beat,
          onTap: () => showLiveDetails(_info),
        );
      });
}

String? troubleshooterPath() {
  if (!isWindows) return null;
  final path = '${File(Platform.resolvedExecutable).parent.path}'
      '\\SoniDesktopTroubleshooter.exe';
  return File(path).existsSync() ? path : null;
}

Future<void> openTroubleshooter() async {
  final path = troubleshooterPath();
  if (path == null) return;
  try {
    await Process.start(path, const [], mode: ProcessStartMode.detached);
  } catch (e) {
    showToast('Windows did not open the troubleshooter');
  }
}

void showLiveDetails(Rx<LiveInfo> info) {
  Widget line(String name, String value, {Color? color}) => Row(
        children: [
          SizedBox(width: 190, child: Text(name)),
          Expanded(
            child: Text(value,
                style: TextStyle(fontWeight: FontWeight.w600, color: color)),
          ),
        ],
      ).marginOnly(bottom: 8);

  gFFI.dialogManager.show((setState, close, context) {
    return CustomAlertDialog(
      title: const Text('Connection'),
      content: Obx(() {
        final i = info.value;
        final on = i.state == LiveState.connected;
        return Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            line('Soni Desktop server',
                on ? 'Connected' : i.text, color: liveColor(i.state)),
            line('Answer time', on && i.delayMs > 0 ? '${i.delayMs} ms' : '-'),
            line('Last answer', i.seenText),
            line('Connected to this computer', i.visitorsText),
            if (i.state == LiveState.off)
              const Text('The background service is switched off, so nobody '
                  'can reach this computer. Press Start service.'),
            if (i.state == LiveState.lost)
              const Text('Check the internet connection of this computer '
                  'first. Soni Desktop keeps trying by itself.'),
          ],
        );
      }),
      actions: [
        if (info.value.state == LiveState.off)
          dialogButton('Start service', onPressed: () async {
            close();
            await start_service(true);
          }),
        if (troubleshooterPath() != null)
          dialogButton('Troubleshooter', isOutline: true, onPressed: () {
            close();
            openTroubleshooter();
          }),
        dialogButton('Close', onPressed: () => close()),
      ],
      onCancel: close,
    );
  });
}

/// The light for a remote session: this computer and the other computer.
class SessionLive extends StatefulWidget {
  const SessionLive({Key? key, required this.tabController}) : super(key: key);

  final DesktopTabController tabController;

  @override
  State<SessionLive> createState() => _SessionLiveState();
}

class _SessionLiveState extends State<SessionLive> {
  Timer? _timer;

  @override
  void initState() {
    super.initState();
    _timer = Timer.periodic(const Duration(seconds: 1), (_) {
      if (mounted) setState(() {});
    });
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  FFI? _session() {
    final state = widget.tabController.state.value;
    if (state.tabs.isEmpty) return null;
    try {
      final page = state.selectedTabInfo.page;
      if (page is RemotePage) return page.ffi;
      if (page is TerminalPage) return page.ffi;
    } catch (_) {
      // The page is still being made.
    }
    return null;
  }

  @override
  Widget build(BuildContext context) {
    final session = _session();
    final model = session?.qualityMonitorModel;
    final last = model?.lastAnswer;
    var state = LiveState.waiting;
    var text = 'Connecting';
    if (session?.ffiModel.ended == true) {
      state = LiveState.lost;
      text = 'Not connected';
    } else if (model != null && last != null) {
      final seconds = DateTime.now().difference(last).inSeconds;
      if (seconds < 4 && session?.ffiModel.signedIn != true) {
        text = 'Not signed in yet';
      } else if (seconds < 4) {
        state = LiveState.connected;
        final delay = int.tryParse(model.data.delay ?? '') ?? 0;
        text = delay > 0 ? 'Live · $delay ms' : 'Live';
      } else if (seconds < 15) {
        text = 'No answer for $seconds s';
      } else {
        state = LiveState.lost;
        text = 'Connection lost';
      }
    }
    return LivePill(
      state: state,
      text: text,
      tip: 'The other computer answers every second.\n'
          'The number is the delay between the two computers.',
      beat: model?.answers ?? 0,
    );
  }
}

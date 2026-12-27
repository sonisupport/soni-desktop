// The small dot on the card of a computer: online, offline or not known.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'package:flutter/material.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/consts.dart';
import 'package:get/get.dart';
import 'package:window_manager/window_manager.dart';

/// False while this computer has no connection to the server. Then nobody can
/// say which computers are online, and an old green dot would be wrong.
final RxBool dotsAreTrue = true.obs;

/// How often an open window asks that is not in front.
const kQuietAsk = Duration(seconds: 20);

DateTime _looked = DateTime.fromMillisecondsSinceEpoch(0);
bool _hidden = false;

/// Nobody looks at a window that is minimized or closed to the tray. The
/// answer is at most three seconds old.
Future<bool> nobodyLooks() async {
  final now = DateTime.now();
  if (now.difference(_looked).inSeconds < 3) return _hidden;
  _looked = now;
  try {
    _hidden = await windowManager.isMinimized() ||
        !await windowManager.isVisible();
  } catch (_) {
    _hidden = false;
  }
  return _hidden;
}

Widget onlineDot(double rightPadding, bool online) => Obx(() {
      final known = dotsAreTrue.value;
      return Tooltip(
        message: known
            ? translate(online ? 'Online' : 'Offline')
            : 'Not known while this computer is not connected',
        waitDuration: const Duration(seconds: 1),
        child: Padding(
          padding: EdgeInsets.fromLTRB(0, 4, rightPadding, 4),
          child: CircleAvatar(
            radius: 3,
            backgroundColor: !known
                ? const Color(0xFF8A8F94)
                : (online ? Colors.green : kColorWarn),
          ),
        ),
      );
    });
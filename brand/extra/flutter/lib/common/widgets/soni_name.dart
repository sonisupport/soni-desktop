// What a visit is called in its tab and in the title of its window: the name that the computer
// has in the console. The other computer tells it when the visit begins.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.

import 'dart:convert';

import 'package:desktop_multi_window/desktop_multi_window.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/common/widgets/soni_words.dart';
import 'package:flutter_hbb/desktop/widgets/tabbar_widget.dart';
import 'package:flutter_hbb/main.dart';
import 'package:flutter_hbb/models/platform_model.dart';
import 'package:get/get.dart';

/// Counts the names that came with a visit. The tabs look at it, so they show a new name at
/// once.
final RxInt _told = 0.obs;

/// The name for the tab with this label.
String nameOfVisit(String label) {
  _told.value;
  return visitName(label, _nameOf);
}

/// The name that this user gave the computer, else the one that it told at its last visit.
String? _nameOf(String id) {
  final own = bind.mainGetPeerOptionSync(id: id, key: 'alias');
  if (own.isNotEmpty) return own;
  try {
    final told = jsonDecode(bind.mainGetPeerSync(id: id))['info']['hostname'];
    return told is String && told.isNotEmpty ? told : null;
  } catch (e) {
    debugPrint('No name for $id: $e');
    return null;
  }
}

/// The other computer has just told its name. It goes into the tab and into the window's title.
void nameTold() {
  final window = kWindowId;
  if (!isDesktop ||
      window == null ||
      !Get.isRegistered<DesktopTabController>()) {
    return;
  }
  _told.value++;
  final tabs = Get.find<DesktopTabController>().state.value;
  if (tabs.tabs.isNotEmpty) {
    WindowController.fromWindowId(window)
        .setTitle(getWindowNameWithId(tabs.selectedTabInfo.key));
  }
}

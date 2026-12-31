// "Switch user" and "Sign out" in the menu of a visit, for Windows computers.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'package:flutter/material.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/consts.dart';
import 'package:flutter_hbb/models/model.dart';
import 'package:flutter_hbb/models/platform_model.dart';

/// The app on the other computer knows these two since this version.
const _kSince = '1.5.8';

/// Somebody has to be signed in there, and the visitor needs mouse and keyboard.
bool canSignOut(FfiModel model) =>
    !model.viewOnly &&
    model.keyboard &&
    model.pi.platform == kPeerPlatformWindows &&
    model.pi.username.isNotEmpty &&
    versionCmp(model.pi.version, _kSince) >= 0;

/// Their programs stay open. The sign-in screen appears.
void switchUser(SessionID sessionId) => _order(sessionId, 'switch-user');

/// Asks first, because open programs are closed.
void askForSignOut(
    PeerInfo pi, SessionID sessionId, OverlayDialogManager dialogs) {
  dialogs.show((setState, close, context) {
    void signOut() {
      _order(sessionId, 'sign-out');
      close();
    }

    return CustomAlertDialog(
      title: Text('Sign out ${pi.username}?'),
      content: Text('This closes all programs on ${pi.hostname}. Anything that '
          'is not saved there is lost. You come back at the sign-in screen.'),
      actions: [
        dialogButton('Cancel', onPressed: close, isOutline: true),
        dialogButton('Sign out', onPressed: signOut),
      ],
      onSubmit: signOut,
      onCancel: close,
    );
  });
}

void _order(SessionID sessionId, String order) => bind.sessionSetCommon(
    sessionId: sessionId, key: 'soni-order', value: order);

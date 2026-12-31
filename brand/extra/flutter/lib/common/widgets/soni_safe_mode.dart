// "Restart in safe mode" in the menu of a visit, for administrators and Windows computers.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'package:flutter/material.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/consts.dart';
import 'package:flutter_hbb/models/model.dart';
import 'package:flutter_hbb/models/platform_model.dart';
import 'package:flutter_hbb/models/user_model.dart';

const kSafeMode = 'Restart in safe mode';

/// The app on the other computer knows the order since this version.
const _kSince = '1.6.1';

/// The other computer asks the console once more whether the visitor is an administrator.
bool canStartSafe(FfiModel model) =>
    model.permissions['restart'] != false &&
    model.pi.platform == kPeerPlatformWindows &&
    versionCmp(model.pi.version, _kSince) >= 0 &&
    // A visit has its own window, and that one knows only what the app has written down.
    UserModel.getLocalUserInfo()?['is_admin'] == true;

/// Asks first, because open programs are closed.
void askForSafeMode(
    PeerInfo pi, SessionID sessionId, OverlayDialogManager dialogs) {
  dialogs.show((setState, close, context) {
    void restart() {
      bind.sessionSetCommon(
          sessionId: sessionId, key: 'soni-order', value: 'safe-mode');
      close();
    }

    return CustomAlertDialog(
      title: Text('Restart ${pi.hostname} in safe mode?'),
      content: const SafeModeWords(),
      actions: [
        dialogButton('Cancel', onPressed: close, isOutline: true),
        dialogButton(kSafeMode, onPressed: restart),
      ],
      onSubmit: restart,
      onCancel: close,
    );
  });
}

/// What happens then, in the order in which it matters.
class SafeModeWords extends StatelessWidget {
  const SafeModeWords({super.key});

  static const lines = [
    'Windows starts with only its most basic parts, for repairs. This closes '
        'all programs there, and anything that is not saved is lost.',
    'The visit comes back by itself at the sign-in screen. Sign in with the '
        'Windows password, because a PIN may not work there.',
    'When you are done, choose "Restart remote device". That is a normal '
        'restart. After 15 minutes without a visit the computer does it by '
        'itself.',
  ];

  @override
  Widget build(BuildContext context) => Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          for (final line in lines)
            Padding(
              padding: EdgeInsets.only(top: line == lines.first ? 0 : 10),
              child: Text(line),
            ),
        ],
      );
}

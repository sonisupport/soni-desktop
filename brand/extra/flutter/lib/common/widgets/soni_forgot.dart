// The link for somebody who forgot the password, below the sign-in.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'package:flutter/material.dart';
import 'package:flutter_hbb/common.dart';
import 'package:url_launcher/url_launcher.dart';

/// Asks for the user name and sends the link. It works for administrators too.
final Uri kForgotPage = Uri.parse('https://connect.sonidesktop.com/forgot');

class SoniForgotPassword extends StatelessWidget {
  const SoniForgotPassword({Key? key}) : super(key: key);

  Future<void> _open() async {
    var opened = false;
    try {
      opened =
          await launchUrl(kForgotPage, mode: LaunchMode.externalApplication);
    } catch (e) {
      debugPrint('The page for a new password did not open: $e');
    }
    if (!opened) {
      showToast('Open ${kForgotPage.host}${kForgotPage.path} in your browser.',
          timeout: const Duration(seconds: 10));
    }
  }

  @override
  Widget build(BuildContext context) => Padding(
        padding: const EdgeInsets.only(top: 6),
        child: TextButton(
          style: TextButton.styleFrom(
            foregroundColor: Theme.of(context).colorScheme.primary,
          ),
          onPressed: _open,
          child: const Text('Forgot password?'),
        ),
      );
}

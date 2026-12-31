// The settings of the phone app.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'package:flutter/material.dart';
import 'package:get/get.dart';
import 'package:url_launcher/url_launcher.dart';

import '../common.dart';
import '../models/platform_model.dart';
import 'pages/settings_page.dart' show soniPicturePage;
import 'soni_phone.dart';

/// The few things that can be set on a phone.
class SoniSettings extends StatefulWidget {
  const SoniSettings({Key? key}) : super(key: key);

  @override
  State<SoniSettings> createState() => _SoniSettingsState();
}

class _SoniSettingsState extends State<SoniSettings> {
  var _leaving = false;

  Future<void> _signOut() async {
    if (_leaving) return;
    setState(() => _leaving = true);
    await gFFI.userModel.logOut();
    if (!mounted) return;
    Navigator.of(context).popUntil((route) => route.isFirst);
  }

  void _look() {
    showDialog(
      context: context,
      builder: (dialog) => SimpleDialog(
        title: const Text('Appearance'),
        children: [
          for (final mode in ThemeMode.values)
            RadioListTile<ThemeMode>(
              value: mode,
              groupValue: MyTheme.getThemeModePreference(),
              activeColor: soniRed(context),
              title: Text(_modeName(mode)),
              onChanged: (mode) async {
                Navigator.pop(dialog);
                if (mode != null) await MyTheme.changeDarkMode(mode);
                if (mounted) setState(() {});
              },
            ),
        ],
      ),
    );
  }

  static String _modeName(ThemeMode mode) => switch (mode) {
        ThemeMode.system => 'Same as the phone',
        ThemeMode.light => 'Light',
        ThemeMode.dark => 'Dark',
      };

  Widget _card(BuildContext context, List<Widget> rows) => Padding(
        padding: const EdgeInsets.only(bottom: 16),
        child: Material(
          color: soniCard(context),
          clipBehavior: Clip.antiAlias,
          shape: RoundedRectangleBorder(
              borderRadius: BorderRadius.circular(14),
              side: BorderSide(color: soniLine(context))),
          child: Column(children: rows),
        ),
      );

  Widget _row(IconData icon, String words,
          {String? more, VoidCallback? onTap}) =>
      ListTile(
        minVerticalPadding: 12,
        leading: Icon(icon, color: soniSoft(context)),
        title: Text(words, style: const TextStyle(fontSize: 16)),
        subtitle: more == null
            ? null
            : Text(more,
                style: TextStyle(fontSize: 13, color: soniSoft(context))),
        trailing: onTap == null
            ? null
            : Icon(Icons.chevron_right, color: soniSoft(context)),
        onTap: onTap,
      );

  @override
  Widget build(BuildContext context) =>
      SoniBars(soniPage(context), child: _page(context));

  Widget _page(BuildContext context) => Scaffold(
        backgroundColor: soniPage(context),
        appBar: AppBar(
          backgroundColor: soniPage(context),
          foregroundColor: Theme.of(context).textTheme.titleLarge?.color,
          elevation: 0,
          scrolledUnderElevation: 0,
          systemOverlayStyle: SoniBars.look(context, soniPage(context)),
          title: const Text('Account and settings'),
        ),
        body: ListView(
          padding: EdgeInsets.fromLTRB(
              16, 8, 16, 32 + MediaQuery.paddingOf(context).bottom),
          children: [
            _card(context, [
              Obx(() => _row(Icons.account_circle_outlined,
                  gFFI.userModel.displayNameOrUserName,
                  more: 'Signed in as ${gFFI.userModel.userName.value}')),
              Divider(height: 1, color: soniLine(context)),
              ListTile(
                leading: Icon(Icons.logout, color: soniRed(context)),
                title: Text(_leaving ? 'One moment' : 'Sign out',
                    style: TextStyle(fontSize: 16, color: soniRed(context))),
                onTap: _signOut,
              ),
            ]),
            _card(context, [
              _row(Icons.brightness_6_outlined, 'Appearance',
                  more: _modeName(MyTheme.getThemeModePreference()),
                  onTap: _look),
              Divider(height: 1, indent: 56, color: soniLine(context)),
              _row(Icons.desktop_windows_outlined, 'Picture during a visit',
                  more: 'Size, sharpness and what is shown',
                  onTap: () => Navigator.push(context,
                      MaterialPageRoute(builder: (_) => soniPicturePage()))),
            ]),
            _card(context, [
              _row(Icons.lock_outline, 'Lock',
                  more:
                      'After 5 minutes without use the app asks for the fingerprint, '
                      'the face or the code of this phone.'),
            ]),
            _card(context, [
              FutureBuilder<String>(
                future: bind.mainGetVersion(),
                builder: (_, version) => _row(Icons.info_outline,
                    'Soni Desktop ${version.data ?? ''}'.trim(),
                    more: 'For the team of Soni Interiors. No other computer can '
                        'open this phone.'),
              ),
              Divider(height: 1, indent: 56, color: soniLine(context)),
              _row(Icons.description_outlined, 'License and source',
                  more: 'Free software, GNU AGPL version 3',
                  onTap: () => launchUrl(
                      Uri.parse('https://github.com/sonisupport/soni-desktop'),
                      mode: LaunchMode.externalApplication)),
            ]),
          ],
        ),
      );
}

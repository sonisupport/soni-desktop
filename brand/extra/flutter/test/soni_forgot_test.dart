// The link for a new password in the sign-in box of the app.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'package:flutter/material.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/common/widgets/login.dart';
import 'package:flutter_hbb/generated_bridge.dart';
import 'package:flutter_hbb/models/platform_model.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:get/get.dart';
import 'package:plugin_platform_interface/plugin_platform_interface.dart';
import 'package:url_launcher_platform_interface/link.dart';
import 'package:url_launcher_platform_interface/url_launcher_platform_interface.dart';

class _Bridge extends Fake implements SonidesktopImpl {
  @override
  String translate(
          {required String name, required String locale, dynamic hint}) =>
      name;
}

class _Browser extends UrlLauncherPlatform with MockPlatformInterfaceMixin {
  final opened = <String>[];
  Object? answer;

  @override
  LinkDelegate? get linkDelegate => null;

  @override
  Future<bool> launchUrl(String url, LaunchOptions options) async {
    opened.add('$url ${options.mode.name}');
    if (answer is Exception) throw answer!;
    return answer as bool;
  }
}

void main() {
  late _Browser browser;
  var signIns = 0;

  setUpAll(() {
    isTest = true;
    platformFFI.setBindingForTesting(_Bridge());
  });

  Future<void> show(WidgetTester tester, Object answer) async {
    browser = _Browser()..answer = answer;
    UrlLauncherPlatform.instance = browser;
    signIns = 0;
    await tester.pumpWidget(MaterialApp(
      navigatorKey: globalKey,
      theme: MyTheme.lightTheme,
      home: Scaffold(
        body: LoginWidgetUserPass(
          username: TextEditingController(text: 'robin'),
          pass: TextEditingController(),
          usernameMsg: null,
          passMsg: 'Wrong credentials',
          isInProgress: false,
          curOP: ''.obs,
          onLogin: () => signIns++,
        ),
      ),
    ));
    expect(tester.getCenter(find.text('Forgot password?')).dy,
        greaterThan(tester.getCenter(find.text('Login')).dy));
    await tester.tap(find.text('Forgot password?'));
    await tester.pump();
    expect(browser.opened,
        ['https://connect.sonidesktop.com/forgot externalApplication']);
    expect(signIns, 0);
  }

  final typeIt =
      find.text('Open connect.sonidesktop.com/forgot in your browser.');

  testWidgets('the link opens the page', (tester) async {
    await show(tester, true);
    expect(typeIt, findsNothing);
  });

  for (final answer in [false, Exception('no browser')]) {
    testWidgets('without a browser the app says the address: $answer',
        (tester) async {
      await show(tester, answer);
      expect(typeIt, findsOneWidget);
      await tester.pump(const Duration(seconds: 11));
      expect(typeIt, findsNothing);
    });
  }
}

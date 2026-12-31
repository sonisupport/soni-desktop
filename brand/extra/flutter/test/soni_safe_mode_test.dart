// The question before a restart in safe mode.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'package:flutter/material.dart';
import 'package:flutter_hbb/common/widgets/soni_safe_mode.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  testWidgets('says what is lost, how to sign in and how to come back',
      (tester) async {
    await tester.pumpWidget(const MaterialApp(
      home: MediaQuery(
        data: MediaQueryData(textScaler: TextScaler.linear(1.5)),
        child: Scaffold(
          body: SingleChildScrollView(
              child: SizedBox(width: 300, child: SafeModeWords())),
        ),
      ),
    ));
    for (final word in ['not saved', 'PIN', 'Restart remote device']) {
      expect(find.textContaining(word), findsOneWidget, reason: word);
    }
    expect(tester.takeException(), isNull);
  });
}

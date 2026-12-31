import 'package:flutter/material.dart';
import 'package:flutter_hbb/common/widgets/soni_print.dart';
import 'package:flutter_test/flutter_test.dart';

Widget inApp(Widget child) => MaterialApp(home: Scaffold(body: child));

void main() {
  const few = ['HP LaserJet', 'Brother HL', 'Microsoft Print to PDF'];

  test('the list of printers', () {
    expect(printersFrom('["B","A"]'), ['B', 'A']);
    expect(printersFrom(''), isEmpty);
    expect(printersFrom('{}'), isEmpty);
  });

  test('which printer is offered', () {
    expect(printerToOffer(few, ''), 'HP LaserJet');
    expect(printerToOffer(few, 'Brother HL'), 'Brother HL');
    expect(printerToOffer(few, 'Gone'), 'HP LaserJet');
    expect(printerToOffer([], ''), '');
  });

  test('what is printed', () {
    const job = 'SoniDesktop://FsJob//Printer/1767139200123/';
    expect(printedWhat('${job}3', 'James'), '3 pages from James');
    expect(printedWhat('${job}1', 'James'), '1 page from James');
    expect(printedWhat('${job}0', 'James'), 'A document from James');
    expect(printedWhat('something', ''), 'A document');
  });

  testWidgets('choosing a printer', (tester) async {
    var printer = 'HP LaserJet';
    var withoutAsking = false;
    await tester.pumpWidget(inApp(PrintQuestion(
      what: '3 pages from James',
      printers: few,
      printer: printer,
      onPrinter: (name) => printer = name,
      onWithoutAsking: (on) => withoutAsking = on,
    )));
    expect(find.text('3 pages from James'), findsOneWidget);
    expect(find.byIcon(Icons.radio_button_checked), findsOneWidget);
    expect(tester.widget<Checkbox>(find.byType(Checkbox)).value, isFalse);

    await tester.tap(find.text('Brother HL'));
    await tester.pump();
    expect(printer, 'Brother HL');
    expect(find.byIcon(Icons.radio_button_checked), findsOneWidget);

    await tester.tap(find.text('From now on, print here without asking'));
    await tester.pump();
    expect(withoutAsking, isTrue);
    expect(tester.widget<Checkbox>(find.byType(Checkbox)).value, isTrue);
    await tester.tap(find.byType(Checkbox));
    await tester.pump();
    expect(withoutAsking, isFalse);
  });

  testWidgets('a long list shows the chosen printer', (tester) async {
    final many = [for (var i = 1; i <= 30; i++) 'Printer $i'];
    await tester.pumpWidget(inApp(PrintQuestion(
      what: '1 page',
      printers: many,
      printer: 'Printer 25',
      onPrinter: (_) {},
      onWithoutAsking: (_) {},
    )));
    expect(find.text('Printer 25').hitTestable(), findsOneWidget);
    expect(find.text('Printer 1'), findsNothing);
    expect(tester.takeException(), isNull);
  });

  testWidgets('no printer', (tester) async {
    await tester.pumpWidget(inApp(PrintQuestion(
      what: '1 page',
      printers: const [],
      printer: '',
      onPrinter: (_) {},
      onWithoutAsking: (_) {},
    )));
    expect(find.text(kNoPrinter), findsOneWidget);
    expect(find.byType(Checkbox), findsNothing);
  });
}

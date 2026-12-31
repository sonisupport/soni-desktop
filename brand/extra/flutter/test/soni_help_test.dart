// Tests for "Ask for help" and "Let a coworker in" in the main window.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_hbb/common/widgets/soni_help_link.dart';
import 'package:flutter_hbb/desktop/widgets/soni_help.dart';
import 'package:flutter_test/flutter_test.dart';

/// Pretends to be the program in the background.
class _Service {
  Map<String, dynamic> state = {
    'there': true,
    'ask': true,
    'let': true,
    'request': null,
    'guest': null,
    'busy': false,
  };
  final wishes = <Map<String, dynamic>>[];
  Map<String, dynamic>? next;
  Completer<void>? slow;

  Future<Map<String, dynamic>> call(String what,
      [Map<String, dynamic> more = const {}]) async {
    if (what != 'look') wishes.add({'do': what, ...more});
    if (what != 'look' && slow != null) await slow!.future;
    final answer = what == 'look' ? null : next;
    if (answer != null) next = null;
    return answer ?? Map.of(state);
  }
}

Map<String, dynamic> request(String state,
        {int ago = 0, String by = '', String how = ''}) =>
    {
      'n': 3,
      'text': 'The invoice does not print.',
      'state': state,
      'ago': ago,
      'by': by,
      'how': how,
    };

Map<String, dynamic> guest({bool here = false, bool came = false}) =>
    {'name': 'Muhammed', 'left': 1800, 'here': here, 'came': came};

/// The left side as it is in the window: 200 wide, the questions on top of it.
Future<void> show(WidgetTester tester, _Service service) async {
  await tester.pumpWidget(MaterialApp(
    home: Scaffold(
      body: Builder(
        builder: (context) => SizedBox(
          width: 200,
          child: SingleChildScrollView(
            child: SoniHelp(
              call: service.call,
              open: (title, content) => showDialog<void>(
                context: context,
                builder: (context) => AlertDialog(
                  title: Text(title),
                  content: SizedBox(
                    width: 460,
                    child: content(() => Navigator.of(context).pop()),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    ),
  ));
  await tester.pump();
}

/// The next look at the program in the background.
Future<void> later(WidgetTester tester) async {
  await tester.pump(const Duration(seconds: 6));
  await tester.pump();
}

/// Takes the window away, so that no clock runs on.
Future<void> leave(WidgetTester tester) async {
  await tester.pumpWidget(const SizedBox());
}

void main() {
  tearDown(() => soniHelpWanted.value = false);

  group('Words', () {
    test('how long ago', () {
      expect(soniAgo(0), 'just now');
      expect(soniAgo(59), 'just now');
      expect(soniAgo(60), '1 minute ago');
      expect(soniAgo(185), '3 minutes ago');
      expect(soniAgo(3600), '1 hour ago');
      expect(soniAgo(86000), '23 hours ago');
    });

    test('of a request', () {
      expect(HelpRequest(request('open', ago: 130)).title, 'Waiting for help');
      expect(HelpRequest(request('open', ago: 130)).line, 'Sent 2 minutes ago');
      expect(HelpRequest(request('taken', by: 'Alex')).title, 'Alex is coming');
      expect(HelpRequest(request('done', by: 'Alex', how: 'helped')).title,
          'Done, Alex');
      final late = HelpRequest(request('done', how: 'late'));
      expect(late.title, 'Closed');
      expect(late.line, contains('ask again'));
    });

    test('of a coworker', () {
      final now = DateTime(2026, 12, 31, 15, 15);
      final waits = HelpGuest(guest(), now);
      expect(waits.until, DateTime(2026, 12, 31, 15, 45));
      expect(waits.title, 'Muhammed may come in');
      expect(waits.line('3:45 PM'), startsWith('Once, until 3:45 PM.'));
      expect(waits.button, 'Take it back');
      final here = HelpGuest(guest(here: true, came: true), now);
      expect(here.title, 'Muhammed is connected');
      expect(here.line('3:45 PM'), 'Until 3:45 PM');
      expect(here.button, 'End the visit');
      expect(HelpGuest(guest(came: true), now).title, 'Muhammed has left');
    });

    test('a strange answer breaks nothing', () {
      final odd = HelpRequest({'text': 5, 'ago': 'x', 'by': null});
      expect(odd.title, 'Waiting for help');
      expect(odd.line, 'Sent just now');
      expect(HelpGuest({}, DateTime(2026)).here, false);
    });
  });

  group('The link', () {
    test('is known in all its forms', () {
      expect(soniTakesHelpLink(uri: Uri.parse('sonidesktop://ask-for-help')),
          true);
      expect(soniHelpWanted.value, true);
      expect(soniTakesHelpLink(text: 'sonidesktop://ask-for-help'), true);
      expect(soniTakesHelpLink(args: ['sonidesktop://ask-for-help/']), true);
    });

    test('others are left alone', () {
      for (final other in [
        'sonidesktop://123456789',
        'sonidesktop://connection/new/123456789?password=x',
        'ask-for-help',
        '--connect',
        '',
        r'C:\ask-for-help',
      ]) {
        expect(soniTakesHelpLink(text: other), false, reason: other);
        expect(soniTakesHelpLink(args: [other]), false, reason: other);
      }
      expect(soniTakesHelpLink(args: []), false);
      expect(soniTakesHelpLink(), false);
      expect(soniHelpWanted.value, false);
    });
  });

  group('Ask for help', () {
    testWidgets('sends the sentence and shows the state', (tester) async {
      final service = _Service();
      await show(tester, service);
      expect(find.text('Waiting for help'), findsNothing);
      await tester.tap(find.text('Ask for help'));
      await tester.pumpAndSettle();
      expect(find.textContaining('no passwords'), findsOneWidget);
      // Nothing typed yet: no wish goes out.
      await tester.tap(find.text('Send'));
      await tester.pump();
      expect(find.text('Please write one sentence first.'), findsOneWidget);
      expect(service.wishes, isEmpty);

      await tester.enterText(
          find.byType(TextField), '  The invoice does not print. ');
      service.state['request'] = request('open');
      await tester.tap(find.text('Send'));
      await tester.pumpAndSettle();
      expect(service.wishes, [
        {'do': 'ask', 'text': 'The invoice does not print.'}
      ]);
      expect(find.byType(TextField), findsNothing);
      expect(find.text('Waiting for help'), findsOneWidget);
      expect(find.text('“The invoice does not print.”'), findsOneWidget);
      expect(find.text('Ask for help'), findsNothing);

      service.state['request'] = request('taken', ago: 130, by: 'Alex');
      await later(tester);
      expect(find.text('Alex is coming'), findsOneWidget);
      expect(find.text('Sent 2 minutes ago'), findsOneWidget);

      service.state['request'] =
          request('done', ago: 300, by: 'Alex', how: 'helped');
      await later(tester);
      expect(find.text('Done, Alex'), findsOneWidget);
      expect(find.text('Close the request'), findsNothing);
      expect(find.text('Ask for help'), findsOneWidget);
      await leave(tester);
    });

    testWidgets('without internet nothing is lost', (tester) async {
      final service = _Service()
        ..next = {'error': 'The console cannot be reached right now.'};
      await show(tester, service);
      await tester.tap(find.text('Ask for help'));
      await tester.pumpAndSettle();
      await tester.enterText(find.byType(TextField), 'The printer is stuck.');
      await tester.tap(find.text('Send'));
      await tester.pumpAndSettle();
      expect(find.text('The console cannot be reached right now.'),
          findsOneWidget);
      expect(find.text('The printer is stuck.'), findsOneWidget);
      // Closed by mistake and opened again: the sentence is still there.
      await tester.tap(find.text('Cancel'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Ask for help'));
      await tester.pumpAndSettle();
      expect(find.text('The printer is stuck.'), findsOneWidget);
      await tester.tap(find.text('Send'));
      await tester.pumpAndSettle();
      // Sent now, so the next question starts empty.
      await tester.tap(find.text('Ask for help'));
      await tester.pumpAndSettle();
      expect(find.text('The printer is stuck.'), findsNothing);
      await leave(tester);
    });

    testWidgets('one press sends once', (tester) async {
      final service = _Service()..slow = Completer();
      await show(tester, service);
      await tester.tap(find.text('Ask for help'));
      await tester.pumpAndSettle();
      await tester.enterText(find.byType(TextField), 'Please help.');
      await tester.tap(find.text('Send'));
      await tester.pump();
      await tester.tap(find.text('Send'));
      await tester.pump();
      expect(service.wishes.length, 1);
      expect(find.byType(LinearProgressIndicator), findsOneWidget);
      service.slow!.complete();
      await tester.pumpAndSettle();
      expect(find.byType(TextField), findsNothing);
      await leave(tester);
    });

    testWidgets('the menu next to the clock opens the question',
        (tester) async {
      final service = _Service();
      await show(tester, service);
      soniTakesHelpLink(text: 'sonidesktop://ask-for-help');
      await tester.pumpAndSettle();
      expect(find.byType(TextField), findsOneWidget);
      expect(soniHelpWanted.value, false);
      await leave(tester);

      // Before the window is there, and while a request is going on.
      soniHelpWanted.value = true;
      service.state['request'] = request('open');
      await show(tester, service);
      await tester.pumpAndSettle();
      expect(find.byType(TextField), findsNothing);
      expect(find.text('Waiting for help'), findsOneWidget);
      expect(soniHelpWanted.value, false);
      await leave(tester);
    });

    testWidgets('closes the request', (tester) async {
      final service = _Service()..state['request'] = request('open');
      await show(tester, service);
      service.state['request'] = null;
      await tester.tap(find.text('Close the request'));
      await tester.pumpAndSettle();
      expect(service.wishes, [
        {'do': 'close'}
      ]);
      expect(find.text('Waiting for help'), findsNothing);
      expect(find.text('Ask for help'), findsOneWidget);
      await leave(tester);
    });
  });

  group('Let a coworker in', () {
    final people = {
      'there': true,
      'people': [
        {'id': 13, 'name': 'Muhammed', 'own': false},
        {'id': 16, 'name': 'Carlos', 'own': true},
      ],
    };

    testWidgets('picks one, agrees and can end it', (tester) async {
      final service = _Service()..next = people;
      await show(tester, service);
      await tester.tap(find.text('Let a coworker in'));
      await tester.pumpAndSettle();
      expect(find.text('Can open this computer already'), findsOneWidget);
      // Nobody is picked, and Carlos cannot be picked.
      await tester.tap(find.text('Let in'));
      await tester.tap(find.text('Carlos'));
      await tester.tap(find.text('Let in'));
      await tester.pumpAndSettle();
      expect(service.wishes.length, 1);

      await tester.tap(find.text('Muhammed'));
      await tester.pumpAndSettle();
      expect(find.textContaining('Muhammed can then open this computer once'),
          findsOneWidget);
      service.state['guest'] = guest();
      await tester.tap(find.text('Let in'));
      await tester.pumpAndSettle();
      expect(service.wishes.last, {'do': 'let', 'person': 13});
      expect(find.text('Muhammed may come in'), findsOneWidget);
      expect(find.text('Let a coworker in'), findsNothing);

      service.state['guest'] = guest(here: true, came: true);
      await later(tester);
      expect(find.text('Muhammed is connected'), findsOneWidget);
      service.state['guest'] = null;
      await tester.tap(find.text('End the visit'));
      await tester.pumpAndSettle();
      expect(service.wishes.last, {'do': 'end'});
      expect(find.text('Let a coworker in'), findsOneWidget);
      await leave(tester);
    });

    testWidgets('a refusal stays readable', (tester) async {
      final service = _Service()..next = people;
      await show(tester, service);
      await tester.tap(find.text('Let a coworker in'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Muhammed'));
      await tester.pump();
      service.next = {'error': kLetInBusy};
      await tester.tap(find.text('Let in'));
      await tester.pumpAndSettle();
      expect(find.text(kLetInBusy), findsOneWidget);
      expect(find.text('Who may come in?'), findsOneWidget);
      await leave(tester);
    });

    testWidgets('nobody works right now', (tester) async {
      final service = _Service()..next = {'there': true, 'people': []};
      await show(tester, service);
      await tester.tap(find.text('Let a coworker in'));
      await tester.pumpAndSettle();
      expect(find.textContaining('Nobody can be let in'), findsOneWidget);
      await leave(tester);
    });

    testWidgets('waits for the end of another visit', (tester) async {
      final service = _Service()..state['busy'] = true;
      await show(tester, service);
      await tester.tap(find.text('Let a coworker in'));
      await tester.pumpAndSettle();
      expect(service.wishes, isEmpty);
      expect(find.byTooltip(kLetInBusy), findsOneWidget);
      await leave(tester);
    });
  });

  group('The console decides', () {
    testWidgets('what is switched off is not there', (tester) async {
      final service = _Service()
        ..state['ask'] = false
        ..state['let'] = false;
      await show(tester, service);
      expect(find.text('Ask for help'), findsNothing);
      expect(find.text('Let a coworker in'), findsNothing);
      await leave(tester);
    });

    testWidgets('one missed look does not empty the cards', (tester) async {
      final service = _Service()..state['request'] = request('open');
      await show(tester, service);
      final before = service.state;
      service.state = {'there': false};
      await tester.pump(const Duration(seconds: 3));
      await tester.pump();
      expect(find.text('Waiting for help'), findsOneWidget);
      await later(tester);
      await later(tester);
      expect(find.text('Waiting for help'), findsNothing);
      expect(find.text('Ask for help'), findsOneWidget);
      service.state = before;
      await later(tester);
      expect(find.text('Waiting for help'), findsOneWidget);
      await leave(tester);
    });
  });
}

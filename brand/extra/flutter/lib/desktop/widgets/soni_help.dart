// "Ask for help" and "Let a coworker in", on the left side of the main window.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
//
// The program in the background keeps the connections and talks to the console.
// This window only asks it (src/soni_help.rs).
import 'dart:async';
import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/common/widgets/soni_forgot.dart';
import 'package:flutter_hbb/common/widgets/soni_help_link.dart';
import 'package:flutter_hbb/models/platform_model.dart';

const kAskOff = 'Asking for help is switched off in the console.';
const kLetInBusy = 'Somebody is connected to this computer right now. '
    'A coworker can be let in after that visit.';
const _kLongest = 300;
const _kGreen = Color(0xFF2E7D32);
const _kAmber = Color(0xFFE59400);

/// Gives one wish to the program in the background and brings its answer.
typedef SoniHelpCall = Future<Map<String, dynamic>> Function(String what,
    [Map<String, dynamic> more]);

Future<Map<String, dynamic>> _askTheService(String what,
    [Map<String, dynamic> more = const {}]) async {
  try {
    final said = jsonDecode(await bind.mainGetCommon(
        key: 'soni-help ${jsonEncode({'do': what, ...more})}'));
    if (said is Map<String, dynamic>) return said;
  } catch (e) {
    debugPrint('Ask for help: $e');
  }
  return {'there': false};
}

int _number(dynamic value) => value is num ? value.toInt() : 0;

String _word(dynamic value) => value is String ? value : '';

/// "just now", "1 minute ago", "2 hours ago"
String soniAgo(int seconds) {
  String words(int count, String one) =>
      '$count $one${count == 1 ? '' : 's'} ago';
  if (seconds < 60) return 'just now';
  if (seconds < 3600) return words(seconds ~/ 60, 'minute');
  return words(seconds ~/ 3600, 'hour');
}

/// The request of this computer.
class HelpRequest {
  HelpRequest(Map<String, dynamic> said)
      : text = _word(said['text']),
        state = _word(said['state']),
        by = _word(said['by']),
        how = _word(said['how']),
        ago = _number(said['ago']);

  final String text, state, by, how;
  final int ago;

  bool get isTaken => state == 'taken';
  bool get isDone => state == 'done';

  String get title {
    if (isTaken) return '$by is coming';
    if (!isDone) return 'Waiting for help';
    return how == 'helped' && by.isNotEmpty ? 'Done, $by' : 'Closed';
  }

  String get line {
    if (!isDone) return 'Sent ${soniAgo(ago)}';
    return how == 'late'
        ? 'Nobody had time within 24 hours. Please ask again.'
        : '';
  }
}

/// The coworker who was let in.
class HelpGuest {
  HelpGuest(Map<String, dynamic> said, DateTime now)
      : name = _word(said['name']),
        here = said['here'] == true,
        came = said['came'] == true,
        until = now.add(Duration(seconds: _number(said['left'])));

  final String name;
  final bool here, came;
  final DateTime until;

  String get title {
    if (here) return '$name is connected';
    return came ? '$name has left' : '$name may come in';
  }

  String line(String time) {
    if (here) return 'Until $time';
    if (came) return 'Can come back for two minutes.';
    return 'Once, until $time. This computer is now in their list at '
        '${kForgotPage.host}.';
  }

  String get button {
    if (here) return 'End the visit';
    return came ? 'End now' : 'Take it back';
  }
}

/// The two buttons, and what is going on.
class SoniHelp extends StatefulWidget {
  const SoniHelp({Key? key, this.call = _askTheService, this.open})
      : super(key: key);

  final SoniHelpCall call;

  /// Shows a question over the window. Only tests bring their own.
  final void Function(String title, Widget Function(VoidCallback close))? open;

  @override
  State<SoniHelp> createState() => _SoniHelpState();
}

class _SoniHelpState extends State<SoniHelp> {
  // What somebody has typed stays when the question is closed by mistake.
  static String _draft = '';

  Timer? _next;
  bool _looking = false;
  bool _asked = false;
  int _missed = 0;
  Map<String, dynamic> _said = {};
  HelpRequest? _request;
  HelpGuest? _guest;

  @override
  void initState() {
    super.initState();
    soniHelpWanted.addListener(_look);
    _look();
  }

  @override
  void dispose() {
    soniHelpWanted.removeListener(_look);
    _next?.cancel();
    super.dispose();
  }

  Future<void> _look() async {
    if (_looking) return;
    _looking = true;
    _next?.cancel();
    final said = await widget.call('look');
    _looking = false;
    if (!mounted) return;
    _take(said);
    final goingOn = _guest != null || _request?.isDone == false;
    _next = Timer(Duration(seconds: goingOn ? 2 : 5), _look);
    if (soniHelpWanted.value) {
      soniHelpWanted.value = false;
      if (_said['ask'] == false) {
        showToast(kAskOff, timeout: const Duration(seconds: 5));
      } else if (_request?.isDone != false) {
        _ask();
      }
    }
  }

  void _take(Map<String, dynamic> said) {
    if (said['error'] != null) return;
    // One look that got no answer does not empty the cards.
    if (said['there'] != true && _said['there'] == true && ++_missed < 3) {
      return;
    }
    _missed = 0;
    final request = said['request'], guest = said['guest'];
    setState(() {
      _said = said;
      _request =
          request is Map<String, dynamic> ? HelpRequest(request) : null;
      _guest = guest is Map<String, dynamic>
          ? HelpGuest(guest, DateTime.now())
          : null;
    });
  }

  /// One press on a card. A second one waits for the answer.
  Future<void> _do(String what) async {
    if (_asked) return;
    setState(() => _asked = true);
    final said = await widget.call(what);
    if (!mounted) return;
    setState(() => _asked = false);
    final error = _word(said['error']);
    if (error.isNotEmpty) {
      showToast(error, timeout: const Duration(seconds: 6));
    }
    _take(said);
  }

  void _open(String title, Widget Function(VoidCallback close) content) {
    final open = widget.open;
    if (open != null) return open(title, content);
    // The small menu next to the clock may be pressed twice.
    final tag = 'soni-$title';
    if (gFFI.dialogManager.existing(tag)) return;
    gFFI.dialogManager.show(
        (setState, close, context) => CustomAlertDialog(
              title: Text(title),
              content: content(close),
              onCancel: close,
            ),
        tag: tag);
  }

  void _ask() => _open(
        'Ask for help',
        (close) => AskForHelp(
          call: widget.call,
          draft: _draft,
          onDraft: (text) => _draft = text,
          onDone: (said) {
            close();
            if (mounted) _take(said);
          },
          onCancel: close,
        ),
      );

  void _letIn() => _open(
        'Let a coworker in',
        (close) => LetCoworkerIn(
          call: widget.call,
          onDone: (said) {
            close();
            if (mounted) _take(said);
          },
          onCancel: close,
        ),
      );

  @override
  Widget build(BuildContext context) {
    final request = _request, guest = _guest;
    final busy = _said['busy'] == true;
    final parts = <Widget>[
      if (request != null) _requestCard(request),
      if (request?.isDone != false && _said['ask'] != false)
        _button(Icons.support_agent, 'Ask for help', _ask),
      if (guest != null) _guestCard(guest),
      if (guest == null && _said['let'] != false)
        Tooltip(
          message: busy ? kLetInBusy : '',
          child: _button(Icons.person_add_alt_1, 'Let a coworker in',
              busy ? null : _letIn),
        ),
    ];
    return Padding(
      padding: const EdgeInsets.fromLTRB(20, 4, 16, 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final part in parts)
            Padding(padding: const EdgeInsets.only(bottom: 8), child: part),
        ],
      ),
    );
  }

  Widget _button(IconData icon, String text, VoidCallback? onPressed) =>
      OutlinedButton.icon(
        style: OutlinedButton.styleFrom(
          alignment: Alignment.centerLeft,
          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 12),
        ),
        onPressed: onPressed,
        icon: Icon(icon, size: 17),
        label: Text(text,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: const TextStyle(fontSize: 12.5)),
      );

  Widget _requestCard(HelpRequest request) => _Card(
        color: request.isTaken || request.how == 'helped' ? _kGreen : _kAmber,
        title: request.title,
        lines: [
          if (request.text.isNotEmpty) '“${request.text}”',
          if (request.line.isNotEmpty) request.line,
        ],
        button: request.isDone ? null : 'Close the request',
        onPressed: _asked ? null : () => _do('close'),
      );

  Widget _guestCard(HelpGuest guest) => _Card(
        color: guest.here ? _kGreen : _kAmber,
        title: guest.title,
        lines: [
          guest.line(TimeOfDay.fromDateTime(guest.until).format(context))
        ],
        button: guest.button,
        onPressed: _asked ? null : () => _do('end'),
      );
}

class _Card extends StatelessWidget {
  const _Card({
    required this.color,
    required this.title,
    required this.lines,
    required this.button,
    required this.onPressed,
  });

  final Color color;
  final String title;
  final List<String> lines;
  final String? button;
  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final ink = theme.textTheme.titleLarge?.color;
    return Container(
      decoration: BoxDecoration(
        color: theme.scaffoldBackgroundColor,
        border: Border.all(color: theme.dividerColor),
        borderRadius: BorderRadius.circular(8),
      ),
      padding: EdgeInsets.fromLTRB(10, 10, 10, button == null ? 10 : 4),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Padding(
                padding: const EdgeInsets.only(top: 4, right: 7),
                child: Icon(Icons.circle, size: 9, color: color),
              ),
              Expanded(
                child: Text(title,
                    style: TextStyle(
                        fontSize: 13,
                        fontWeight: FontWeight.w600,
                        color: ink)),
              ),
            ],
          ),
          for (final line in lines)
            Padding(
              padding: const EdgeInsets.only(top: 4),
              child: Text(line,
                  maxLines: 5,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(
                      fontSize: 12,
                      height: 1.35,
                      color: ink?.withOpacity(0.75))),
            ),
          if (button != null)
            TextButton(
              style: TextButton.styleFrom(
                foregroundColor: MyTheme.soniAccent,
                padding: EdgeInsets.zero,
                minimumSize: const Size(0, 32),
                tapTargetSize: MaterialTapTargetSize.shrinkWrap,
              ),
              onPressed: onPressed,
              child: Text(button!, style: const TextStyle(fontSize: 12.5)),
            ),
        ],
      ),
    );
  }
}

/// The small window for the sentence.
class AskForHelp extends StatefulWidget {
  const AskForHelp({
    Key? key,
    required this.call,
    required this.onDone,
    required this.onCancel,
    this.draft = '',
    this.onDraft,
  }) : super(key: key);

  final SoniHelpCall call;
  final void Function(Map<String, dynamic> said) onDone;
  final VoidCallback onCancel;
  final String draft;
  final void Function(String text)? onDraft;

  @override
  State<AskForHelp> createState() => _AskForHelpState();
}

class _AskForHelpState extends State<AskForHelp> {
  late final _text = TextEditingController(text: widget.draft);
  bool _sending = false;
  String _error = '';

  @override
  void initState() {
    super.initState();
    _text.addListener(() => widget.onDraft?.call(_text.text));
  }

  @override
  void dispose() {
    _text.dispose();
    super.dispose();
  }

  Future<void> _send() async {
    final text = _text.text.trim();
    if (_sending) return;
    if (text.isEmpty) {
      setState(() => _error = 'Please write one sentence first.');
      return;
    }
    setState(() {
      _sending = true;
      _error = '';
    });
    final said = await widget.call('ask', {'text': text});
    if (!mounted) return;
    // The sentence stays, so nothing is lost.
    final error = _problem(said);
    if (error.isNotEmpty) {
      setState(() {
        _sending = false;
        _error = error;
      });
      return;
    }
    widget.onDraft?.call('');
    widget.onDone(said);
  }

  @override
  Widget build(BuildContext context) => _Question(
        button: 'Send',
        working: _sending,
        error: _error,
        onPressed: _sending ? null : _send,
        onCancel: widget.onCancel,
        children: [
          const Text('What do you need help with? One sentence is enough. An '
              'administrator gets it with the name of this computer and your '
              'user name.'),
          const SizedBox(height: 14),
          TextField(
            controller: _text,
            autofocus: true,
            enabled: !_sending,
            maxLength: _kLongest,
            minLines: 2,
            maxLines: 4,
            textInputAction: TextInputAction.send,
            onSubmitted: (_) => _send(),
            decoration: const InputDecoration(
              hintText: 'The invoice does not print.',
              helperText: 'Please no passwords here.',
            ),
          ),
        ],
      );
}

/// Who may come in, and what that means.
class LetCoworkerIn extends StatefulWidget {
  const LetCoworkerIn({
    Key? key,
    required this.call,
    required this.onDone,
    required this.onCancel,
  }) : super(key: key);

  final SoniHelpCall call;
  final void Function(Map<String, dynamic> said) onDone;
  final VoidCallback onCancel;

  @override
  State<LetCoworkerIn> createState() => _LetCoworkerInState();
}

class _LetCoworkerInState extends State<LetCoworkerIn> {
  List<Map<String, dynamic>>? _people;
  int? _chosen;
  bool _working = true;
  String _error = '';

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    final said = await widget.call('people');
    if (!mounted) return;
    final people = said['people'];
    setState(() {
      _working = false;
      _error = _problem(said);
      if (people is List) {
        _people = people.whereType<Map<String, dynamic>>().toList();
      }
    });
  }

  Future<void> _letIn() async {
    setState(() {
      _working = true;
      _error = '';
    });
    final said = await widget.call('let', {'person': _chosen});
    if (!mounted) return;
    final error = _problem(said);
    if (error.isNotEmpty) {
      setState(() {
        _working = false;
        _error = error;
      });
      return;
    }
    widget.onDone(said);
  }

  String get _name {
    for (final person in _people ?? const <Map<String, dynamic>>[]) {
      if (person['id'] == _chosen) return _word(person['name']);
    }
    return 'The coworker';
  }

  @override
  Widget build(BuildContext context) {
    final people = _people;
    return _Question(
      button: 'Let in',
      working: _working,
      error: _error,
      onPressed: _working || _chosen == null ? null : _letIn,
      onCancel: widget.onCancel,
      children: [
        if (people == null && _error.isEmpty)
          const Text('One moment, this is the list of your coworkers …'),
        if (people != null && people.isEmpty)
          const Text('Nobody can be let in right now. Only coworkers whose '
              'working hours are open are in this list. An administrator can '
              'come in without it: press “Ask for help”.'),
        if (people != null && people.isNotEmpty) ...[
          const Text('Who may come in?'),
          const SizedBox(height: 6),
          ConstrainedBox(
            constraints: const BoxConstraints(maxHeight: 220),
            child: SingleChildScrollView(
              child: Column(children: [for (final p in people) _row(p)]),
            ),
          ),
          const SizedBox(height: 10),
          Text('$_name can then open this computer once, for at most one '
              'hour, and can see and control everything on it. No password is '
              'needed. Please stay here. You can end the visit in this window '
              'at any time.'),
        ],
      ],
    );
  }

  Widget _row(Map<String, dynamic> person) {
    final own = person['own'] == true;
    return RadioListTile<int>(
      dense: true,
      contentPadding: EdgeInsets.zero,
      value: _number(person['id']),
      groupValue: _chosen,
      title: Text(_word(person['name']), style: const TextStyle(fontSize: 14)),
      subtitle: own ? const Text('Can open this computer already') : null,
      onChanged: own || _working ? null : (id) => setState(() => _chosen = id),
    );
  }
}

/// The words for an answer that did not bring what was asked for.
String _problem(Map<String, dynamic> said) {
  final error = _word(said['error']);
  if (error.isNotEmpty) return error;
  return said['there'] == true
      ? ''
      : 'The console cannot be reached right now. Please check the internet '
          'connection of this computer and try it again.';
}

/// What both questions have in common: a problem in red and the two buttons.
class _Question extends StatelessWidget {
  const _Question({
    required this.children,
    required this.button,
    required this.working,
    required this.error,
    required this.onPressed,
    required this.onCancel,
  });

  final List<Widget> children;
  final String button, error;
  final bool working;
  final VoidCallback? onPressed;
  final VoidCallback onCancel;

  @override
  Widget build(BuildContext context) => Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          ...children,
          if (error.isNotEmpty)
            Padding(
              padding: const EdgeInsets.only(top: 10),
              child: Semantics(
                liveRegion: true,
                child: Text(error,
                    style:
                        TextStyle(color: Theme.of(context).colorScheme.error)),
              ),
            ),
          const SizedBox(height: 12),
          SizedBox(
            height: 3,
            child: working ? const LinearProgressIndicator() : null,
          ),
          const SizedBox(height: 14),
          Row(
            mainAxisAlignment: MainAxisAlignment.end,
            children: [
              OutlinedButton(onPressed: onCancel, child: const Text('Cancel')),
              const SizedBox(width: 10),
              ElevatedButton(
                style: ElevatedButton.styleFrom(elevation: 0),
                onPressed: onPressed,
                child: Text(button),
              ),
            ],
          ),
        ],
      );
}

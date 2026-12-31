// The list of computers of the phone app.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:get/get.dart';
import 'package:url_launcher/url_launcher.dart';

import '../common.dart';
import '../common/widgets/soni_words.dart';
import '../models/platform_model.dart';
import 'soni_phone.dart';
import 'soni_rules.dart';
import 'soni_settings.dart';

final Uri _kConnectPage = Uri.parse('https://connect.sonidesktop.com/');

/// Everything this person may open, by store. A tap opens the computer.
class SoniComputers extends StatefulWidget {
  const SoniComputers({Key? key}) : super(key: key);

  @override
  State<SoniComputers> createState() => _SoniComputersState();
}

class _SoniComputersState extends State<SoniComputers>
    with WidgetsBindingObserver {
  static const _kOnlines = 'callback_query_onlines';
  static const _kMe = 'soni_computers';
  final _search = TextEditingController();
  Timer? _clock;

  /// The computers of which we already know whether they are on.
  final _known = <String>{};
  var _pulled = DateTime.now();

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    platformFFI.registerEventHandler(_kOnlines, _kMe, (told) async {
      final before = _known.length;
      for (final key in const ['onlines', 'offlines']) {
        _known.addAll('${told[key] ?? ''}'.split(','));
      }
      if (mounted && _known.length != before) setState(() {});
    });
    gFFI.groupModel.peersModel.addListener(_changed);
    _clock = Timer.periodic(const Duration(seconds: 15), (_) => _tick());
    WidgetsBinding.instance.addPostFrameCallback((_) => _pull(quiet: true));
  }

  @override
  void dispose() {
    _clock?.cancel();
    gFFI.groupModel.peersModel.removeListener(_changed);
    platformFFI.unregisterEventHandler(_kOnlines, _kMe);
    WidgetsBinding.instance.removeObserver(this);
    _search.dispose();
    super.dispose();
  }

  void _changed() {
    if (!mounted) return;
    setState(() {});
    if (gFFI.groupModel.peersModel.peers.any((p) => !_known.contains(p.id))) {
      _askOnlines();
    }
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) _tick();
  }

  /// Not while a visit covers the list, and not while another app is in front.
  bool get _seen =>
      mounted &&
      ModalRoute.of(context)?.isCurrent == true &&
      WidgetsBinding.instance.lifecycleState != AppLifecycleState.paused;

  /// Which of them are on, and once a minute the list itself. So "Log out" in the
  /// console and a new computer arrive here by themselves.
  void _tick() {
    if (!_seen) return;
    if (DateTime.now().difference(_pulled) > const Duration(seconds: 50)) {
      _pull(quiet: true);
    } else {
      _askOnlines();
    }
  }

  /// Asks the server which of them are on.
  void _askOnlines() {
    if (!_seen) return;
    final ids = gFFI.groupModel.peersModel.peers.map((p) => p.id).toList();
    if (ids.isNotEmpty) bind.queryOnlines(ids: ids);
  }

  Future<void> _pull({bool quiet = false}) async {
    _pulled = DateTime.now();
    if (gFFI.userModel.networkError.isNotEmpty) {
      // It also gets the list again when the server answers.
      gFFI.userModel.refreshCurrentUser();
      await Future.delayed(const Duration(seconds: 2));
    } else {
      await gFFI.groupModel.pull(quiet: quiet);
    }
    _askOnlines();
  }

  List<SoniComputer> _computers() => [
        for (final p in gFFI.groupModel.peersModel.peers)
          SoniComputer(
            id: p.id,
            alias: p.alias,
            hostname: p.hostname,
            store: p.device_group_name,
            platform: p.platform,
            online: p.online,
          )
      ];

  void _open(SoniComputer one) {
    FocusManager.instance.primaryFocus?.unfocus();
    if (one.online || !_known.contains(one.id)) {
      connect(context, one.id);
    } else {
      _sheet(one);
    }
  }

  @override
  Widget build(BuildContext context) =>
      SoniBars(soniPage(context), child: _page(context));

  Widget _page(BuildContext context) => Scaffold(
        backgroundColor: soniPage(context),
        body: SafeArea(
          bottom: false,
          child: Column(
            children: [
              _bar(context),
              Expanded(
                child: RefreshIndicator(
                  color: kSoniRed,
                  onRefresh: _pull,
                  child: Obx(() => _list(
                      context,
                      gFFI.groupModel.groupLoading.value,
                      gFFI.userModel.networkError.value.isNotEmpty
                          ? gFFI.userModel.networkError.value
                          : gFFI.groupModel.groupLoadError.value)),
                ),
              ),
            ],
          ),
        ),
        floatingActionButton: FloatingActionButton.extended(
          backgroundColor: soniCard(context),
          foregroundColor: soniRed(context),
          onPressed: _other,
          icon: const Icon(Icons.dialpad),
          label: const Text('Other computer'),
        ),
      );

  Widget _bar(BuildContext context) => Padding(
        padding: const EdgeInsets.fromLTRB(16, 12, 16, 8),
        child: Container(
          height: 52,
          decoration: BoxDecoration(
            color: soniCard(context),
            borderRadius: BorderRadius.circular(26),
            border: Border.all(color: soniLine(context)),
          ),
          child: Row(
            children: [
              const SizedBox(width: 14),
              const SoniSign(26),
              const SizedBox(width: 10),
              Expanded(
                child: TextField(
                  controller: _search,
                  cursorColor: soniRed(context),
                  autocorrect: false,
                  textInputAction: TextInputAction.search,
                  onChanged: (_) => setState(() {}),
                  decoration: const InputDecoration(
                    hintText: 'Search computers',
                    border: InputBorder.none,
                    enabledBorder: InputBorder.none,
                    focusedBorder: InputBorder.none,
                    isCollapsed: true,
                  ),
                ),
              ),
              if (_search.text.isNotEmpty)
                IconButton(
                  tooltip: 'Clear',
                  icon: Icon(Icons.close, color: soniSoft(context)),
                  onPressed: () => setState(_search.clear),
                ),
              Obx(() {
                final name = gFFI.userModel.displayNameOrUserName;
                return Semantics(
                  button: true,
                  label: 'Account and settings',
                  child: InkResponse(
                    radius: 26,
                    onTap: () => Navigator.push(
                        context,
                        MaterialPageRoute(
                            builder: (_) => const SoniSettings())),
                    child: Padding(
                      padding: const EdgeInsets.all(8),
                      child: CircleAvatar(
                        radius: 17,
                        backgroundColor: kSoniRed,
                        child: Text(
                          name.isEmpty
                              ? ''
                              : name.characters.first.toUpperCase(),
                          style: const TextStyle(
                              color: Colors.white,
                              fontSize: 16,
                              fontWeight: FontWeight.w600),
                        ),
                      ),
                    ),
                  ),
                );
              }),
            ],
          ),
        ),
      );

  Widget _list(BuildContext context, bool loading, String error) {
    final all = _computers();
    final stores = soniStores(all.where((one) => one.fits(_search.text)));
    return ListView(
      physics: const AlwaysScrollableScrollPhysics(),
      padding: EdgeInsets.fromLTRB(
          16, 4, 16, 96 + MediaQuery.paddingOf(context).bottom),
      children: [
        if (error.isNotEmpty) _trouble(context, all.isEmpty),
        if (stores.isEmpty)
          Padding(
            padding: const EdgeInsets.only(top: 72),
            child: loading && all.isEmpty
                ? const Center(
                    child: CircularProgressIndicator(color: kSoniRed))
                : Text(
                    all.isEmpty
                        ? (error.isNotEmpty
                            ? ''
                            : 'No computers yet. An administrator can give you some.')
                        : 'No computer with this name.',
                    textAlign: TextAlign.center,
                    style: TextStyle(fontSize: 15, color: soniSoft(context))),
          ),
        for (final store in stores) ...[
          Padding(
            padding: const EdgeInsets.fromLTRB(6, 14, 6, 8),
            child: Text(store.name,
                style: TextStyle(
                    fontSize: 14,
                    fontWeight: FontWeight.w600,
                    color: soniSoft(context))),
          ),
          Material(
            color: soniCard(context),
            clipBehavior: Clip.antiAlias,
            shape: RoundedRectangleBorder(
                borderRadius: BorderRadius.circular(14),
                side: BorderSide(color: soniLine(context))),
            child: Column(
              children: [
                for (final one in store.computers) ...[
                  if (one != store.computers.first)
                    Divider(height: 1, indent: 66, color: soniLine(context)),
                  _row(context, one),
                ]
              ],
            ),
          ),
        ],
      ],
    );
  }

  Widget _row(BuildContext context, SoniComputer one) {
    final known = one.online || _known.contains(one.id);
    return ListTile(
      contentPadding: const EdgeInsets.fromLTRB(14, 3, 4, 3),
      leading: Container(
        width: 40,
        height: 40,
        decoration: BoxDecoration(
            color: soniPage(context), borderRadius: BorderRadius.circular(10)),
        child: Icon(
            one.platform.toLowerCase().startsWith('mac')
                ? Icons.laptop_mac
                : Icons.desktop_windows_outlined,
            size: 21,
            color: one.online ? soniRed(context) : soniSoft(context)),
      ),
      title: Text(one.name,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: const TextStyle(fontSize: 16, fontWeight: FontWeight.w500)),
      subtitle: Row(
        children: [
          if (known) ...[
            Icon(Icons.circle,
                size: 9,
                color: one.online
                    ? const Color(0xFF1E8E3E)
                    : soniSoft(context).withOpacity(0.5)),
            const SizedBox(width: 6),
          ],
          Expanded(
            child: Text(
                !known ? 'Looking' : (one.online ? 'Ready' : 'Off or asleep'),
                style: TextStyle(fontSize: 13, color: soniSoft(context))),
          ),
        ],
      ),
      trailing: IconButton(
        tooltip: 'More for ${one.name}',
        icon: Icon(Icons.more_vert, color: soniSoft(context)),
        onPressed: () => _sheet(one),
      ),
      onTap: () => _open(one),
      onLongPress: () => _sheet(one),
    );
  }

  Widget _trouble(BuildContext context, bool nothing) => Padding(
        padding: const EdgeInsets.only(top: 8),
        child: Material(
          color: soniCard(context),
          shape: RoundedRectangleBorder(
              borderRadius: BorderRadius.circular(14),
              side: BorderSide(color: soniLine(context))),
          child: ListTile(
            leading: Icon(Icons.cloud_off, color: soniRed(context)),
            title: const Text('Soni Desktop does not answer'),
            subtitle: Text(nothing
                ? 'Check the internet of this phone, then try again.'
                : 'This is the list from before. Check the internet of this phone.'),
            trailing: TextButton(
                onPressed: _pull,
                child: Text('Try again',
                    style: TextStyle(color: soniRed(context)))),
          ),
        ),
      );

  /// What else can be done with one computer, and what to do when it is off.
  void _sheet(SoniComputer one) {
    FocusManager.instance.primaryFocus?.unfocus();
    final off = !one.online && _known.contains(one.id);
    showModalBottomSheet(
      context: context,
      showDragHandle: true,
      backgroundColor: soniCard(context),
      builder: (sheet) {
        void go(VoidCallback next) {
          Navigator.pop(sheet);
          next();
        }

        Widget entry(IconData icon, String words, VoidCallback next) =>
            ListTile(
              leading: Icon(icon, color: soniSoft(sheet)),
              title: Text(words, style: const TextStyle(fontSize: 16)),
              onTap: () => go(next),
            );
        return SafeArea(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Padding(
                padding: const EdgeInsets.fromLTRB(20, 0, 20, 4),
                child: Text(one.name,
                    style: const TextStyle(
                        fontSize: 19, fontWeight: FontWeight.w600)),
              ),
              Padding(
                padding: const EdgeInsets.fromLTRB(20, 0, 20, 10),
                child: Text(
                    off
                        ? 'This computer is off, asleep or without internet.'
                        : 'Computer number ${soniNumber(one.id)}',
                    style: TextStyle(fontSize: 14, color: soniSoft(sheet))),
              ),
              if (off)
                entry(
                    Icons.public,
                    'Look on the Connect page',
                    () => launchUrl(_kConnectPage,
                        mode: LaunchMode.externalApplication)),
              entry(Icons.play_arrow, off ? 'Try anyway' : 'Open',
                  () => connect(context, one.id)),
              if (!off)
                entry(Icons.folder_outlined, 'Files',
                    () => connect(context, one.id, isFileTransfer: true)),
              if (!off && one.isWindows)
                entry(Icons.terminal, shellName(one.platform),
                    () => connect(context, one.id, isTerminal: true)),
              const SizedBox(height: 8),
            ],
          ),
        );
      },
    );
  }

  /// A computer that is not in the list: its number, then the temporary
  /// password that somebody sitting there reads out.
  void _other() {
    showModalBottomSheet(
      context: context,
      showDragHandle: true,
      isScrollControlled: true,
      backgroundColor: soniCard(context),
      builder: (sheet) => _Other(open: (id) {
        Navigator.pop(sheet);
        connect(context, id);
      }),
    );
  }
}

class _Other extends StatefulWidget {
  const _Other({required this.open});
  final void Function(String id) open;

  @override
  State<_Other> createState() => _OtherState();
}

class _OtherState extends State<_Other> {
  final _number = TextEditingController();
  String? _error;

  @override
  void dispose() {
    _number.dispose();
    super.dispose();
  }

  void _go() {
    final id = soniTyped(_number.text);
    if (id.isEmpty) {
      setState(() => _error = 'Enter the number, for example 123 456 789');
    } else {
      widget.open(id);
    }
  }

  @override
  Widget build(BuildContext context) => Padding(
        padding: EdgeInsets.fromLTRB(
            20, 0, 20, 20 + MediaQuery.of(context).viewInsets.bottom),
        child: SafeArea(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Text('Other computer',
                  style: TextStyle(fontSize: 19, fontWeight: FontWeight.w600)),
              const SizedBox(height: 4),
              Text(
                  'Ask the person at that computer for its number and its '
                  'temporary password. Both are on the first page of Soni Desktop there.',
                  style: TextStyle(
                      fontSize: 14, height: 1.4, color: soniSoft(context))),
              const SizedBox(height: 16),
              TextField(
                controller: _number,
                autofocus: true,
                cursorColor: soniRed(context),
                keyboardType: TextInputType.number,
                textInputAction: TextInputAction.go,
                inputFormatters: [
                  FilteringTextInputFormatter.allow(RegExp(r'[\d\s\-.]'))
                ],
                style: const TextStyle(fontSize: 20, letterSpacing: 1),
                decoration: InputDecoration(
                  labelText: 'Computer number',
                  floatingLabelStyle: TextStyle(color: soniRed(context)),
                  errorText: _error,
                  border: OutlineInputBorder(
                      borderRadius: BorderRadius.circular(10)),
                  focusedBorder: OutlineInputBorder(
                      borderRadius: BorderRadius.circular(10),
                      borderSide:
                          BorderSide(color: soniRed(context), width: 2)),
                ),
                onSubmitted: (_) => _go(),
              ),
              const SizedBox(height: 16),
              SoniButton('Open', onPressed: _go),
            ],
          ),
        ),
      );
}

// Printing next to you: the inside of the window that asks for the printer.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
//
// The other computer has a "Soni Desktop Printer". What is printed on it comes out of a printer
// of this computer. The printer that was used last is chosen already.
import 'dart:convert';

import 'package:flutter/material.dart';

const kNoPrinter = 'This computer has no printer. Add one in the settings of '
    'Windows, then print again on the other computer.';

/// The printers of this computer, the usual one first.
List<String> printersFrom(String json) {
  try {
    return List<String>.from(jsonDecode(json));
  } catch (_) {
    return [];
  }
}

/// The printer of the last time when it is still there, else the usual one.
String printerToOffer(List<String> printers, String last) =>
    printers.contains(last) || printers.isEmpty ? last : printers.first;

/// "3 pages from James". The number of pages is the last part of the name of a job.
String printedWhat(String job, String from) {
  final pages = int.tryParse(job.split('/').last) ?? 0;
  final what = pages < 1
      ? 'A document'
      : pages == 1
          ? '1 page'
          : '$pages pages';
  return from.isEmpty ? what : '$what from $from';
}

/// The inside of the window that asks.
class PrintQuestion extends StatefulWidget {
  const PrintQuestion({
    Key? key,
    required this.what,
    required this.printers,
    required this.printer,
    required this.onPrinter,
    required this.onWithoutAsking,
  }) : super(key: key);

  final String what;
  final List<String> printers;
  final String printer;
  final ValueChanged<String> onPrinter;
  final ValueChanged<bool> onWithoutAsking;

  @override
  State<PrintQuestion> createState() => _PrintQuestionState();
}

class _PrintQuestionState extends State<PrintQuestion> {
  static const _row = 38.0;
  late String _printer = widget.printer;
  bool _withoutAsking = false;
  late final _scroll = ScrollController(
      initialScrollOffset:
          (widget.printers.indexOf(widget.printer) - 4).clamp(0, 999) * _row);

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    if (widget.printers.isEmpty) return const Text(kNoPrinter);
    final color = Theme.of(context).colorScheme.primary;
    return SizedBox(
      width: 420,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(widget.what,
              style: const TextStyle(fontSize: 15, fontWeight: FontWeight.w600)),
          const SizedBox(height: 4),
          const Text('Which printer next to you should print it?'),
          const SizedBox(height: 10),
          Container(
            constraints: const BoxConstraints(maxHeight: 6.5 * _row),
            decoration: BoxDecoration(
              border: Border.all(color: Theme.of(context).dividerColor),
              borderRadius: BorderRadius.circular(8),
            ),
            clipBehavior: Clip.antiAlias,
            child: Scrollbar(
              controller: _scroll,
              thumbVisibility: widget.printers.length > 6,
              child: ListView.builder(
                controller: _scroll,
                shrinkWrap: true,
                itemExtent: _row,
                itemCount: widget.printers.length,
                itemBuilder: (context, i) => _choice(widget.printers[i], color),
              ),
            ),
          ),
          const SizedBox(height: 6),
          InkWell(
            onTap: () => _setWithoutAsking(!_withoutAsking),
            borderRadius: BorderRadius.circular(6),
            child: Row(
              children: [
                Checkbox(
                  value: _withoutAsking,
                  onChanged: (on) => _setWithoutAsking(on == true),
                ),
                const Flexible(
                  child: Text('From now on, print here without asking'),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }

  void _setWithoutAsking(bool on) {
    setState(() => _withoutAsking = on);
    widget.onWithoutAsking(on);
  }

  Widget _choice(String name, Color color) {
    final chosen = name == _printer;
    return Semantics(
      inMutuallyExclusiveGroup: true,
      selected: chosen,
      child: Material(
        color: chosen ? color.withOpacity(0.10) : Colors.transparent,
        child: InkWell(
          onTap: () {
            setState(() => _printer = name);
            widget.onPrinter(name);
          },
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 12),
            child: Row(
              children: [
                Icon(
                  chosen
                      ? Icons.radio_button_checked
                      : Icons.radio_button_unchecked,
                  size: 18,
                  color: chosen ? color : Theme.of(context).hintColor,
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: Text(name,
                      maxLines: 1, overflow: TextOverflow.ellipsis),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

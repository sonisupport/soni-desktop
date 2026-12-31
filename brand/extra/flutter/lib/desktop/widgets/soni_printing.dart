// Printing next to you: asks for the printer when the other computer sends a document, and
// the same choice in Settings.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'package:flutter/material.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/common/widgets/soni_print.dart';
import 'package:flutter_hbb/consts.dart';
import 'package:flutter_hbb/models/platform_model.dart';

List<String> _printers() =>
    printersFrom(bind.mainGetCommonSync(key: 'soni-printers'));

/// The printer of the last time stays chosen, also when the app asks again.
void _keep(String printer, {required bool withoutAsking}) {
  if (printer.isNotEmpty) {
    bind.mainSetLocalOption(key: kKeyPrinterSelected, value: printer);
  }
  mainSetLocalBoolOption(kKeyPrinterAllowAutoPrint, withoutAsking);
}

/// Our own name of the other computer, else the one that it has given itself.
String _nameOf(String peerId, String hostname) {
  final own = bind.mainGetPeerOptionSync(id: peerId, key: 'alias');
  if (own.isNotEmpty) return own;
  return hostname.isNotEmpty ? hostname : peerId;
}

/// The other computer has a document for a printer here.
void askForPrinter(OverlayDialogManager dialogs, Map<String, dynamic> evt,
    SessionID sessionId, String peerId, String hostname) {
  final printers = _printers();
  var printer = printerToOffer(
      printers, bind.mainGetLocalOption(key: kKeyPrinterSelected));
  var withoutAsking = false;
  dialogs.show((setState, close, context) {
    void printIt() {
      _keep(printer, withoutAsking: withoutAsking);
      bind.sessionPrinterResponse(
          sessionId: sessionId,
          id: evt['id'],
          path: evt['path'],
          printerName: printer);
      close();
    }

    return CustomAlertDialog(
      title: const Text('Print next to you'),
      content: PrintQuestion(
        what: printedWhat(evt['path'], _nameOf(peerId, hostname)),
        printers: printers,
        printer: printer,
        onPrinter: (name) => printer = name,
        onWithoutAsking: (on) => withoutAsking = on,
      ),
      actions: printers.isEmpty
          ? [dialogButton('Close', onPressed: close)]
          : [
              dialogButton('Cancel', onPressed: close, isOutline: true),
              dialogButton('Print', onPressed: printIt),
            ],
      onSubmit: printers.isEmpty ? close : printIt,
      onCancel: close,
    );
  });
}

/// In Settings: ask every time, or always one printer. The app also asks when that printer is
/// gone, for example at another desk.
class PrintSetting extends StatelessWidget {
  const PrintSetting({Key? key}) : super(key: key);

  @override
  Widget build(BuildContext context) {
    final printers = _printers();
    final last = bind.mainGetLocalOption(key: kKeyPrinterSelected);
    final always = mainGetLocalBoolOptionSync(kKeyPrinterAllowAutoPrint) &&
        printers.contains(last);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        const Text('What you print on the "Soni Desktop Printer" of another '
            'computer comes out here:'),
        const SizedBox(height: 6),
        ComboBox(
          keys: ['', ...printers],
          values: ['Ask me every time', ...printers],
          initialKey: always ? last : '',
          onChanged: (name) => _keep(name, withoutAsking: name.isNotEmpty),
        ),
      ],
    );
  }
}

// A new command line after a lost connection.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
//
// The other computer closes a command line when its connection was gone for half
// a minute, and the window gets a new one afterwards. Without a word about it, a
// person types into another folder and waits for a program that has ended.
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:xterm/xterm.dart';

const kNewShell = 'The connection was interrupted and the old command line was '
    'closed. This is a new one. Scroll up to see the old text.';

/// Ends half a code that was cut off, then switches off everything a program of
/// the old command line may have left on: its own screen, the mouse, a frame
/// around pasted text, colors, a hidden cursor and so on.
const kNewShellReset = '\x1b\\'
    '\x1b[?1049l\x1b[?1000l\x1b[?1006l\x1b[?1004l\x1b[?1007l\x1b[?2004l'
    '\x1b[?1l\x1b[?66l\x1b[?5l\x1b[?6l\x1b[?7h\x1b[?12l\x1b[?25h'
    '\x1b[4l\x1b[20l\x1b[r\x1b[0m\x1b(B\x1b)B\x0f';

/// Gives the new command line an empty screen. The old text moves up.
void startNewShell(Terminal terminal) {
  terminal.write(kNewShellReset);
  final buffer = terminal.buffer;
  var used = 0;
  for (var row = 0; row < terminal.viewHeight; row++) {
    if (buffer.lines[buffer.scrollBack + row].getTrimmedLength() > 0) {
      used = row + 1;
    }
  }
  terminal.write('\x1b[${terminal.viewHeight};1H${'\n' * used}\x1b[H');
}

/// The command line with a notice on top of it. The notice takes no room of its
/// own: a command line that changes its size draws its text again.
class NewShellNotice extends StatelessWidget {
  const NewShellNotice({
    Key? key,
    required this.shown,
    required this.onClose,
    required this.child,
  }) : super(key: key);

  final ValueListenable<bool> shown;
  final VoidCallback onClose;
  final Widget child;

  @override
  Widget build(BuildContext context) => Stack(
        fit: StackFit.expand,
        children: [
          child,
          Positioned(
            top: 8,
            left: 12,
            right: 12,
            child: Align(
              alignment: Alignment.topCenter,
              child: ValueListenableBuilder<bool>(
                valueListenable: shown,
                builder: (context, on, _) =>
                    on ? _notice() : const SizedBox.shrink(),
              ),
            ),
          ),
        ],
      );

  // It must not take the keyboard away from the command line.
  Widget _notice() => ExcludeFocus(
        child: MouseRegion(
          cursor: SystemMouseCursors.basic,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 560),
            child: Material(
              color: const Color(0xFFFFF3D6),
              elevation: 3,
              shape: RoundedRectangleBorder(
                borderRadius: BorderRadius.circular(8),
                side: const BorderSide(color: Color(0xFFE59400)),
              ),
              child: Padding(
                padding: const EdgeInsets.fromLTRB(12, 6, 6, 6),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Flexible(
                      child: Semantics(
                        liveRegion: true,
                        child: const Text(
                          kNewShell,
                          style: TextStyle(
                            fontSize: 12.5,
                            height: 1.3,
                            color: Color(0xFF26292C),
                          ),
                        ),
                      ),
                    ),
                    const SizedBox(width: 6),
                    IconButton(
                      tooltip: 'Close',
                      onPressed: onClose,
                      icon: const Icon(Icons.close),
                      iconSize: 16,
                      splashRadius: 14,
                      color: const Color(0xFF26292C),
                      padding: EdgeInsets.zero,
                      constraints:
                          const BoxConstraints(minWidth: 28, minHeight: 28),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      );
}
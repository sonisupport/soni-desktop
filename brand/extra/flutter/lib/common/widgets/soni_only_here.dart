// Says why a window of Soni Desktop is dark while somebody else has the mouse.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'package:flutter/material.dart';

/// A helper cannot use Soni Desktop itself on the other computer, otherwise they
/// could change its password. The base program only made the window dark, which
/// looked like a fault.
class OnlyHereCover extends StatelessWidget {
  /// The main window. The person at the computer can allow it.
  const OnlyHereCover.window({Key? key})
      : title = 'This window only works for the person at this computer',
        text = 'That keeps its password and settings safe. To allow it here, '
            'open Settings, Security on this computer and switch on: Enable '
            'remote configuration modification.',
        super(key: key);

  /// The window that shows who is connected.
  const OnlyHereCover.visitors({Key? key})
      : title = 'This part only works for the person at this computer',
        text = null,
        super(key: key);

  /// The settings, for as long as somebody sees this screen.
  const OnlyHereCover.settings({Key? key})
      : title = 'The settings are locked while somebody sees this screen',
        text = 'They open again when that connection ends.',
        super(key: key);

  final String title;
  final String? text;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final color = theme.textTheme.bodyMedium?.color;
    return Container(
      color: Colors.black.withOpacity(0.5),
      alignment: Alignment.center,
      child: SingleChildScrollView(
        padding: const EdgeInsets.all(16),
        child: Container(
          constraints: const BoxConstraints(maxWidth: 400),
          padding: const EdgeInsets.fromLTRB(16, 14, 18, 16),
          decoration: BoxDecoration(
            color: theme.colorScheme.background,
            borderRadius: BorderRadius.circular(12),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Icon(Icons.lock_outline_rounded,
                  size: 20, color: Color(0xFFA80C0C)),
              const SizedBox(width: 10),
              Flexible(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(title,
                        style: TextStyle(
                            color: color,
                            fontSize: 14,
                            fontWeight: FontWeight.w600)),
                    if (text != null) ...[
                      const SizedBox(height: 5),
                      Text(text!,
                          style: TextStyle(
                              color: color, fontSize: 13, height: 1.35)),
                    ],
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

// Typing counts as use of the phone app.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.

/// Set by the lock of the phone app. Nobody listens on a computer.
void Function()? soniOnUse;

/// What is typed on the phone's own keyboard is no touch on the page. The pages
/// of a visit tell it here, so the lock does not come in the middle of a line.
void soniUsed() => soniOnUse?.call();

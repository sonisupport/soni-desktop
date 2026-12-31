// The first page of the phone app, its colors and its parts.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:get/get.dart';

import '../common.dart';
import 'soni_computers.dart';
import 'soni_sign_in.dart';

/// True from the press on "Sign in" until everything about the person is saved.
/// Before that the list of computers would be asked for without the new key.
final RxBool soniSigningIn = false.obs;

const kSoniRed = Color(0xFFA80C0C);

bool soniDark(BuildContext context) =>
    Theme.of(context).brightness == Brightness.dark;

/// The red of Soni Desktop for signs and words. Lighter on a dark page.
Color soniRed(BuildContext context) =>
    soniDark(context) ? const Color(0xFFFF8A80) : kSoniRed;

/// Words that are less important.
Color soniSoft(BuildContext context) =>
    soniDark(context) ? const Color(0xFFB4B8BC) : const Color(0xFF5C5F62);

/// The page behind the white cards.
Color soniPage(BuildContext context) =>
    soniDark(context) ? const Color(0xFF17191B) : const Color(0xFFF3F4F5);

Color soniCard(BuildContext context) =>
    soniDark(context) ? const Color(0xFF232629) : Colors.white;

Color soniLine(BuildContext context) =>
    soniDark(context) ? const Color(0xFF3A3E42) : const Color(0xFFDADCDF);

/// The phone's own bars, at the top and at the bottom, in the color of [page].
class SoniBars extends StatelessWidget {
  const SoniBars(this.page, {required this.child, Key? key}) : super(key: key);

  final Color page;
  final Widget child;

  static SystemUiOverlayStyle look(BuildContext context, Color page) {
    final letters = soniDark(context) ? Brightness.light : Brightness.dark;
    return SystemUiOverlayStyle(
      statusBarColor: Colors.transparent,
      statusBarIconBrightness: letters,
      statusBarBrightness: Theme.of(context).brightness,
      systemNavigationBarColor: page,
      systemNavigationBarDividerColor: page,
      systemNavigationBarIconBrightness: letters,
    );
  }

  @override
  Widget build(BuildContext context) =>
      AnnotatedRegion<SystemUiOverlayStyle>(
          value: look(context, page), child: child);
}

/// The sign of the app with round corners.
class SoniSign extends StatelessWidget {
  const SoniSign(this.size, {Key? key}) : super(key: key);
  final double size;

  @override
  Widget build(BuildContext context) => ClipRRect(
        borderRadius: BorderRadius.circular(size * 0.22),
        child: loadIcon(size),
      );
}

/// The one button of a page that matters most.
class SoniButton extends StatelessWidget {
  const SoniButton(this.words, {Key? key, this.onPressed, this.busy = false})
      : super(key: key);
  final String words;
  final VoidCallback? onPressed;
  final bool busy;

  @override
  Widget build(BuildContext context) => SizedBox(
        height: 50,
        width: double.infinity,
        child: FilledButton(
          style: FilledButton.styleFrom(
            backgroundColor: kSoniRed,
            foregroundColor: Colors.white,
            disabledBackgroundColor: kSoniRed.withOpacity(0.6),
            disabledForegroundColor: Colors.white,
            shape: const StadiumBorder(),
            textStyle:
                const TextStyle(fontSize: 16, fontWeight: FontWeight.w600),
          ),
          onPressed: busy ? null : onPressed,
          child: busy
              ? const SizedBox(
                  width: 22,
                  height: 22,
                  child: CircularProgressIndicator(
                      strokeWidth: 2.5, color: Colors.white))
              : Text(words),
        ),
      );
}

/// The first page of the phone app: the computers, and the sign-in before them.
class SoniHome extends StatelessWidget {
  const SoniHome({Key? key}) : super(key: key);

  @override
  Widget build(BuildContext context) => Obx(() =>
      gFFI.userModel.userName.isEmpty || soniSigningIn.value
          ? const SoniSignIn()
          : const SoniComputers());
}

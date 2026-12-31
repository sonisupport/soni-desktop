// The sign-in page of the phone app.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../common.dart';
import '../common/hbbs/hbbs.dart';
import '../common/widgets/login.dart';
import '../common/widgets/soni_forgot.dart';
import '../common/widgets/soni_words.dart';
import '../models/platform_model.dart';
import '../models/user_model.dart';
import 'soni_phone.dart';

/// Name and password, the same ones as on a computer.
class SoniSignIn extends StatefulWidget {
  const SoniSignIn({Key? key}) : super(key: key);

  @override
  State<SoniSignIn> createState() => _SoniSignInState();
}

class _SoniSignInState extends State<SoniSignIn> {
  final _name = TextEditingController();
  final _password = TextEditingController();
  final _passwordFocus = FocusNode();
  var _hidden = true;
  var _busy = false;
  String? _nameError;
  String? _passwordError;

  @override
  void dispose() {
    _name.dispose();
    _password.dispose();
    _passwordFocus.dispose();
    super.dispose();
  }

  Future<void> _signIn() async {
    final name = _name.text.trim();
    final password = _password.text;
    setState(() {
      _nameError = name.isEmpty ? 'Enter your user name' : null;
      _passwordError = password.isEmpty ? 'Enter your password' : null;
    });
    if (_busy || name.isEmpty || password.isEmpty) return;
    setState(() => _busy = true);
    soniSigningIn.value = true;
    String? error;
    try {
      final answer = await gFFI.userModel.login(LoginRequest(
          username: name,
          password: password,
          id: await bind.mainGetMyId(),
          uuid: await bind.mainGetUuid(),
          autoLogin: true,
          type: HttpType.kAuthReqTypeAccount));
      error = await _follow(answer);
    } on RequestException catch (e) {
      error = translate(e.cause);
    } catch (e) {
      error = plainReason('Unknown Error: $e');
    }
    if (error == null) {
      TextInput.finishAutofillContext();
      UserModel.updateOtherModels();
    }
    // Only now the list of computers may come.
    soniSigningIn.value = false;
    if (!mounted) return;
    setState(() {
      _busy = false;
      _passwordError = error;
    });
  }

  /// What the server wants next. Gives the words for the person when it did not work.
  Future<String?> _follow(LoginResponse answer) async {
    if (answer.type == HttpType.kAuthResTypeToken &&
        answer.access_token != null) {
      await bind.mainSetLocalOption(
          key: 'access_token', value: answer.access_token!);
      await bind.mainSetLocalOption(
          key: 'user_info', value: jsonEncode(answer.user ?? {}));
      return null;
    }
    if (answer.type == HttpType.kAuthResTypeEmailCheck) {
      final byApp = answer.tfa_type == HttpType.kAuthResTypeTfaCheck;
      final done =
          await verificationCodeDialog(answer.user, answer.secret, !byApp);
      return done == true ? null : 'The code was not entered.';
    }
    return 'The server gave an answer that this app does not know.';
  }

  @override
  Widget build(BuildContext context) =>
      SoniBars(soniCard(context), child: _page(context));

  Widget _page(BuildContext context) {
    final line = OutlineInputBorder(
        borderRadius: BorderRadius.circular(10),
        borderSide: BorderSide(color: soniLine(context)));
    final focused = line.copyWith(
        borderSide: BorderSide(color: soniRed(context), width: 2));
    InputDecoration look(String label, String? error, {Widget? suffix}) =>
        InputDecoration(
          labelText: label,
          floatingLabelStyle: TextStyle(color: soniRed(context)),
          errorText: error,
          errorMaxLines: 4,
          suffixIcon: suffix,
          border: line,
          enabledBorder: line,
          focusedBorder: focused,
        );
    return Scaffold(
      backgroundColor: soniCard(context),
      body: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 20),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 400),
              child: AutofillGroup(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    const Center(child: SoniSign(64)),
                    const SizedBox(height: 18),
                    const Text('Soni Desktop',
                        textAlign: TextAlign.center,
                        style: TextStyle(
                            fontSize: 24, fontWeight: FontWeight.w600)),
                    const SizedBox(height: 6),
                    Text('Sign in to see your computers.',
                        textAlign: TextAlign.center,
                        style:
                            TextStyle(fontSize: 15, color: soniSoft(context))),
                    const SizedBox(height: 28),
                    TextField(
                      controller: _name,
                      cursorColor: soniRed(context),
                      enabled: !_busy,
                      autocorrect: false,
                      enableSuggestions: false,
                      textInputAction: TextInputAction.next,
                      autofillHints: const [AutofillHints.username],
                      onSubmitted: (_) => _passwordFocus.requestFocus(),
                      decoration: look('User name', _nameError),
                    ),
                    const SizedBox(height: 16),
                    TextField(
                      controller: _password,
                      cursorColor: soniRed(context),
                      focusNode: _passwordFocus,
                      enabled: !_busy,
                      obscureText: _hidden,
                      autocorrect: false,
                      enableSuggestions: false,
                      textInputAction: TextInputAction.done,
                      autofillHints: const [AutofillHints.password],
                      onSubmitted: (_) => _signIn(),
                      decoration: look('Password', _passwordError,
                          suffix: IconButton(
                            tooltip:
                                _hidden ? 'Show password' : 'Hide password',
                            color: soniSoft(context),
                            icon: Icon(_hidden
                                ? Icons.visibility_outlined
                                : Icons.visibility_off_outlined),
                            onPressed: () => setState(() => _hidden = !_hidden),
                          )),
                    ),
                    const SizedBox(height: 22),
                    SoniButton('Sign in', busy: _busy, onPressed: _signIn),
                    Center(
                      child: Theme(
                        data: Theme.of(context).copyWith(
                            colorScheme: Theme.of(context)
                                .colorScheme
                                .copyWith(primary: soniRed(context))),
                        child: const SoniForgotPassword(),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

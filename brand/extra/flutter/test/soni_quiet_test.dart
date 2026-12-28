// No window on the other computer when somebody connects to it: the window of a
// connection stays closed, and still opens complete when something needs it.
// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import 'package:flutter/services.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/generated_bridge.dart';
import 'package:flutter_hbb/main.dart';
import 'package:flutter_hbb/models/platform_model.dart';
import 'package:flutter_test/flutter_test.dart';

class _Bridge extends Fake implements SonidesktopImpl {
  @override
  bool mainHideDock({dynamic hint}) => true;
}

void main() {
  testWidgets('the window of a connection opens only when it is needed',
      (tester) async {
    isTest = true;
    platformFFI.setBindingForTesting(_Bridge());
    const windowChannel = MethodChannel('window_manager');
    const screenChannel = MethodChannel('screen_retriever');
    final messenger = tester.binding.defaultBinaryMessenger;

    // What the system does with the window.
    final calls = <String>[];
    var visible = false, small = false;
    var opacity = 0.0;
    var bounds = Rect.fromLTWH(10, 10, 800, 600);
    messenger.setMockMethodCallHandler(windowChannel, (call) async {
      calls.add(call.method);
      final args = call.arguments;
      switch (call.method) {
        case 'isFullScreen':
        case 'isMaximized':
          return false;
        case 'isMinimized':
          return small;
        case 'minimize':
          small = visible = true;
          break;
        case 'restore':
          small = false;
          visible = true;
          break;
        case 'show':
          visible = true;
          break;
        case 'hide':
          visible = false;
          break;
        case 'getOpacity':
          return opacity;
        case 'setOpacity':
          opacity = args['opacity'];
          break;
        case 'setBounds':
          bounds = Rect.fromLTWH(
              args['x'] ?? bounds.left,
              args['y'] ?? bounds.top,
              args['width'] ?? bounds.width,
              args['height'] ?? bounds.height);
          break;
      }
      return null;
    });
    final display = {
      'id': 1,
      'size': {'width': 1920.0, 'height': 1080.0},
      'visiblePosition': {'x': 0.0, 'y': 0.0},
      'visibleSize': {'width': 1920.0, 'height': 1040.0},
    };
    messenger.setMockMethodCallHandler(
        screenChannel,
        (call) async => switch (call.method) {
              'getPrimaryDisplay' => display,
              'getAllDisplays' => {
                  'displays': [display]
                },
              _ => {'x': 100.0, 'y': 100.0},
            });
    addTearDown(() {
      messenger.setMockMethodCallHandler(windowChannel, null);
      messenger.setMockMethodCallHandler(screenChannel, null);
    });

    // Somebody connects, and one more: nothing touches the window.
    await hideCmWindow(isStartup: true);
    await hideCmWindow();
    await hideCmWindow();
    expect(calls, isEmpty);

    // A message comes in: the window opens with its size, in the corner.
    await showCmWindow();
    expect(calls.first, 'waitUntilReadyToShow');
    expect(calls, containsAll(['setSkipTaskbar', 'show', 'focus']));
    expect((visible, small, opacity), (true, false, 1.0));
    expect(bounds, const Rect.fromLTWH(1620, 0, 300, 490));

    // Asked again it stays as it is.
    calls.clear();
    await showCmWindow();
    expect(calls, ['getOpacity']);

    // It hides again, and comes back.
    await hideCmWindow();
    expect((visible, opacity), (false, 0.0));
    await showCmWindow();
    await tester.pump();
    expect((visible, small, opacity), (true, false, 1.0));
  });
}

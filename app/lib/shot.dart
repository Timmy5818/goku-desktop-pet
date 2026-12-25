// 開發用：自動切換每一頁並存成圖片，用來和原本的畫面逐頁比對。
// GOKU_SHOT=資料夾（- 表示只切換不存圖）  GOKU_SHOT_SEQ=misc,ai,who,who:working,look,about,child:lines:idle,scroll:120,...
import 'dart:io';
import 'dart:ui' as ui;
import 'package:flutter/rendering.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';
import 'model.dart';
import 'shell.dart';

final shotKey = GlobalKey();

Future<void> autoShots() async {
  final dir = Platform.environment['GOKU_SHOT'];
  if (dir == null) return;
  final seq = (Platform.environment['GOKU_SHOT_SEQ'] ?? 'misc,ai,who,look,about').split(',');
  await Future.delayed(const Duration(seconds: 2));
  for (final (i, s) in seq.indexed) {
    final a = s.split(':');
    if (a[0] != 'scroll') shell.close();
    if (a[0] == 'scroll') {
      shell.body.jumpTo(double.parse(a[1]));
    } else if (a[0] == 'area') {
      shell.goArea(a.length > 1 ? a[1] : '');
    } else if (a[0] == 'child') {
      shell.open(a[1], a.length > 2 ? a[2] : '');
    } else {
      shell.go(a[0]);
      if (a.length > 1) shell.cur = a[1];
      model.changed();
    }
    // 視窗被別的視窗蓋住時系統會暫停重畫，這裡強迫畫幾次
    for (var k = 0; k < 15; k++) {
      SchedulerBinding.instance.scheduleForcedFrame();
      await Future.delayed(const Duration(milliseconds: 100));
    }
    if (dir == '-') continue; // 只切換頁面不存圖（量記憶體用）
    final b = shotKey.currentContext!.findRenderObject() as RenderRepaintBoundary;
    final img = await b.toImage(pixelRatio: 1);
    final d = await img.toByteData(format: ui.ImageByteFormat.png);
    File('$dir/${i + 1}-${s.replaceAll(':', '_')}.png').writeAsBytesSync(d!.buffer.asUint8List());
  }
  exit(0);
}

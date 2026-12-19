// 試作版：一般頁 + 聊天畫面，用來量記憶體和看外觀
import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'dart:io';
import 'dart:ui' as ui;
import 'package:flutter/rendering.dart';
final shotKey = GlobalKey();
final sc = ScrollController();

void main() => runApp(const App());

class App extends StatefulWidget {
  const App({super.key});
  @override
  State<App> createState() => _AppState();
}

class _AppState extends State<App> {
  int tab = Platform.environment['PROTO_TAB'] == '1' ? 1 : 0;
  @override
  void initState() {
    super.initState();
    final out = Platform.environment['PROTO_SHOT'];
    Future.delayed(const Duration(seconds: 3), () async {
      if (tab == 1) {
        for (var i = 0; i < 40; i++) { await sc.animateTo(i * 600.0, duration: const Duration(milliseconds: 200), curve: Curves.linear); }
        stderr.writeln('scrolled');
      }
      if (out != null) {
        final b = shotKey.currentContext!.findRenderObject() as RenderRepaintBoundary;
        final img = await b.toImage(pixelRatio: 2);
        final d = await img.toByteData(format: ui.ImageByteFormat.png);
        File(out).writeAsBytesSync(d!.buffer.asUint8List());
        stderr.writeln('shot');
      }
    });
  }
  bool a = true, b = true, kana = true;
  double zoom = 100;
  @override
  Widget build(BuildContext context) {
    final dark = MediaQuery.platformBrightnessOf(context) == Brightness.dark;
    final ink = dark ? const Color(0xffececee) : const Color(0xff1d1d1f);
    final card = dark ? const Color(0xff2a2b2f) : const Color(0xfff6f6f7);
    final edge = dark ? const Color(0xff38393e) : const Color(0xffe6e6e8);
    final pane = dark ? const Color(0xff1e1f22) : Colors.white;
    Widget row(String t, Widget w, [String? d]) => Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
          child: Row(children: [
            Expanded(
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(t, style: const TextStyle(fontWeight: FontWeight.w600)),
              if (d != null) Text(d, style: TextStyle(fontSize: 12, color: ink.withValues(alpha: .6))),
            ])),
            w
          ]),
        );
    Widget cardOf(List<Widget> k) => Container(
          margin: const EdgeInsets.only(bottom: 10),
          decoration: BoxDecoration(color: card, border: Border.all(color: edge), borderRadius: BorderRadius.circular(10)),
          child: Column(children: [
            for (var i = 0; i < k.length; i++) ...[if (i > 0) Divider(height: 1, color: edge), k[i]]
          ]),
        );
    final general = ListView(padding: const EdgeInsets.all(20), children: [
      cardOf([
        row('開機自動啟動', CupertinoSwitch(value: a, onChanged: (v) => setState(() => a = v))),
        row('點一下會說話', CupertinoSwitch(value: b, onChanged: (v) => setState(() => b = v))),
      ]),
      const Padding(padding: EdgeInsets.fromLTRB(10, 10, 10, 8), child: Text('介面大小', style: TextStyle(fontWeight: FontWeight.w700))),
      cardOf([
        row('縮放', SizedBox(width: 300, child: Slider(min: 75, max: 200, divisions: 25, value: zoom, onChanged: (v) => setState(() => zoom = v)))),
      ]),
      cardOf([row('漢字標示假名', CupertinoSwitch(value: kana, onChanged: (v) => setState(() => kana = v)), '打開後，編輯台詞時才能加假名；關掉時只顯示漢字。')]),
    ]);
    final chat = SelectionArea(
      child: ListView.builder(
        controller: sc,
        padding: const EdgeInsets.all(20),
        itemCount: 200,
        itemBuilder: (c, i) => Container(
          margin: const EdgeInsets.only(bottom: 12),
          padding: const EdgeInsets.all(12),
          decoration: BoxDecoration(color: i.isEven ? card : pane, border: Border.all(color: edge), borderRadius: BorderRadius.circular(12)),
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text(i.isEven ? 'AI' : '你', style: const TextStyle(fontWeight: FontWeight.w700)),
            const SizedBox(height: 6),
            Text.rich(TextSpan(children: [
              TextSpan(text: '第 $i 則：'),
              const TextSpan(text: '粗體文字', style: TextStyle(fontWeight: FontWeight.w700)),
              TextSpan(text: '，這是一段很長的 AI 回答，用來測試捲動和選取複製。悟空（ごくう）は地球（ちきゅう）を守（まも）る。The quick brown fox jumps over the lazy dog. ' * 3),
            ])),
            const SizedBox(height: 8),
            Container(
              width: double.infinity,
              padding: const EdgeInsets.all(10),
              color: dark ? Colors.black26 : const Color(0x0f000000),
              child: const Text('fn main() {\n    println!("かめはめ波！");\n}', style: TextStyle(fontFamily: 'Menlo', fontFamilyFallback: ['Consolas'], fontSize: 12)),
            ),
          ]),
        ),
      ),
    );
    return MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ThemeData(brightness: dark ? Brightness.dark : Brightness.light, scaffoldBackgroundColor: pane, fontFamilyFallback: const ['PingFang TC', 'Microsoft JhengHei UI']),
      home: RepaintBoundary(key: shotKey, child: Scaffold(
        body: Row(children: [
          Container(
            width: 216,
            margin: const EdgeInsets.all(8),
            padding: const EdgeInsets.fromLTRB(10, 52, 10, 12),
            decoration: BoxDecoration(color: dark ? const Color(0xff2c2d32) : const Color(0xfff9fafc), borderRadius: BorderRadius.circular(16), border: Border.all(color: edge)),
            child: Column(children: [
              for (final (i, n) in [(0, '一般'), (1, '聊天（試作）')].indexed.map((e) => e.$2))
                ListTile(dense: true, selected: tab == i, title: Text(n), onTap: () => setState(() => tab = i)),
            ]),
          ),
          Expanded(child: tab == 0 ? general : chat),
        ]),
      ),
      ),
      shortcuts: {...WidgetsApp.defaultShortcuts, const SingleActivator(LogicalKeyboardKey.escape): const DoNothingAndStopPropagationIntent()},
    );
  }
}

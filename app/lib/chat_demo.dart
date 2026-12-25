// 聊天視窗的畫面樣品（假資料，還沒接 AI）。GOKU_CHAT_DEMO=1 時取代設定視窗啟動。
// macOS：側欄（對話清單、搜尋）和上方工具列是系統元件，寫在 MainFlutterWindow.swift；這裡只畫右邊的對話。
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'ui.dart';

const _ch = MethodChannel('goku/chat');

const _sessions = [
  {'group': 'goku-desktop-pet'},
  {'title': 'Mac 的開關改成系統真正的開關', 'date': '今天'},
  {'title': '外觀與位置拖人物時縮圖不會動', 'date': '今天'},
  {'title': '1.2.0 雲端打包與發布', 'date': '星期二'},
  {'title': '設定視窗改用 Flutter，量記憶體', 'date': '星期一'},
  {'group': 'VPS · my-website'},
  {'title': '首頁改成深色模式', 'date': '星期日'},
  {'title': '修正登入頁面的錯誤訊息', 'date': '12月18日'},
  {'title': '整理資料庫備份腳本', 'date': '12月15日'},
];

class ChatDemo extends StatefulWidget {
  const ChatDemo({super.key});
  @override
  State<ChatDemo> createState() => _ChatDemoState();
}

class _ChatDemoState extends State<ChatDemo> {
  int sel = 1;

  @override
  void initState() {
    super.initState();
    _ch.setMethodCallHandler((c) async {
      if (c.method == 'select') setState(() => sel = c.arguments as int);
    });
    _ch.invokeMethod('sessions', {'items': _sessions, 'sel': sel});
  }

  @override
  Widget build(BuildContext context) {
    final dark = MediaQuery.platformBrightnessOf(context) == Brightness.dark;
    p = Pal(dark);
    return MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ThemeData(
        brightness: dark ? Brightness.dark : Brightness.light,
        scaffoldBackgroundColor: Colors.transparent,
        fontFamilyFallback: fonts,
        splashFactory: NoSplash.splashFactory,
        highlightColor: Colors.transparent,
        hoverColor: Colors.transparent,
      ),
      home: Scaffold(body: _Chat(title: _sessions[sel]['title'] ?? '')),
    );
  }
}

/// 顏色：照 macOS 26 的系統顏色
class _C {
  static bool get d => p.dark;
  static Color get bg => d ? const Color(0xff1e1e1e) : const Color(0xffffffff);
  static Color get bubble => d ? const Color(0xff2f2f31) : const Color(0xffefeff1);
  static Color get card => d ? const Color(0xff262628) : const Color(0xfff6f6f7);
  static Color get line => d ? const Color(0x24ffffff) : const Color(0x1a000000);
  static Color get ink => d ? const Color(0xffececee) : const Color(0xff1d1d1f);
  static Color get dim => d ? const Color(0x99ebebf5) : const Color(0x993c3c43);
  static Color get faint => d ? const Color(0x4debebf5) : const Color(0x4d3c3c43);
  static Color get blue => d ? const Color(0xff0a84ff) : const Color(0xff007aff);
  static Color get green => d ? const Color(0xff30d158) : const Color(0xff28a745);
  static Color get code => d ? const Color(0xff161618) : const Color(0xfff5f5f7);
  static Color get field => d ? const Color(0xff2a2a2c) : const Color(0xffffffff);
}

TextStyle _s(double size, {Color? c, FontWeight w = FontWeight.w400, double h = 1.5}) =>
    TextStyle(fontSize: size, color: c ?? _C.ink, fontWeight: w, height: h, fontFamilyFallback: fonts);
TextStyle _m(double size, Color c) => TextStyle(fontSize: size, color: c, height: 1.55, fontFamily: 'Menlo', fontFamilyFallback: mono);

class _Chat extends StatelessWidget {
  final String title;
  const _Chat({required this.title});

  @override
  Widget build(BuildContext context) => ColoredBox(
        color: _C.bg,
        child: Column(children: [
          Expanded(
            child: ListView(padding: const EdgeInsets.fromLTRB(32, 64, 32, 24), children: [
              _w(Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Row(children: [
                  Flexible(child: Text(title, style: _s(17, w: FontWeight.w600, h: 1.3))),
                  const SizedBox(width: 6),
                  Icon(Icons.edit_outlined, size: 14, color: _C.faint),
                ]),
                const SizedBox(height: 4),
                Text('Claude Code · goku-desktop-pet · main', style: _s(12, c: _C.dim)),
                const SizedBox(height: 22),
                _user('Mac 的開關看起來不像系統原生的，按住、拖曳的感覺都不對。幫我改成系統真正的開關。'),
                const SizedBox(height: 18),
                _para([
                  const TextSpan(text: '我先看一下現在的開關是怎麼畫的，再決定要不要直接嵌入系統的 '),
                  _code('NSSwitch'),
                  const TextSpan(text: '。'),
                ]),
                const SizedBox(height: 10),
                _tool(Icons.description_outlined, '讀取', 'app/lib/ui.dart', done: true),
                _tool(Icons.search, '搜尋', 'AppKitView', done: true),
                _tool(Icons.edit_note, '修改', 'app/macos/Runner/MainFlutterWindow.swift', done: true, open: true),
                const SizedBox(height: 12),
                _para([
                  const TextSpan(text: '改好了。現在 macOS 上的開關是'),
                  TextSpan(text: '系統真正的開關', style: _s(14, w: FontWeight.w600)),
                  const TextSpan(text: '，按住會變成玻璃、可以拖曳，和系統設定一模一樣。要我順便推上 GitHub 嗎？'),
                ]),
                const SizedBox(height: 18),
                _user('好，推上去'),
                const SizedBox(height: 18),
                _ask(),
                const SizedBox(height: 14),
                Row(children: [
                  SizedBox(width: 14, height: 14, child: CircularProgressIndicator(strokeWidth: 1.6, color: _C.dim)),
                  const SizedBox(width: 8),
                  Text('等你確認…', style: _s(13, c: _C.dim)),
                ]),
              ])),
            ]),
          ),
          _input(),
        ]),
      );

  /// 內容寬度有上限，置中
  Widget _w(Widget c) => Center(child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 720), child: c));

  Widget _user(String s) => Align(
        alignment: Alignment.centerRight,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 520),
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 9),
            decoration: BoxDecoration(color: _C.bubble, borderRadius: BorderRadius.circular(18)),
            child: Text(s, style: _s(14)),
          ),
        ),
      );

  Widget _para(List<InlineSpan> spans) => Text.rich(TextSpan(style: _s(14, h: 1.65), children: spans));

  InlineSpan _code(String s) => WidgetSpan(
        alignment: PlaceholderAlignment.middle,
        child: Container(
          padding: const EdgeInsets.symmetric(horizontal: 5, vertical: 1),
          decoration: BoxDecoration(color: _C.bubble, borderRadius: BorderRadius.circular(5)),
          child: Text(s, style: _m(12.5, _C.ink)),
        ),
      );

  /// 工具執行過程：一行一個，可以展開
  Widget _tool(IconData ic, String verb, String target, {bool done = false, bool open = false}) => Padding(
        padding: const EdgeInsets.only(bottom: 4),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Row(children: [
            Icon(ic, size: 15, color: _C.dim),
            const SizedBox(width: 8),
            Text(verb, style: _s(13, c: _C.dim)),
            const SizedBox(width: 6),
            Flexible(child: Text(target, style: _m(12.5, _C.ink), overflow: TextOverflow.ellipsis)),
            const SizedBox(width: 6),
            if (done) Icon(Icons.check, size: 14, color: _C.green),
            const SizedBox(width: 4),
            Icon(open ? Icons.keyboard_arrow_down : Icons.chevron_right, size: 16, color: _C.faint),
          ]),
          if (open) Padding(padding: const EdgeInsets.fromLTRB(23, 6, 0, 4), child: _diff()),
        ]),
      );

  Widget _diff() {
    final kw = _C.d ? const Color(0xffff7ab2) : const Color(0xffad3da4);
    final ty = _C.d ? const Color(0xff6bdfff) : const Color(0xff0b4f79);
    final str = _C.d ? const Color(0xfffc6a5d) : const Color(0xffc41a16);
    final add = _C.d ? const Color(0x2230d158) : const Color(0x1f28a745);
    final del = _C.d ? const Color(0x22ff453a) : const Color(0x1fff3b30);
    Widget ln(String sign, List<TextSpan> t, [Color? bg]) => Container(
          color: bg,
          padding: const EdgeInsets.symmetric(horizontal: 12),
          child: Text.rich(TextSpan(style: _m(12, _C.ink), children: [TextSpan(text: '$sign ', style: _m(12, _C.faint)), ...t])),
        );
    return Container(
      clipBehavior: Clip.antiAlias,
      decoration: BoxDecoration(color: _C.code, borderRadius: BorderRadius.circular(10), border: Border.all(color: _C.line)),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Container(
          padding: const EdgeInsets.fromLTRB(12, 7, 8, 7),
          decoration: BoxDecoration(border: Border(bottom: BorderSide(color: _C.line))),
          child: Row(children: [
            Text('MainFlutterWindow.swift', style: _s(12, c: _C.dim)),
            const Spacer(),
            Text('+18  −2', style: _m(11.5, _C.dim)),
            const SizedBox(width: 10),
            Icon(Icons.copy_outlined, size: 13, color: _C.dim),
          ]),
        ),
        const SizedBox(height: 6),
        ln(' ', [TextSpan(text: 'class ', style: TextStyle(color: kw)), TextSpan(text: 'NativeSwitchView', style: TextStyle(color: ty)), const TextSpan(text: ': NSObject {')]),
        ln('−', [const TextSpan(text: '  // 自己畫的開關')], del),
        ln('+', [TextSpan(text: '  let ', style: TextStyle(color: kw)), const TextSpan(text: 'sw = '), TextSpan(text: 'NSSwitch', style: TextStyle(color: ty)), const TextSpan(text: '()')], add),
        ln('+', [const TextSpan(text: '  sw.controlSize = .small')], add),
        ln('+', [const TextSpan(text: '  sw.toolTip = '), TextSpan(text: '"系統開關"', style: TextStyle(color: str))], add),
        ln(' ', [const TextSpan(text: '}')]),
        const SizedBox(height: 6),
      ]),
    );
  }

  /// AI 要求同意：卡片＋三顆按鈕
  Widget _ask() => Container(
        padding: const EdgeInsets.fromLTRB(16, 14, 16, 14),
        decoration: BoxDecoration(color: _C.card, borderRadius: BorderRadius.circular(14), border: Border.all(color: _C.line)),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Row(children: [
            Icon(Icons.terminal, size: 16, color: _C.blue),
            const SizedBox(width: 8),
            Text('Claude 想要執行指令', style: _s(13, w: FontWeight.w600)),
          ]),
          const SizedBox(height: 10),
          Container(
            width: double.infinity,
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
            decoration: BoxDecoration(color: _C.code, borderRadius: BorderRadius.circular(8)),
            child: Text('git push origin main', style: _m(12.5, _C.ink)),
          ),
          const SizedBox(height: 12),
          Row(mainAxisAlignment: MainAxisAlignment.end, children: [
            _btn('拒絕'),
            const SizedBox(width: 8),
            _btn('這次對話都允許'),
            const SizedBox(width: 8),
            _btn('允許', primary: true),
          ]),
        ]),
      );

  Widget _btn(String s, {bool primary = false}) => Container(
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 5),
        decoration: BoxDecoration(
          color: primary ? _C.blue : _C.bubble,
          borderRadius: BorderRadius.circular(99),
        ),
        child: Text(s, style: _s(13, c: primary ? Colors.white : _C.ink, w: FontWeight.w500, h: 1.3)),
      );

  /// 最下面：膠囊輸入框＋右邊圓形送出鈕，底下一行小字
  Widget _input() => Padding(
        padding: const EdgeInsets.fromLTRB(32, 0, 32, 12),
        child: _w(Column(children: [
          Row(crossAxisAlignment: CrossAxisAlignment.end, children: [
            Expanded(
              child: Container(
                padding: const EdgeInsets.fromLTRB(6, 6, 8, 6),
                decoration: BoxDecoration(
                  color: _C.field,
                  borderRadius: BorderRadius.circular(22),
                  border: Border.all(color: _C.line),
                  boxShadow: [BoxShadow(color: Colors.black.withValues(alpha: _C.d ? .3 : .06), blurRadius: 12, offset: const Offset(0, 3))],
                ),
                child: Row(children: [
                  _round(Icons.add, 30, _C.bubble, _C.ink),
                  const SizedBox(width: 10),
                  Expanded(child: Text('傳訊息給 Claude Code…', style: _s(14, c: _C.faint, h: 1.3))),
                  _chip('Opus 5.5'),
                  const SizedBox(width: 6),
                  _chip('每次詢問'),
                ]),
              ),
            ),
            const SizedBox(width: 10),
            _round(Icons.arrow_upward, 44, _C.blue, Colors.white),
          ]),
          const SizedBox(height: 8),
          Text('AI 可能會出錯，重要的內容請自己再確認。', style: _s(11, c: _C.faint)),
        ])),
      );

  Widget _round(IconData ic, double size, Color bg, Color fg) => Container(
        width: size,
        height: size,
        decoration: BoxDecoration(color: bg, shape: BoxShape.circle),
        child: Icon(ic, size: size * .5, color: fg),
      );

  Widget _chip(String s) => Container(
        padding: const EdgeInsets.fromLTRB(10, 4, 6, 4),
        decoration: BoxDecoration(color: _C.bubble, borderRadius: BorderRadius.circular(99)),
        child: Row(mainAxisSize: MainAxisSize.min, children: [
          Text(s, style: _s(12, c: _C.dim, h: 1.2)),
          Icon(Icons.expand_more, size: 14, color: _C.dim),
        ]),
      );
}

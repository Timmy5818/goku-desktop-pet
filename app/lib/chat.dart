// 聊天視窗的畫面。AI 由 Rust 的管家（src/chat/）負責跑，這裡只顯示和把操作傳回去。
// macOS：側欄（對話清單）和上方工具列是系統元件（MainFlutterWindow.swift 的 ChatWindowParts），
// 這裡只畫右邊的對話，清單資料透過 goku/chat 交給系統側欄。
import 'dart:async';
import 'dart:io';
import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'bridge.dart';
import 'ui.dart';

const _native = MethodChannel('goku/chat');

// ── 資料 ──

class Part {
  final String type; // text | tool
  String text;
  final String id, name;
  final dynamic input;
  bool? ok;
  String? output;
  bool open = false;
  Part.text(this.text) : type = 'text', id = '', name = '', input = null;
  Part.tool(this.id, this.name, this.input) : type = 'tool', text = '';
  factory Part.from(Map m) {
    if (m['type'] == 'tool') {
      return Part.tool('${m['id']}', '${m['name']}', m['input'])
        ..ok = m['ok'] as bool?
        ..output = m['output'] as String?;
    }
    return Part.text('${m['text'] ?? ''}');
  }
}

class Msg {
  final String role;
  final List<Part> parts;
  Msg(this.role, this.parts);
}

class ChatModel extends ChangeNotifier {
  List<Map> sources = [];
  String? id;
  String title = '';
  String cwd = '';
  String home = '';
  String search = '';
  bool claude = true;
  bool busy = false;
  bool opened = false;
  /// 已經載入的第一則在整段對話裡的位置；0 = 全部載入了
  int start = 0;
  bool loadingOlder = false;
  final msgs = <Msg>[];
  /// 下面輸入框要填的字（編輯舊訊息時用）
  final draft = ValueNotifier<String?>(null);
  final toast = ValueNotifier<String?>(null);

  void notify() => notifyListeners();
}

final chat = ChatModel();

String _base(String p) {
  final s = p.split(RegExp(r'[\\/]')).where((x) => x.isNotEmpty).toList();
  return s.isEmpty ? p : s.last;
}

String _when(int ms) {
  final d = DateTime.fromMillisecondsSinceEpoch(ms);
  final now = DateTime.now();
  final days = DateTime(now.year, now.month, now.day).difference(DateTime(d.year, d.month, d.day)).inDays;
  if (days <= 0) return '${d.hour.toString().padLeft(2, '0')}:${d.minute.toString().padLeft(2, '0')}';
  if (days == 1) return '昨天';
  if (days < 7) return '星期${'一二三四五六日'[d.weekday - 1]}';
  return '${d.month}月${d.day}日';
}

/// 側欄：每個來源（本機 Claude Code、VPS…）一段，段裡先放釘選的，再依資料夾分小標題
void _pushSidebar() {
  final q = chat.search.trim().toLowerCase();
  final out = <Map<String, dynamic>>[];
  for (final src in chat.sources) {
    final all = (src['sessions'] as List).cast<Map>().where((s) => q.isEmpty || '${s['title']}'.toLowerCase().contains(q));
    Map<String, String> row(Map s) =>
        {'key': '${s['id']}', 'title': '${s['title']}', 'date': _when(s['time'] as int? ?? 0), 'pinned': s['pinned'] == true ? '1' : ''};
    final rows = <Map<String, String>>[];
    final pins = all.where((s) => s['pinned'] == true).toList();
    if (pins.isNotEmpty) {
      rows.add({'group': '已釘選'});
      rows.addAll(pins.map(row));
    }
    final groups = <String, List<Map>>{};
    for (final s in all.where((s) => s['pinned'] != true)) {
      groups.putIfAbsent('${s['cwd']}', () => []).add(s);
    }
    for (final e in groups.entries) {
      rows.add({'group': e.key == chat.home ? '家目錄' : _base(e.key)});
      rows.addAll(e.value.map(row));
    }
    out.add({
      'id': src['id'],
      'name': src['name'],
      'symbol': src['symbol'],
      'image': src['image'],
      'collapsed': src['collapsed'] == true,
      'rows': rows,
    });
  }
  _native.invokeMethod('sessions', {'sources': out, 'sel': chat.id});
}

void _pushTitle() => _native.invokeMethod('title', {'text': chat.opened ? (chat.title.isEmpty ? '新對話' : chat.title) : '', 'editable': chat.id != null});

Msg _msg(Map m) => Msg('${m['role']}', [for (final x in m['parts'] as List) Part.from(x as Map)]);

/// 整段對話轉成 Markdown（複製用）
String _markdown(Iterable<Msg> msgs) => msgs
    .map((m) => '${m.role == 'user' ? '**你**' : '**AI**'}\n\n${m.parts.where((x) => x.type == 'text').map((x) => x.text).join('\n\n')}')
    .join('\n\n---\n\n');

void _copy(String s, [String note = '已複製']) {
  Clipboard.setData(ClipboardData(text: s));
  chat.toast.value = note;
}

void startChat() {
  // 開發用截圖：視窗被蓋住時系統會暫停重畫，強迫它畫
  if (Platform.environment['GOKU_WINSHOT'] != null) {
    Timer.periodic(const Duration(milliseconds: 500), (_) => SchedulerBinding.instance.scheduleForcedFrame());
  }
  _native.setMethodCallHandler((c) async {
    final a = c.arguments;
    switch (c.method) {
      case 'select':
        if (a != chat.id) Bridge.send({'cmd': 'open', 'id': a});
      case 'new':
        Bridge.send({'cmd': 'new'});
      case 'icon':
        Bridge.send({'cmd': 'icon', 'source': a['source'], 'path': a['path']});
      case 'rename':
        Bridge.send({'cmd': 'rename', 'source': a['source'], 'name': a['name']});
      case 'collapse':
        Bridge.send({'cmd': 'collapse', 'source': a['source'], 'collapsed': a['collapsed']});
      case 'search':
        chat.search = '$a';
        _pushSidebar();
      case 'pin':
        Bridge.send({'cmd': 'pin', 'id': a['id'], 'on': a['on']});
      case 'retitleSession':
        Bridge.send({'cmd': 'retitle', 'id': a['id'], 'title': a['title']});
        if (a['id'] == chat.id) chat.title = '${a['title']}';
        _pushTitle();
      case 'retitle':
        if (chat.id != null) Bridge.send({'cmd': 'retitle', 'id': chat.id, 'title': a});
        chat.title = '$a';
      case 'delete':
        Bridge.send({'cmd': 'delete', 'id': a});
      case 'deleteCur':
        if (chat.id != null) Bridge.send({'cmd': 'delete', 'id': chat.id});
      case 'regen':
        regenerate();
      case 'copyAll':
        if (chat.msgs.isNotEmpty) _copy(_markdown(chat.msgs), chat.start > 0 ? '已複製目前載入的對話' : '已複製整段對話');
    }
  });
  Bridge.on('init', (a) {
    chat.home = '${a['home'] ?? ''}';
    chat.claude = a['claude'] == true;
    chat.notify();
  });
  Bridge.on('sessions', (a) {
    chat.sources = List<Map>.from(a['sources'] as List);
    _pushSidebar();
  });
  Bridge.on('history', (a) {
    chat.opened = true;
    chat.busy = false;
    chat.loadingOlder = false;
    chat.id = a['id'] as String?;
    chat.start = a['start'] as int? ?? 0;
    final it = a['item'] as Map?;
    chat.title = it == null ? '' : '${it['title']}';
    final first = (a['messages'] as List).cast<Map>().where((m) => m['role'] == 'user').firstOrNull;
    if (chat.title.isEmpty && first != null) chat.title = '${(first['parts'] as List).first['text']}'.split('\n').first;
    chat.cwd = '${it?['cwd'] ?? a['cwd'] ?? ''}';
    chat.msgs
      ..clear()
      ..addAll((a['messages'] as List).cast<Map>().map(_msg));
    chat.notify();
    _pushSidebar();
    _pushTitle();
  });
  Bridge.on('older', (a) {
    if (a['id'] != chat.id) return;
    chat.loadingOlder = false;
    chat.start = a['start'] as int? ?? 0;
    chat.msgs.insertAll(0, (a['messages'] as List).cast<Map>().map(_msg));
    chat.notify();
  });
  Bridge.on('toast', (a) => chat.toast.value = '$a');
  Bridge.on('ev', (e) => _onEv(e as Map));
  Bridge.start();
  Bridge.send({'cmd': 'ready'});
}

void loadOlder() {
  if (chat.start <= 0 || chat.loadingOlder) return;
  chat.loadingOlder = true;
  Bridge.send({'cmd': 'older', 'before': chat.start});
}

Msg _assistant() {
  if (chat.msgs.isEmpty || chat.msgs.last.role != 'assistant') chat.msgs.add(Msg('assistant', []));
  return chat.msgs.last;
}

void _onEv(Map e) {
  switch (e['kind']) {
    case 'session':
      final first = chat.id == null;
      chat.id = '${e['id']}';
      if (first) _pushTitle();
    case 'text':
      final m = _assistant();
      if (m.parts.isEmpty || m.parts.last.type != 'text') m.parts.add(Part.text(''));
      m.parts.last.text += '${e['text']}';
    case 'tool':
      _assistant().parts.add(Part.tool('${e['id']}', '${e['name']}', e['input']));
    case 'toolResult':
      for (final m in chat.msgs.reversed) {
        for (final x in m.parts) {
          if (x.type == 'tool' && x.id == e['id']) {
            x.ok = e['ok'] == true;
            x.output = '${e['output'] ?? ''}';
          }
        }
      }
    case 'done':
      chat.busy = false;
      if (e['error'] != null) _assistant().parts.add(Part.text('⚠️ ${e['error']}'));
    case 'exited':
      chat.busy = false;
  }
  chat.notify();
}

void send(String text) {
  final t = text.trim();
  if (t.isEmpty || chat.busy) return;
  if (chat.title.isEmpty) chat.title = t.split('\n').first;
  final wasOpen = chat.opened;
  chat.opened = true;
  chat.msgs.add(Msg('user', [Part.text(t)]));
  chat.busy = true;
  chat.notify();
  if (!wasOpen) _pushTitle();
  Bridge.send({'cmd': 'send', 'text': t});
}

/// 重新產生：把最後一句再問一次
void regenerate() {
  final last = chat.msgs.lastWhere((m) => m.role == 'user', orElse: () => Msg('', []));
  if (last.parts.isEmpty) return;
  send(last.parts.map((x) => x.text).join('\n'));
}

// ── 畫面 ──

class ChatApp extends StatelessWidget {
  const ChatApp({super.key});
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
        textSelectionTheme: TextSelectionThemeData(selectionColor: _C.blue.withValues(alpha: .3), cursorColor: _C.blue),
      ),
      home: Scaffold(body: ListenableBuilder(listenable: chat, builder: (context, _) => _Pane())),
    );
  }
}

/// 顏色：照 macOS 26 的系統顏色
class _C {
  static bool get d => p.dark;
  static Color get bg => d ? const Color(0xff1e1e1e) : const Color(0xffffffff);
  static Color get bubble => d ? const Color(0xff2f2f31) : const Color(0xffefeff1);
  static Color get line => d ? const Color(0x24ffffff) : const Color(0x1a000000);
  static Color get ink => d ? const Color(0xffececee) : const Color(0xff1d1d1f);
  static Color get dim => d ? const Color(0x99ebebf5) : const Color(0x993c3c43);
  static Color get faint => d ? const Color(0x4debebf5) : const Color(0x4d3c3c43);
  static Color get blue => d ? const Color(0xff0a84ff) : const Color(0xff007aff);
  static Color get green => d ? const Color(0xff30d158) : const Color(0xff28a745);
  static Color get red => d ? const Color(0xffff453a) : const Color(0xffff3b30);
  static Color get code => d ? const Color(0xff161618) : const Color(0xfff5f5f7);
  static Color get field => d ? const Color(0xff2a2a2c) : const Color(0xffffffff);
}

TextStyle _s(double size, {Color? c, FontWeight w = FontWeight.w400, double h = 1.5}) =>
    TextStyle(fontSize: size, color: c ?? _C.ink, fontWeight: w, height: h, fontFamilyFallback: fonts);
TextStyle _m(double size, Color c) => TextStyle(fontSize: size, color: c, height: 1.5, fontFamily: 'Menlo', fontFamilyFallback: mono);

Widget _w(Widget c) => Center(child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 760), child: SizedBox(width: double.infinity, child: c)));

class _Pane extends StatefulWidget {
  const _Pane();
  @override
  State<_Pane> createState() => _PaneState();
}

class _PaneState extends State<_Pane> {
  final scroll = ScrollController();
  final input = TextEditingController();
  final focus = FocusNode();
  bool far = false; // 離最下面很遠：顯示「到最下面」按鈕

  @override
  void initState() {
    super.initState();
    // 清單是倒過來的（0 = 最下面），捲到頂端附近就載入更早的訊息
    scroll.addListener(() {
      if (!scroll.hasClients) return;
      final p = scroll.position;
      if (p.pixels > p.maxScrollExtent - 600) loadOlder();
      final f = p.pixels > 400;
      if (f != far) setState(() => far = f);
    });
    chat.draft.addListener(_fill);
    chat.toast.addListener(_toast);
  }

  void _fill() {
    final d = chat.draft.value;
    if (d == null) return;
    input.text = d;
    input.selection = TextSelection.collapsed(offset: d.length);
    focus.requestFocus();
    chat.draft.value = null;
  }

  Timer? _toastTimer;
  void _toast() {
    _toastTimer?.cancel();
    if (chat.toast.value != null) _toastTimer = Timer(const Duration(milliseconds: 1600), () => chat.toast.value = null);
    setState(() {});
  }

  void _bottom() {
    if (scroll.hasClients) scroll.animateTo(0, duration: const Duration(milliseconds: 250), curve: Curves.easeOut);
  }

  @override
  Widget build(BuildContext context) => ColoredBox(
        color: _C.bg,
        child: Column(children: [
          Expanded(
            child: Stack(children: [
              Positioned.fill(child: chat.opened ? _list() : _empty()),
              if (far && chat.opened)
                Positioned(
                  bottom: 10,
                  left: 0,
                  right: 0,
                  child: Center(child: _roundBtn(Icons.arrow_downward, '到最下面', _bottom)),
                ),
              if (chat.toast.value != null)
                Positioned(
                  top: 60,
                  left: 0,
                  right: 0,
                  child: Center(
                    child: Container(
                      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6),
                      decoration: BoxDecoration(color: _C.ink.withValues(alpha: .85), borderRadius: BorderRadius.circular(99)),
                      child: Text(chat.toast.value!, style: _s(12.5, c: _C.bg, h: 1.3)),
                    ),
                  ),
                ),
            ]),
          ),
          _input(),
        ]),
      );

  Widget _roundBtn(IconData ic, String tip, VoidCallback onTap) => Tooltip(
        message: tip,
        child: GestureDetector(
          onTap: onTap,
          child: MouseRegion(
            cursor: SystemMouseCursors.click,
            child: Container(
              width: 34,
              height: 34,
              decoration: BoxDecoration(
                color: _C.field,
                shape: BoxShape.circle,
                border: Border.all(color: _C.line),
                boxShadow: [BoxShadow(color: Colors.black.withValues(alpha: _C.d ? .35 : .1), blurRadius: 8, offset: const Offset(0, 2))],
              ),
              child: Icon(ic, size: 17, color: _C.ink),
            ),
          ),
        ),
      );

  Widget _empty() => Center(
        child: Text(chat.claude ? '選左邊的對話接著聊，或直接打字開始新的對話' : '找不到 Claude Code，請先安裝並登入', style: _s(14, c: _C.dim)),
      );

  /// 倒過來的清單：一打開就在最下面，往上捲才建立舊訊息的畫面
  Widget _list() {
    final n = chat.msgs.length;
    final extra = chat.busy ? 1 : 0;
    return SelectionArea(
      child: ListView.builder(
        controller: scroll,
        reverse: true,
        padding: const EdgeInsets.fromLTRB(32, 16, 32, 64),
        itemCount: n + extra + 1,
        itemBuilder: (context, i) {
          if (i < extra) {
            return _w(Padding(
              padding: const EdgeInsets.only(top: 4, bottom: 8),
              child: Row(children: [
                SizedBox(width: 13, height: 13, child: CircularProgressIndicator(strokeWidth: 1.6, color: _C.dim)),
                const SizedBox(width: 8),
                Text('思考中…', style: _s(13, c: _C.dim)),
              ]),
            ));
          }
          final k = n - 1 - (i - extra);
          if (k < 0) {
            // 最上面：還有更早的就顯示載入中，全部載完就顯示資料夾
            return _w(Padding(
              padding: const EdgeInsets.only(bottom: 18),
              child: chat.start > 0
                  ? Center(child: SizedBox(width: 16, height: 16, child: CircularProgressIndicator(strokeWidth: 1.6, color: _C.dim)))
                  : Text('Claude Code · ${_base(chat.cwd)}', style: _s(12, c: _C.dim), textAlign: TextAlign.center),
            ));
          }
          final m = chat.msgs[k];
          final last = k == n - 1;
          return _w(Padding(
            padding: const EdgeInsets.only(bottom: 16),
            child: m.role == 'user' ? _user(m) : _assistantView(m, last: last && !chat.busy),
          ));
        },
      ),
    );
  }

  Widget _act(IconData ic, String tip, VoidCallback onTap) => Tooltip(
        message: tip,
        child: GestureDetector(
          onTap: onTap,
          child: MouseRegion(
            cursor: SystemMouseCursors.click,
            child: Padding(padding: const EdgeInsets.all(4), child: Icon(ic, size: 15, color: _C.dim)),
          ),
        ),
      );

  String _text(Msg m) => m.parts.where((x) => x.type == 'text').map((x) => x.text).join('\n\n');

  Widget _user(Msg m) => _Hover(
        builder: (hover) => Column(crossAxisAlignment: CrossAxisAlignment.end, children: [
          Align(
            alignment: Alignment.centerRight,
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 540),
              child: Container(
                padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 9),
                decoration: BoxDecoration(color: _C.bubble, borderRadius: BorderRadius.circular(18)),
                child: Text(_text(m), style: _s(14)),
              ),
            ),
          ),
          SizedBox(
            height: 26,
            child: Opacity(
              opacity: hover ? 1 : 0,
              child: Row(mainAxisSize: MainAxisSize.min, children: [
                _act(Icons.copy_outlined, '複製', () => _copy(_text(m))),
                _act(Icons.edit_outlined, '編輯後重新送出', () => chat.draft.value = _text(m)),
              ]),
            ),
          ),
        ]),
      );

  Widget _assistantView(Msg m, {bool last = false}) => _Hover(
        builder: (hover) => Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          for (final x in m.parts)
            Padding(padding: const EdgeInsets.only(bottom: 6), child: x.type == 'tool' ? _tool(x) : _md(x.text)),
          SizedBox(
            height: 26,
            child: Opacity(
              opacity: hover || last ? 1 : 0,
              child: Row(children: [
                _act(Icons.copy_outlined, '複製', () => _copy(_text(m))),
                if (last) _act(Icons.refresh, '重新產生', regenerate),
              ]),
            ),
          ),
        ]),
      );

  // ── 工具執行過程 ──

  static const _verbs = {
    'Bash': ('執行', Icons.terminal, 'command'),
    'Read': ('讀取', Icons.description_outlined, 'file_path'),
    'Write': ('寫入', Icons.note_add_outlined, 'file_path'),
    'Edit': ('修改', Icons.edit_note, 'file_path'),
    'MultiEdit': ('修改', Icons.edit_note, 'file_path'),
    'NotebookEdit': ('修改', Icons.edit_note, 'notebook_path'),
    'Grep': ('搜尋', Icons.search, 'pattern'),
    'Glob': ('找檔案', Icons.folder_open_outlined, 'pattern'),
    'WebFetch': ('讀網頁', Icons.public, 'url'),
    'WebSearch': ('搜尋網路', Icons.travel_explore, 'query'),
    'Task': ('交給助手', Icons.group_outlined, 'description'),
    'Agent': ('交給助手', Icons.group_outlined, 'description'),
    'TodoWrite': ('更新待辦', Icons.checklist, ''),
  };

  Widget _tool(Part x) {
    final v = _verbs[x.name];
    final inp = x.input is Map ? x.input as Map : const {};
    var target = v == null || v.$3.isEmpty ? '' : '${inp[v.$3] ?? ''}';
    if (v == null) target = inp.values.whereType<String>().firstOrNull ?? '';
    if (x.name == 'Read' || x.name == 'Write' || x.name.contains('Edit')) {
      if (chat.cwd.isNotEmpty && target.startsWith('${chat.cwd}/')) target = target.substring(chat.cwd.length + 1);
    }
    target = target.split('\n').first;
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      GestureDetector(
        onTap: () => setState(() => x.open = !x.open),
        child: MouseRegion(
          cursor: SystemMouseCursors.click,
          child: Row(children: [
            Icon(v?.$2 ?? Icons.extension_outlined, size: 15, color: _C.dim),
            const SizedBox(width: 8),
            Text(v?.$1 ?? x.name, style: _s(13, c: _C.dim)),
            const SizedBox(width: 6),
            Flexible(child: Text(target, style: _m(12.5, _C.ink), maxLines: 1, overflow: TextOverflow.ellipsis)),
            const SizedBox(width: 6),
            if (x.ok == true) Icon(Icons.check, size: 14, color: _C.green),
            if (x.ok == false) Icon(Icons.close, size: 14, color: _C.red),
            if (x.ok == null) SizedBox(width: 11, height: 11, child: CircularProgressIndicator(strokeWidth: 1.4, color: _C.dim)),
            const SizedBox(width: 4),
            Icon(x.open ? Icons.keyboard_arrow_down : Icons.chevron_right, size: 16, color: _C.faint),
          ]),
        ),
      ),
      if (x.open)
        Padding(
          padding: const EdgeInsets.fromLTRB(23, 6, 0, 4),
          child: _box([
            if (x.name == 'Bash') '\$ ${inp['command'] ?? ''}',
            if (x.name.contains('Edit') && inp['old_string'] != null) '− ${inp['old_string']}\n+ ${inp['new_string']}',
            if (x.output != null && x.output!.isNotEmpty) _clip(x.output!),
          ].join('\n\n')),
        ),
    ]);
  }

  String _clip(String s) => s.length > 6000 ? '${s.substring(0, 6000)}\n…（後面還有 ${s.length - 6000} 字）' : s;

  Widget _box(String s, {String? lang, bool copy = false}) => Container(
        width: double.infinity,
        decoration: BoxDecoration(color: _C.code, borderRadius: BorderRadius.circular(10), border: Border.all(color: _C.line)),
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          if (copy || (lang != null && lang.isNotEmpty))
            Container(
              padding: const EdgeInsets.fromLTRB(12, 4, 4, 4),
              decoration: BoxDecoration(border: Border(bottom: BorderSide(color: _C.line))),
              child: Row(children: [
                Text(lang ?? '', style: _s(11.5, c: _C.dim, h: 1.2)),
                const Spacer(),
                if (copy) _act(Icons.copy_outlined, '複製程式碼', () => _copy(s)),
              ]),
            ),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 9),
            child: SingleChildScrollView(scrollDirection: Axis.horizontal, child: Text(s, style: _m(12, _C.ink))),
          ),
        ]),
      );

  // ── Markdown（基本：標題、清單、粗體、行內程式碼、程式碼區塊）──

  Widget _md(String src) {
    final out = <Widget>[];
    final lines = src.split('\n');
    var i = 0;
    final para = <String>[];
    void flush() {
      if (para.isEmpty) return;
      out.add(Padding(padding: const EdgeInsets.only(bottom: 6), child: Text.rich(_inline(para.join('\n'), _s(14, h: 1.65)))));
      para.clear();
    }

    while (i < lines.length) {
      final l = lines[i];
      final fence = RegExp(r'^\s*```(\S*)').firstMatch(l);
      if (fence != null) {
        flush();
        final code = <String>[];
        i++;
        while (i < lines.length && !lines[i].trimLeft().startsWith('```')) {
          code.add(lines[i++]);
        }
        i++;
        out.add(Padding(padding: const EdgeInsets.only(bottom: 8), child: _box(code.join('\n'), lang: fence.group(1), copy: true)));
        continue;
      }
      final h = RegExp(r'^(#{1,4})\s+(.*)').firstMatch(l);
      final li = RegExp(r'^(\s*)([-*]|\d+\.)\s+(.*)').firstMatch(l);
      if (h != null) {
        flush();
        out.add(Padding(
          padding: const EdgeInsets.only(top: 6, bottom: 4),
          child: Text.rich(_inline(h.group(2)!, _s(h.group(1)!.length <= 2 ? 16 : 14.5, w: FontWeight.w600))),
        ));
      } else if (li != null) {
        flush();
        final mark = li.group(2)!.endsWith('.') ? li.group(2)! : '•';
        out.add(Padding(
          padding: EdgeInsets.only(left: 4.0 + li.group(1)!.length * 6, bottom: 3),
          child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
            SizedBox(width: 18, child: Text(mark, style: _s(14, c: _C.dim, h: 1.65))),
            Expanded(child: Text.rich(_inline(li.group(3)!, _s(14, h: 1.65)))),
          ]),
        ));
      } else if (l.trim().isEmpty) {
        flush();
      } else {
        para.add(l);
      }
      i++;
    }
    flush();
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: out);
  }

  TextSpan _inline(String s, TextStyle base) {
    final spans = <InlineSpan>[];
    final re = RegExp(r'\*\*(.+?)\*\*|`([^`]+)`');
    var at = 0;
    for (final m in re.allMatches(s)) {
      if (m.start > at) spans.add(TextSpan(text: s.substring(at, m.start)));
      if (m.group(1) != null) {
        spans.add(TextSpan(text: m.group(1), style: const TextStyle(fontWeight: FontWeight.w600)));
      } else {
        spans.add(TextSpan(text: m.group(2), style: _m(base.fontSize! - 1.5, _C.ink).copyWith(backgroundColor: _C.bubble)));
      }
      at = m.end;
    }
    if (at < s.length) spans.add(TextSpan(text: s.substring(at)));
    return TextSpan(style: base, children: spans);
  }

  // ── 輸入區 ──

  void _submit() {
    if (chat.busy) return;
    final t = input.text;
    if (t.trim().isEmpty) return;
    input.clear();
    _bottom();
    send(t);
  }

  Widget _input() => Padding(
        padding: const EdgeInsets.fromLTRB(32, 0, 32, 12),
        child: _w(Column(children: [
          Row(crossAxisAlignment: CrossAxisAlignment.end, children: [
            Expanded(
              child: Container(
                padding: const EdgeInsets.fromLTRB(16, 4, 10, 4),
                constraints: const BoxConstraints(minHeight: 44),
                decoration: BoxDecoration(
                  color: _C.field,
                  borderRadius: BorderRadius.circular(22),
                  border: Border.all(color: _C.line),
                  boxShadow: [BoxShadow(color: Colors.black.withValues(alpha: _C.d ? .3 : .06), blurRadius: 12, offset: const Offset(0, 3))],
                ),
                child: Focus(
                  onKeyEvent: (n, e) {
                    // Enter 送出，Shift+Enter 換行；輸入法還在選字時不送
                    if (e is KeyDownEvent &&
                        e.logicalKey == LogicalKeyboardKey.enter &&
                        !HardwareKeyboard.instance.isShiftPressed &&
                        !input.value.composing.isValid) {
                      _submit();
                      return KeyEventResult.handled;
                    }
                    return KeyEventResult.ignored;
                  },
                  child: TextField(
                    controller: input,
                    focusNode: focus,
                    autofocus: true,
                    minLines: 1,
                    maxLines: 8,
                    style: _s(14, h: 1.4),
                    decoration: InputDecoration(
                      isCollapsed: true,
                      contentPadding: const EdgeInsets.symmetric(vertical: 10),
                      border: InputBorder.none,
                      hintText: '傳訊息給 Claude Code…',
                      hintStyle: _s(14, c: _C.faint, h: 1.4),
                    ),
                  ),
                ),
              ),
            ),
            const SizedBox(width: 10),
            GestureDetector(
              onTap: chat.busy ? () => Bridge.send({'cmd': 'stop'}) : _submit,
              child: MouseRegion(
                cursor: SystemMouseCursors.click,
                child: Container(
                  width: 44,
                  height: 44,
                  decoration: BoxDecoration(color: chat.busy ? _C.bubble : _C.blue, shape: BoxShape.circle),
                  child: Icon(chat.busy ? Icons.stop_rounded : Icons.arrow_upward, size: 22, color: chat.busy ? _C.ink : Colors.white),
                ),
              ),
            ),
          ]),
          const SizedBox(height: 8),
          Text('AI 可能會出錯，重要的內容請自己再確認。', style: _s(11, c: _C.faint)),
        ])),
      );

  @override
  void dispose() {
    chat.draft.removeListener(_fill);
    chat.toast.removeListener(_toast);
    _toastTimer?.cancel();
    scroll.dispose();
    input.dispose();
    focus.dispose();
    super.dispose();
  }
}


/// 滑鼠移上去才顯示的東西（複製、編輯按鈕）
class _Hover extends StatefulWidget {
  final Widget Function(bool hover) builder;
  const _Hover({required this.builder});
  @override
  State<_Hover> createState() => _HoverState();
}

class _HoverState extends State<_Hover> {
  bool h = false;
  @override
  Widget build(BuildContext context) => MouseRegion(
        onEnter: (_) => setState(() => h = true),
        onExit: (_) => setState(() => h = false),
        child: widget.builder(h),
      );
}

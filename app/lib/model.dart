// 所有視窗共用的資料。設定本身由 Rust 那邊檢查和存檔，這裡只改內容再整份送回去。
import 'dart:async';
import 'dart:convert';
import 'package:flutter/widgets.dart';
import 'bridge.dart';
import 'i18n.dart';

class Model extends ChangeNotifier {
  Map<String, dynamic> init = {};
  Map<String, dynamic> c = {}; // 設定
  List<dynamic> chars = []; // 人物
  Map<String, dynamic> st = {}; // 寵物目前的狀態
  bool canUndo = false;
  bool ready = false;
  Timer? _timer;

  /// 管家送來的整份資料
  void data(dynamic d, {bool force = false}) {
    if (_timer != null && !force) return; // 正在打字或拉拉條，等送出後再更新
    final before = jsonEncode(chars);
    c = Map<String, dynamic>.from(d['config']);
    chars = List.from(d['characters']);
    canUndo = d['canUndo'] == true;
    lang = d['lang'];
    if (before != jsonEncode(chars)) Bridge.forget((p) => p.startsWith('thumb/own') || p.startsWith('clip/own'));
    notifyListeners();
  }

  void status(dynamic s) {
    st = Map<String, dynamic>.from(s);
    notifyListeners();
  }

  /// 立刻存
  void save() {
    _timer?.cancel();
    _timer = null;
    Bridge.send({'cmd': 'save', 'config': c});
    notifyListeners();
  }

  /// 打字和拉拉條時不要每一下都存
  void later() {
    _timer?.cancel();
    _timer = Timer(const Duration(milliseconds: 180), save);
    notifyListeners();
  }

  void flush() {
    if (_timer != null) save();
  }

  void changed() => notifyListeners();

  // ── 方便取用 ──
  Map<String, dynamic> get prof =>
      (c['profiles'] as List).firstWhere((p) => p['name'] == c['profile'], orElse: () => c['profiles'][0]);
  List<dynamic> get states => prof['states'];
  Map<String, dynamic>? state(String k) {
    for (final s in states) {
      if (s['key'] == k) return s;
    }
    return null;
  }

  /// 狀態的名字：內建的要翻譯，自己取的不用
  String nm(String k) {
    final s = state(k);
    final n = s?['name'] as String? ?? '';
    if (n.isNotEmpty) return n;
    return tr(builtinNames[k] ?? k);
  }

  Map<String, dynamic> who(String id) =>
      Map<String, dynamic>.from(chars.firstWhere((x) => x['id'] == id, orElse: () => chars.first));
  String whoName(Map ch) => ch['builtin'] == true ? tr(ch['name']) : ch['name'];

  bool get mac => init['mac'] == true;
}

final model = Model();

const builtinNames = {'working': '工作中', 'happy': '開心', 'sleeping': '睡著', 'waiting': '等待', 'idle': '閒置'};

/// 顯示時機：代號、名稱、例子、需要 AI、可以用在好幾個狀態
const triggers = [
  ('think', 'AI 思考、產生訊息', ['你送出問題，AI 還在想', 'AI 正在打字回覆你'], true, false),
  ('tool', 'AI 使用工具', ['AI 在讀檔案、改程式', 'AI 在執行指令或上網查資料'], true, false),
  ('ask', '等你同意或回覆', ['AI 問你能不能執行指令', 'AI 有問題要你回答'], true, false),
  ('done', 'AI 剛做完', ['AI 回覆完，任務剛結束'], true, false),
  ('idle', '太久沒用 AI', ['離上次 AI 工作已經過了一段時間'], true, false),
  ('app', '開啟某個程式', ['你指定的程式開著的時候'], false, true),
  ('time', '排程', ['到了你設定的星期和時間'], false, true),
  ('away', '電腦沒人用', ['一段時間沒動滑鼠和鍵盤'], false, false),
  ('free', '平常', ['沒有符合其他情境的時候'], false, false),
];

(String, String, List<String>, bool, bool) trig(String k) => triggers.firstWhere((t) => t.$1 == k);
bool live(String k) => model.c['ai_on'] == true || !trig(k).$4;
String names(Iterable l) => l.map((k) => tr(trig(k).$2)).join(sep);

const days = ['每天', '平日', '週末'];
String hm(int m) => '${(m ~/ 60).toString().padLeft(2, '0')}:${(m % 60).toString().padLeft(2, '0')}';

/// 跨午夜的時段拆成兩天比較；這樣「星期五晚上到星期六凌晨」和「週末」也比得出來
List<(int, int)> spans(Map o) {
  final r = <(int, int)>[];
  final int dd = o['days'], from = o['from'], to = o['to'];
  for (var d = 0; d < 7; d++) {
    if (dd == 1 && d > 4 || dd == 2 && d < 5) continue;
    final s = d * 1440;
    if (from < to) {
      r.add((s + from, s + to));
    } else {
      r.add((s + from, s + 1440));
      final n = (d + 1) % 7 * 1440;
      r.add((n, n + to));
    }
  }
  return r;
}

bool clash(Map a, Map b) => spans(a).any((x) => spans(b).any((y) => x.$1 < y.$2 && y.$1 < x.$2));

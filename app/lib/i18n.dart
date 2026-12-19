// 翻譯：畫面上的原文是中文，依選擇的語言換成日文或英文。
// 字典在 assets/i18n.json：左邊中文原文，右邊［日文, 英文］。有數字或名稱的放 rules。
// 新增文字時兩種語言都要補；漏掉的會顯示中文，並記在 missing。
import 'dart:convert';
import 'package:flutter/services.dart';

String lang = 'zh';
final missing = <String>{};
Map<String, List<String>> _dict = {};
List<(RegExp, String, String)> _rules = [];
final _cjk = RegExp(r'[　-鿿＀-￯]');

Future<void> loadI18n() async {
  final j = jsonDecode(await rootBundle.loadString('assets/i18n.json'));
  _dict = {for (final e in (j['dict'] as Map).entries) e.key as String: List<String>.from(e.value)};
  _rules = [for (final r in j['rules']) (RegExp(r[0]), r[1] as String, r[2] as String)];
}

/// 翻譯一段文字。使用者取的名字不要經過這裡。
String tr(String s) {
  if (lang == 'zh') return s;
  final t = s.trim();
  if (t.isEmpty || !_cjk.hasMatch(t)) return s;
  final i = lang == 'ja' ? 0 : 1;
  String? v = _dict[t]?[i];
  if (v == null) {
    for (final (re, ja, en) in _rules) {
      final m = re.firstMatch(t);
      if (m != null) {
        v = (i == 0 ? ja : en).replaceAllMapped(RegExp(r'\$(\d)'), (x) => tr(m.group(int.parse(x[1]!)) ?? ''));
        break;
      }
    }
  }
  if (v == null && t.contains('、')) {
    final p = t.split('、').map((x) => (x, tr(x))).toList();
    if (p.every((e) => e.$1 != e.$2 || _dict.containsKey(e.$1))) {
      v = p.map((e) => e.$2).join(i == 1 ? ', ' : '、');
    }
  }
  if (v == null) {
    missing.add(t);
    return s;
  }
  return s.replaceFirst(t, v);
}

/// 清單的分隔符號與冒號
String get sep => lang == 'en' ? ', ' : '、';
String get colon => lang == 'en' ? ': ' : '：';

// 和 Rust 的管家溝通：標準輸入收、標準輸出送，一行一個 JSON。
// 管家關掉（輸入斷了）時，畫面也跟著結束，不會留下程序。
import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

typedef Handler = void Function(dynamic arg);

class Bridge {
  static final _on = <String, Handler>{};
  /// 開發用：KINTOUN_DEBUG=1 時把收到的呼叫印到 stderr
  static final _debug = Platform.environment['KINTOUN_DEBUG'] != null;
  static final _pics = <String, Future<Uint8List?>>{};
  static final _wait = <int, Completer<Uint8List?>>{};
  static int _next = 0;

  /// 管家呼叫畫面裡的函式
  static void on(String name, Handler h) => _on[name] = h;

  static void start() {
    on('asset', (a) async {
      final c = _wait.remove(a['id']);
      final f = a['file'];
      if (f is! String) return c?.complete(null);
      try {
        final file = File(f);
        final b = await file.readAsBytes();
        file.delete().ignore();
        c?.complete(b);
      } catch (_) {
        c?.complete(null);
      }
    });
    stdin.transform(utf8.decoder).transform(const LineSplitter()).listen(
      (line) {
        try {
          final m = jsonDecode(line);
          if (_debug) stderr.writeln('<- ${m['call']} ${line.length > 160 ? line.substring(0, 160) : line}');
          _on[m['call']]?.call(m['arg']);
        } catch (e, st) {
          stderr.writeln('bridge: $e\n$st');
        }
      },
      onDone: () => exit(0),
      onError: (_) => exit(0),
    );
  }

  static void send(Map<String, dynamic> m) {
    try {
      stdout.writeln(jsonEncode(m));
    } catch (_) {
      exit(0); // 管家已經關了
    }
  }

  /// 圖片：內建人物、匯入的人物、桌布。同一張只要一次。
  /// 大的（動畫原檔、桌布）不留，用完就還給系統；小圖才留著。
  static Future<Uint8List?> pic(String path) {
    Future<Uint8List?> ask() {
      final id = _next++;
      final c = _wait[id] = Completer<Uint8List?>();
      send({'cmd': 'asset', 'id': id, 'path': path});
      return c.future;
    }

    return path.startsWith('thumb/') ? _pics.putIfAbsent(path, ask) : ask();
  }

  /// 人物或桌布換了，舊的圖不要再用
  static void forget(bool Function(String path) which) => _pics.removeWhere((k, _) => which(k));
}

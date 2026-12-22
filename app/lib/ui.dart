// 共用的外觀：顏色、卡片、開關、拉條、按鈕。照原本設定視窗（macOS 26 與 Windows 11 的樣子）做的。
import 'dart:async';
import 'dart:math' as math;
import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:flutter_svg/flutter_svg.dart';
import 'bridge.dart';
import 'i18n.dart';
import 'model.dart';

/// 顏色：亮色、暗色各一組
class Pal {
  final bool dark;
  const Pal(this.dark);
  Color _(int l, int d) => Color(dark ? d : l);
  Color get pane => _(0xffffffff, 0xff1e1f22);
  Color get card => _(0xfff6f6f7, 0xff2a2b2f);
  Color get edge => _(0xffe6e6e8, 0xff38393e);
  Color get ink => _(0xff1d1d1f, 0xffececee);
  Color get dim => _(0xff6c6c72, 0xffa2a2a9);
  Color get blue => _(0xff0a7aff, 0xff2b8cff);
  Color get link => _(0xff0063d6, 0xff69aeff);
  Color get btn => _(0xffe6e6e8, 0xff3c3d43);
  Color get field => _(0xffffffff, 0xff1b1c1f);
  Color get bar => _(0xffececef, 0xff27282c);
  Color get side => _(0xfff9fafc, 0xff2c2d32);
  Color get sideEdge => _(0xffdddee2, 0xff3d3e44);
  Color get sel => _(0xffdcdde1, 0xff45464d);
  Color get ok => _(0xff1f7a3d, 0xff63cf85);
  Color get bad => _(0xffc0271f, 0xffff8d85);
  Color get warn => _(0xff9a5b00, 0xfff2b35a);
  Color get track => _(0xffdcdce0, 0xff4a4b52);
  Color get swOff => _(0xffd5d5d9, 0xff55565d);
  Color get circle => _(0xffdcdce0, 0xff3a3b41);
  Color get segOn => _(0xffffffff, 0xff64656d);
  Color get sub => _(0xfffafafb, 0xff25262a);
  Color get na => _(0xff9a9aa1, 0xff77787f);
  Color get stageA => _(0xffeef1f5, 0xff303238);
  Color get stageB => _(0xffdfe4ea, 0xff26272b);
  Color get dropEdge => _(0xffb9b9c0, 0xff5b5c64);
  Color get scroll => _(0xffc3c3c9, 0xff55565d);
}

Pal p = const Pal(false);
bool get isMac => model.mac;

/// 字型：照語言挑系統字型，漢字才不會用錯字形
List<String> get fonts => switch (lang) {
      'ja' => ['Hiragino Sans', 'Yu Gothic UI', 'Meiryo UI'],
      'en' => ['Segoe UI Variable Text', 'Segoe UI', 'PingFang TC', 'Microsoft JhengHei UI'],
      _ => ['PingFang TC', 'Microsoft JhengHei UI'],
    };
String? get baseFont => isMac ? null : (lang == 'ja' ? 'Yu Gothic UI' : 'Segoe UI Variable Text');

TextStyle get body => TextStyle(fontSize: 13, height: 1.45, color: p.ink, fontFamily: baseFont, fontFamilyFallback: fonts);
TextStyle get dimS => body.copyWith(fontSize: 12, color: p.dim);
TextStyle get boldS => body.copyWith(fontWeight: FontWeight.w600);
const mono = ['Menlo', 'Consolas', 'PingFang TC', 'Microsoft JhengHei UI'];

/// 畫面上的中文原文，會自動翻譯
Text t(String s, {TextStyle? style, TextAlign? align, int? lines}) =>
    Text(tr(s), style: style, textAlign: align, maxLines: lines, overflow: lines == null ? null : TextOverflow.ellipsis);

// ── 圖示：與原本相同的線條圖 ──
const icons = {
  'ai': '<path d="M9 15l6-6M8 11l-3 3a4 4 0 005.700 5.700l2.800-2.800M16 13l3-3a4 4 0 00-5.700-5.700l-2.800 2.800"/>',
  'who': '<circle cx="12" cy="8" r="4"/><path d="M4 21c1-4.500 4-6.500 8-6.500s7 2 8 6.500"/>',
  'look': '<rect x="3" y="4" width="18" height="13" rx="2"/><path d="M8 21h8M12 17v4"/>',
  'misc': '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
  'about': '<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8v.01"/>',
  'all': '<rect x="4" y="4" width="7" height="7" rx="1.500"/><rect x="13" y="4" width="7" height="7" rx="1.500"/><rect x="4" y="13" width="7" height="7" rx="1.500"/><rect x="13" y="13" width="7" height="7" rx="1.500"/>',
  'plus': '<path d="M12 6v12M6 12h12"/>',
  'add': '<path d="M12 5v14M5 12h14"/>',
  'working': '<rect x="5" y="5" width="14" height="10" rx="1.5"/><path d="M2.500 19h19"/>',
  'happy': '<circle cx="12" cy="12" r="9"/><path d="M8 14c1.500 3 6.500 3 8 0M9 9.500v.01M15 9.500v.01"/>',
  'sleeping': '<path d="M20 14A8.500 8.500 0 1110 4a7 7 0 0010 10z"/>',
  'waiting': '<path d="M7 3h10M7 21h10M8 3c0 5 8 6 8 9s-8 4-8 9M16 3c0 5-8 6-8 9s8 4 8 9"/>',
  'idle': '<path d="M5 9h11v6a4 4 0 01-4 4H9a4 4 0 01-4-4zM16 10h2a2.500 2.500 0 010 5h-2M8 3v2M12 3v2"/>',
  'star': '<path d="M12 4l2.300 5 5.200.6-3.900 3.600 1.100 5.300L12 15.800l-4.700 2.700 1.100-5.300L4.500 9.600 9.700 9z"/>',
  'globe': '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18"/>',
  'check': '<path d="M5 13l4 4L19 7"/>',
  'save': '<path d="M5 4h11l3 3v13H5zM8 4v5h7V4M8 20v-6h8v6"/>',
  'copy': '<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V5a1 1 0 00-1-1H5a1 1 0 00-1 1v10a1 1 0 001 1h3"/>',
  'updown': '<path d="M8 9.500l4-4 4 4M8 14.500l4 4 4-4"/>',
  'trash': '<path d="M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13"/>',
};

String _hex(Color c) => '#${(c.toARGB32() & 0xffffff).toRadixString(16).padLeft(6, '0')}';

Widget ico(String name, double size, Color color, {double width = 1.7}) => SvgPicture.string(
      '<svg viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg" fill="none" stroke="${_hex(color)}" '
      'stroke-width="$width" stroke-linecap="round" stroke-linejoin="round">${icons[name] ?? icons['star']}</svg>',
      width: size,
      height: size,
    );

// ── 版面 ──

/// 一張圓角卡片，裡面每一列之間有線
class Card2 extends StatelessWidget {
  final List<Widget> children;
  final EdgeInsets margin;
  const Card2(this.children, {super.key, this.margin = const EdgeInsets.only(bottom: 10)});
  @override
  Widget build(BuildContext context) {
    final k = children;
    return Container(
      margin: margin,
      decoration: BoxDecoration(color: p.card, border: Border.all(color: p.edge), borderRadius: BorderRadius.circular(10)),
      child: ClipRRect(
        borderRadius: BorderRadius.circular(9),
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          for (var i = 0; i < k.length; i++) ...[if (i > 0) Container(height: 1, color: p.edge), k[i]],
        ]),
      ),
    );
  }
}

/// 卡片裡的一列：左邊文字，右邊控制項
class R extends StatelessWidget {
  final List<Widget> children;
  final MainAxisAlignment main;
  final EdgeInsets pad;
  const R(this.children, {super.key, this.main = MainAxisAlignment.start, this.pad = const EdgeInsets.symmetric(horizontal: 12, vertical: 11)});
  @override
  Widget build(BuildContext context) => ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 44),
        child: Padding(
          padding: pad,
          child: Row(mainAxisAlignment: main, children: [
            for (var i = 0; i < children.length; i++) ...[if (i > 0) const SizedBox(width: 11), children[i]],
          ]),
        ),
      );
}

/// 標題＋說明
Widget gt(String title, [String? desc, Widget? extra]) => Expanded(
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        t(title, style: boldS),
        if (desc != null) t(desc, style: dimS),
        ?extra,
      ]),
    );

Widget h2(String s, {bool first = false}) =>
    Padding(padding: EdgeInsets.fromLTRB(10, first ? 0 : 10, 10, 8), child: t(s, style: body.copyWith(fontWeight: FontWeight.w700)));

Widget dimRow(String s) => Padding(padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 11), child: t(s, style: dimS));

// ── 控制項 ──

/// 點了會有反應的區塊（滑鼠移上去不變成手指，跟原生一樣）
class Tap extends StatelessWidget {
  final Widget child;
  final VoidCallback? onTap;
  const Tap({super.key, required this.child, this.onTap});
  @override
  Widget build(BuildContext context) => GestureDetector(behavior: HitTestBehavior.opaque, onTap: onTap, child: child);
}

/// 開關。macOS 是 Liquid Glass 的樣子：按住時把手變成玻璃膠囊
class Sw extends StatefulWidget {
  final bool value;
  final ValueChanged<bool>? onChanged;
  const Sw(this.value, this.onChanged, {super.key});
  @override
  State<Sw> createState() => _SwState();
}

class _SwState extends State<Sw> {
  // down：手指按著；slide：放開後玻璃還在滑，滑到才縮回白色圓鈕（照 macOS 26 錄下來的動畫做）
  bool down = false, slide = false;
  Timer? _t;

  @override
  void dispose() {
    _t?.cancel();
    super.dispose();
  }

  void _up() {
    _t?.cancel();
    setState(() {
      down = false;
      slide = isMac;
    });
    if (isMac) _t = Timer(const Duration(milliseconds: 190), () => mounted ? setState(() => slide = false) : null);
  }

  @override
  Widget build(BuildContext context) {
    final on = widget.value, off = widget.onChanged == null;
    // macOS 的尺寸和顏色是照系統 NSSwitch（small）實際畫出來的量的
    final w = isMac ? 44.0 : 38.0, h = isMac ? 20.0 : 22.0, kw = isMac ? 26.0 : 18.0;
    final glass = isMac && !off && (down || slide);
    var trackC = !isMac
        ? (on ? p.blue : p.swOff)
        : on
            ? (p.dark ? const Color(0xff087cfd) : const Color(0xff0076f8))
            : (p.dark ? const Color(0x21ffffff) : const Color(0x15000000));
    // 按著的時候底色會暗一點
    if (isMac && down && !off) trackC = Color.alphaBlend(Color(p.dark ? 0x14ffffff : 0x1c000000), trackC);
    final knobC = !isMac ? Colors.white : p.dark ? (on ? const Color(0xffe1ecfe) : const Color(0xffe2e2e2)) : Colors.white;
    // 玻璃 40×24，中心對準圓鈕中心，上下各凸出 2
    final cx = on ? w - 2 - kw / 2 : 2 + kw / 2;
    return Opacity(
      opacity: off ? .45 : 1,
      child: GestureDetector(
        onTapDown: off
            ? null
            : (_) => setState(() {
                  _t?.cancel();
                  down = true;
                  slide = false;
                }),
        onTapCancel: () => setState(() => down = false),
        onTapUp: off ? null : (_) => _up(),
        onTap: off ? null : () => widget.onChanged!(!on),
        child: SizedBox(
          width: w,
          height: h,
          child: Stack(clipBehavior: Clip.none, children: [
            AnimatedContainer(
              duration: const Duration(milliseconds: 120),
              decoration: BoxDecoration(color: trackC, borderRadius: BorderRadius.circular(99)),
            ),
            AnimatedPositioned(
              duration: Duration(milliseconds: glass ? 150 : 110),
              curve: Curves.easeOutCubic,
              left: glass ? cx - 20 : cx - kw / 2,
              top: glass ? -2 : 2,
              width: glass ? 40 : kw,
              height: glass ? h + 4 : h - 4,
              child: AnimatedContainer(
                duration: Duration(milliseconds: glass ? 100 : 90),
                decoration: BoxDecoration(
                  // 玻璃：中間透明看得到底色，外圈一道淡淡的白邊。影子會從透明的地方透出來，所以玻璃不加影子
                  color: glass ? Colors.white.withValues(alpha: on ? (p.dark ? .25 : .38) : (p.dark ? .06 : .1)) : knobC,
                  borderRadius: BorderRadius.circular(99),
                  border: glass
                      ? Border.all(color: Colors.white.withValues(alpha: p.dark ? .45 : .8), width: 2)
                      : null,
                  boxShadow: [
                    // 靜止時的淡邊用影子畫，切換成玻璃時才不會變成一圈灰
                    if (isMac && !glass && !p.dark) BoxShadow(color: Color(on ? 0x18004080 : 0x1f000000), spreadRadius: .5),
                    if (!isMac) const BoxShadow(color: Color(0x44000000), blurRadius: 2, offset: Offset(0, 1)),
                  ],
                ),
                foregroundDecoration: glass
                    ? BoxDecoration(
                        borderRadius: BorderRadius.circular(99),
                        border: Border.all(color: Color(p.dark ? 0x40ffffff : 0x3050607a), width: .6),
                      )
                    : null,
              ),
            ),
          ]),
        ),
      ),
    );
  }
}

/// 拉條。macOS 是 Liquid Glass 的樣子，Windows 是系統原生的樣子
class Slide extends StatefulWidget {
  final double value, min, max, step;
  final ValueChanged<double> onChanged;
  final ValueChanged<double>? onEnd;
  const Slide({super.key, required this.value, required this.min, required this.max, this.step = 1, required this.onChanged, this.onEnd});
  @override
  State<Slide> createState() => _SlideState();
}

class _SlideState extends State<Slide> {
  bool down = false;
  double? live;
  void _at(double x, double w) {
    final pad = isMac ? 12.0 : 8.0;
    var f = ((x - pad) / (w - pad * 2)).clamp(0.0, 1.0);
    var v = widget.min + f * (widget.max - widget.min);
    v = (v / widget.step).round() * widget.step;
    v = v.clamp(widget.min, widget.max);
    if (v != (live ?? widget.value)) {
      setState(() => live = v);
      widget.onChanged(v);
    }
  }

  void _end() {
    setState(() => down = false);
    widget.onEnd?.call(live ?? widget.value);
    live = null;
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(builder: (context, box) {
        final w = box.maxWidth;
        final v = live ?? widget.value;
        final f = ((v - widget.min) / (widget.max - widget.min)).clamp(0.0, 1.0);
        final pad = isMac ? 12.0 : 8.0;
        final x = pad + (w - pad * 2) * f;
        return Focus(
          onKeyEvent: (n, e) {
            if (e is KeyUpEvent) return KeyEventResult.ignored;
            final d = switch (e.logicalKey) {
              LogicalKeyboardKey.arrowLeft || LogicalKeyboardKey.arrowDown => -widget.step,
              LogicalKeyboardKey.arrowRight || LogicalKeyboardKey.arrowUp => widget.step,
              _ => 0.0,
            };
            if (d == 0) return KeyEventResult.ignored;
            final nv = (widget.value + d).clamp(widget.min, widget.max);
            widget.onChanged(nv);
            widget.onEnd?.call(nv);
            return KeyEventResult.handled;
          },
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onHorizontalDragStart: (e) {
              setState(() => down = true);
              _at(e.localPosition.dx, w);
            },
            onHorizontalDragUpdate: (e) => _at(e.localPosition.dx, w),
            onHorizontalDragEnd: (_) => _end(),
            onTapDown: (e) {
              setState(() => down = true);
              _at(e.localPosition.dx, w);
            },
            onTapUp: (_) => _end(),
            child: SizedBox(
              height: 26,
              child: Stack(alignment: Alignment.centerLeft, clipBehavior: Clip.none, children: isMac ? _mac(w, x) : _win(w, x)),
            ),
          ),
        );
      });

  List<Widget> _mac(double w, double x) => [
        Positioned(left: 0, right: 0, child: Container(height: 6, decoration: BoxDecoration(color: p.track, borderRadius: BorderRadius.circular(9)))),
        Positioned(
            left: 0,
            width: x,
            child: Container(
                height: 6,
                decoration: BoxDecoration(color: down ? Color.lerp(p.blue, Colors.black, .07) : p.blue, borderRadius: BorderRadius.circular(9)))),
        AnimatedPositioned(
          duration: const Duration(milliseconds: 220),
          curve: const Cubic(.3, 1.5, .5, 1),
          left: x - (down ? 13.5 : 12),
          width: down ? 27 : 24,
          height: down ? 21 : 17,
          child: Container(
            decoration: BoxDecoration(
              color: down ? Colors.white.withValues(alpha: .08) : Colors.white,
              borderRadius: BorderRadius.circular(99),
              border: down ? Border.all(color: p.blue.withValues(alpha: .7), width: 1.2) : null,
              boxShadow: down
                  ? const [BoxShadow(color: Color(0x30000000), blurRadius: 9, offset: Offset(0, 4))]
                  : const [BoxShadow(color: Color(0x3d000000), blurRadius: 4, offset: Offset(0, 1)), BoxShadow(color: Color(0x0f000000), spreadRadius: .5)],
            ),
          ),
        ),
      ];

  // 照 Windows 上 Edge 的原生拉條
  List<Widget> _win(double w, double x) => [
        Positioned(left: 0, right: 0, child: Container(height: 4, decoration: BoxDecoration(color: p.dark ? const Color(0xff9a9aa0) : const Color(0xff8a8a8f), borderRadius: BorderRadius.circular(2)))),
        Positioned(left: 0, width: x, child: Container(height: 4, decoration: BoxDecoration(color: p.blue, borderRadius: BorderRadius.circular(2)))),
        Positioned(
          left: x - 8,
          width: 16,
          height: 16,
          child: Container(decoration: BoxDecoration(color: down ? Color.lerp(p.blue, Colors.black, .15) : p.blue, shape: BoxShape.circle)),
        ),
      ];
}

enum BtnKind { plain, main, bad }

/// 按鈕：macOS 是膠囊形，Windows 是小圓角
class Btn extends StatefulWidget {
  final String label;
  final VoidCallback? onTap;
  final BtnKind kind;
  final bool raw; // 文字不翻譯
  const Btn(this.label, this.onTap, {super.key, this.kind = BtnKind.plain, this.raw = false});
  @override
  State<Btn> createState() => _BtnState();
}

class _BtnState extends State<Btn> {
  bool hover = false;
  @override
  Widget build(BuildContext context) {
    final bg = switch (widget.kind) { BtnKind.main => p.blue, BtnKind.bad => p.bad, _ => p.btn };
    final fg = switch (widget.kind) { BtnKind.main => Colors.white, BtnKind.bad => p.dark ? const Color(0xff1d1d1f) : Colors.white, _ => p.ink };
    final off = widget.onTap == null;
    return Opacity(
      opacity: off ? .45 : 1,
      child: MouseRegion(
        onEnter: (_) => setState(() => hover = true),
        onExit: (_) => setState(() => hover = false),
        child: Tap(
          onTap: widget.onTap,
          child: Container(
            height: 26,
            padding: const EdgeInsets.symmetric(horizontal: 13),
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: hover && !off ? Color.lerp(bg, Colors.black, .04) : bg,
              borderRadius: BorderRadius.circular(isMac ? 99 : 7),
            ),
            child: Text(widget.raw ? widget.label : tr(widget.label),
                maxLines: 1, style: body.copyWith(color: fg, fontWeight: FontWeight.w500)),
          ),
        ),
      ),
    );
  }
}

/// 分段按鈕
class Seg extends StatelessWidget {
  final List<String> labels;
  final int? on;
  final ValueChanged<int> pick;
  const Seg(this.labels, this.on, this.pick, {super.key});
  @override
  Widget build(BuildContext context) => Container(
        padding: const EdgeInsets.all(2),
        decoration: BoxDecoration(color: p.btn, borderRadius: BorderRadius.circular(isMac ? 99 : 8)),
        child: Row(mainAxisSize: MainAxisSize.min, children: [
          for (var i = 0; i < labels.length; i++)
            Tap(
              onTap: () => pick(i),
              child: Container(
                height: 24,
                padding: const EdgeInsets.symmetric(horizontal: 13),
                alignment: Alignment.center,
                decoration: i == on
                    ? BoxDecoration(
                        color: p.segOn,
                        borderRadius: BorderRadius.circular(isMac ? 99 : 6),
                        boxShadow: const [BoxShadow(color: Color(0x33000000), blurRadius: 2, offset: Offset(0, 1))])
                    : null,
                child: t(labels[i], style: body.copyWith(fontWeight: i == on ? FontWeight.w600 : FontWeight.w400)),
              ),
            ),
        ]),
      );
}

/// 下拉選單（跟原生一樣跳出選單）
class Pick<T> extends StatelessWidget {
  final List<(T, String, bool)> items; // 值、文字、能不能選
  final T? value;
  final ValueChanged<T> onPick;
  final String? hint;
  final double? width;
  final bool expand;
  const Pick(this.items, this.value, this.onPick, {super.key, this.hint, this.width, this.expand = false});
  @override
  Widget build(BuildContext context) {
    final cur = items.where((i) => i.$1 == value).firstOrNull;
    final label = cur?.$2 ?? hint ?? '';
    final box = Builder(
      builder: (ctx) => Tap(
        onTap: () async {
          final r = ctx.findRenderObject() as RenderBox;
          final o = r.localToGlobal(Offset.zero, ancestor: Overlay.of(ctx).context.findRenderObject());
          final v = await showMenu<T>(
            context: ctx,
            position: RelativeRect.fromLTRB(o.dx, o.dy + r.size.height + 2, o.dx + r.size.width, 0),
            color: p.dark ? const Color(0xff2d2e33) : const Color(0xfff6f6f7),
            elevation: 8,
            constraints: BoxConstraints(minWidth: r.size.width, maxHeight: 420),
            shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(isMac ? 10 : 8), side: BorderSide(color: p.edge)),
            menuPadding: const EdgeInsets.all(5),
            items: [
              for (final (v, n, ok) in items)
                PopupMenuItem<T>(
                  value: v,
                  enabled: ok,
                  height: 26,
                  padding: const EdgeInsets.symmetric(horizontal: 10),
                  child: Row(children: [
                    SizedBox(width: 18, child: v == value ? ico('check', 13, ok ? p.ink : p.dim, width: 2.2) : null),
                    Flexible(child: Text(n, overflow: TextOverflow.ellipsis, style: body.copyWith(color: ok ? p.ink : p.na))),
                  ]),
                ),
            ],
          );
          if (v != null) onPick(v);
        },
        child: Container(
          height: 27,
          width: width,
          constraints: const BoxConstraints(maxWidth: 230),
          padding: const EdgeInsets.only(left: 9, right: 6),
          decoration: BoxDecoration(color: p.field, border: Border.all(color: p.edge), borderRadius: BorderRadius.circular(7)),
          child: Row(mainAxisSize: expand ? MainAxisSize.max : MainAxisSize.min, children: [
            Flexible(fit: expand ? FlexFit.tight : FlexFit.loose, child: Text(label, overflow: TextOverflow.ellipsis, maxLines: 1, style: body)),
            const SizedBox(width: 8),
            if (isMac) ico('updown', 12, p.ink) else Icon(Icons.keyboard_arrow_down, size: 15, color: p.dim),
          ]),
        ),
      ),
    );
    return box;
  }
}

/// 單行輸入框
class Field extends StatefulWidget {
  final String value;
  final ValueChanged<String> onChanged;
  final ValueChanged<String>? onDone;
  final String? hint;
  final int max;
  final double? width;
  final bool center, autofocus, selectAll;
  const Field(this.value, this.onChanged,
      {super.key, this.onDone, this.hint, this.max = 100, this.width, this.center = false, this.autofocus = false, this.selectAll = false});
  @override
  State<Field> createState() => _FieldState();
}

class _FieldState extends State<Field> {
  late final c = TextEditingController(text: widget.value);
  final f = FocusNode();
  @override
  void initState() {
    super.initState();
    f.addListener(() {
      if (!f.hasFocus) widget.onDone?.call(c.text);
    });
    if (widget.selectAll) c.selection = TextSelection(baseOffset: 0, extentOffset: c.text.length);
  }

  @override
  void didUpdateWidget(Field old) {
    super.didUpdateWidget(old);
    if (!f.hasFocus && c.text != widget.value) c.text = widget.value;
  }

  @override
  void dispose() {
    c.dispose();
    f.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => SizedBox(
        width: widget.width,
        height: 27,
        child: TextField(
          controller: c,
          focusNode: f,
          autofocus: widget.autofocus,
          maxLength: widget.max,
          textAlign: widget.center ? TextAlign.center : TextAlign.start,
          style: body,
          cursorColor: p.blue,
          cursorWidth: 1.5,
          cursorHeight: 15,
          onChanged: widget.onChanged,
          onSubmitted: (v) => widget.onDone?.call(v),
          decoration: InputDecoration(
            counterText: '',
            isDense: true,
            hintText: widget.hint,
            hintStyle: body.copyWith(color: p.dim),
            filled: true,
            fillColor: p.field,
            contentPadding: const EdgeInsets.symmetric(horizontal: 9, vertical: 6),
            enabledBorder: OutlineInputBorder(borderRadius: BorderRadius.circular(7), borderSide: BorderSide(color: p.edge)),
            focusedBorder: OutlineInputBorder(borderRadius: BorderRadius.circular(7), borderSide: BorderSide(color: p.blue.withValues(alpha: .55), width: 3)),
          ),
        ),
      );
}

/// 圖示方塊（漸層底）
Widget icBox(String kind, Widget child) {
  final g = switch (kind) {
    'b' => [const Color(0xff5fb0f5), const Color(0xff2f82dc)],
    'o' => [const Color(0xfff5b471), const Color(0xffdd8a3c)],
    'p' => [const Color(0xffa59be8), const Color(0xff7769cf)],
    't' => [const Color(0xff7cc4ba), const Color(0xff469a8f)],
    _ => [const Color(0xff9a9aa2), const Color(0xff77777f)],
  };
  return Container(
    width: 26,
    height: 26,
    alignment: Alignment.center,
    decoration: BoxDecoration(gradient: LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter, colors: g), borderRadius: BorderRadius.circular(7)),
    child: child,
  );
}

/// 程式碼、網址：可以選取複製
Widget pre(String s, {bool raw = true}) => Container(
      width: double.infinity,
      margin: const EdgeInsets.only(top: 6),
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
      decoration: BoxDecoration(color: p.field, border: Border.all(color: p.edge), borderRadius: BorderRadius.circular(7)),
      child: SelectableText(raw ? s : tr(s), style: TextStyle(fontFamily: 'Menlo', fontFamilyFallback: mono, fontSize: 12, height: 1.55, color: p.ink)),
    );

/// 項目符號清單
Widget bullets(List<Widget> items, {EdgeInsets pad = const EdgeInsets.fromLTRB(12, 10, 12, 11)}) => Padding(
      padding: pad,
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        for (final i in items)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 1),
            child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
              SizedBox(width: 18, child: Text('•', style: body)),
              Expanded(child: i),
            ]),
          ),
      ]),
    );

/// 匯入、匯出的結果
Widget results(List lines) => Center(
      child: Padding(
        padding: const EdgeInsets.only(top: 10),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisSize: MainAxisSize.min, children: [
          for (final l in lines)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 2),
              child: Text.rich(TextSpan(children: [
                TextSpan(text: l[0] == true ? '✓  ' : '✕  ', style: TextStyle(color: l[0] == true ? p.ok : p.bad, fontWeight: FontWeight.w700)),
                TextSpan(text: tr(l[1]), style: TextStyle(color: l[0] == true ? p.ink : p.bad)),
              ]), style: body),
            ),
        ]),
      ),
    );

/// 從管家拿的圖；會動的 WebP、GIF、APNG 都會動
class Pic extends StatelessWidget {
  final String path;
  final double? width, height;
  final BoxFit fit;
  final AlignmentGeometry align;
  const Pic(this.path, {super.key, this.width, this.height, this.fit = BoxFit.contain, this.align = Alignment.center});
  @override
  Widget build(BuildContext context) => LayoutBuilder(builder: (context, box) {
        // 只解碼成畫面上需要的大小：800×800 的動畫縮成 72 點的小圖，記憶體差幾十倍
        final k = MediaQuery.devicePixelRatioOf(context) * ((model.c['scale'] as num? ?? 100) / 100);
        final w = width ?? (box.maxWidth.isFinite ? box.maxWidth : null);
        final h = height ?? (box.maxHeight.isFinite ? box.maxHeight : null);
        final side = [w, h].whereType<double>().fold<double>(0, math.max);
        final px = side > 0 ? (side * k).ceil() : null;
        return FutureBuilder<Uint8List?>(
          key: ValueKey(path),
          future: Bridge.pic(path),
          builder: (c, s) => SizedBox(
            width: width,
            height: height,
            child: s.data == null
                ? null
                : Image.memory(s.data!,
                    fit: fit,
                    alignment: align,
                    gaplessPlayback: true,
                    filterQuality: FilterQuality.medium,
                    // 桌布要填滿，用寬或高較大的那邊；人物是正方形
                    cacheWidth: fit == BoxFit.cover ? null : px,
                    cacheHeight: fit == BoxFit.cover ? px : null,
                    errorBuilder: (_, _, _) => const SizedBox()),
          ),
        );
      });
}

String thumb(String id, String k) => 'thumb/$id/$k';
String clip(String id, String k) => 'clip/$id/$k';

/// 細的捲軸，跟原本一樣
class Scroll extends StatelessWidget {
  final Widget child;
  final ScrollController controller;
  final EdgeInsets padding;
  const Scroll({super.key, required this.child, required this.controller, this.padding = EdgeInsets.zero});
  @override
  Widget build(BuildContext context) => RawScrollbar(
        controller: controller,
        thumbColor: p.scroll,
        thickness: 6,
        radius: const Radius.circular(3),
        crossAxisMargin: 2,
        child: ScrollConfiguration(
          behavior: const _NoGlow(),
          child: SingleChildScrollView(controller: controller, padding: padding, child: child),
        ),
      );
}

class _NoGlow extends ScrollBehavior {
  const _NoGlow();
  @override
  Widget buildScrollbar(BuildContext context, Widget child, ScrollableDetails details) => child;
  @override
  Set<PointerDeviceKind> get dragDevices => {PointerDeviceKind.touch, PointerDeviceKind.trackpad};
}

double clampD(double v, double a, double b) => math.max(a, math.min(b, v));

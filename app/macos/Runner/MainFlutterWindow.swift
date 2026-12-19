import Cocoa
import FlutterMacOS

/// 設定視窗：標題列藏起來，紅黃綠按鈕移進浮起的側欄裡（跟 macOS 26 的系統設定一樣）。
/// 畫面要的大小、標題、拉動都由 Dart 透過 goku/win 呼叫。
class MainFlutterWindow: NSWindow {
  private var zoom: CGFloat = 1

  override func awakeFromNib() {
    let vc = FlutterViewController()
    contentViewController = vc
    titlebarAppearsTransparent = true
    titleVisibility = .hidden
    styleMask.insert(.fullSizeContentView)
    isMovableByWindowBackground = false
    setContentSize(NSSize(width: 980, height: 700))
    orderOut(nil) // 拿到資料再顯示，避免閃一下空白

    RegisterGeneratedPlugins(registry: vc)
    let ch = FlutterMethodChannel(name: "goku/win", binaryMessenger: vc.engine.binaryMessenger)
    ch.setMethodCallHandler { [weak self] call, result in
      guard let self = self else { return result(nil) }
      let a = call.arguments as? [String: Any] ?? [:]
      func num(_ k: String) -> CGFloat { CGFloat((a[k] as? NSNumber)?.doubleValue ?? 0) }
      switch call.method {
      case "setup":
        self.title = a["title"] as? String ?? ""
        self.zoom = num("zoom")
        self.fit(num("w"), num("h"), num("minW"), num("minH"))
        self.center()
        self.front()
        self.placeLights()
      case "fit":
        self.zoom = num("zoom")
        self.fit(num("w"), num("h"), num("minW"), num("minH"))
        self.placeLights()
      case "title":
        self.title = a["title"] as? String ?? ""
      case "focus":
        self.front()
      case "drag":
        if let e = NSApp.currentEvent { self.performDrag(with: e) }
      default:
        return result(FlutterMethodNotImplemented)
      }
      result(nil)
    }
    for n in [NSWindow.didResizeNotification, NSWindow.didBecomeKeyNotification, NSWindow.didResignKeyNotification] {
      NotificationCenter.default.addObserver(forName: n, object: self, queue: .main) { [weak self] _ in self?.placeLights() }
    }
    super.awakeFromNib()
  }

  /// 不超過螢幕
  private func fit(_ w: CGFloat, _ h: CGFloat, _ minW: CGFloat, _ minH: CGFloat) {
    let room = (screen ?? NSScreen.main)?.visibleFrame.size ?? NSSize(width: 1600, height: 1000)
    contentMinSize = NSSize(width: min(minW, room.width), height: min(minH, room.height))
    setContentSize(NSSize(width: min(w, room.width * 0.9), height: min(h, room.height * 0.85)))
  }

  private func front() {
    if isMiniaturized { deminiaturize(nil) }
    NSApp.activate(ignoringOtherApps: true)
    makeKeyAndOrderFront(nil)
  }

  /// 位置量自 macOS 26 的浮起側欄；系統改大小、切換視窗時會把按鈕放回原位，所以每次都要重放
  private func placeLights() {
    let left: CGFloat = 20, top: CGFloat = 22, step: CGFloat = 23
    let kinds: [NSWindow.ButtonType] = [.closeButton, .miniaturizeButton, .zoomButton]
    for (i, k) in kinds.enumerated() {
      guard let b = standardWindowButton(k), let bar = b.superview?.superview else { return }
      var f = b.frame
      if i == 0 {
        var r = bar.frame
        r.size.height = f.size.height + top * zoom * 2
        r.origin.y = frame.size.height - r.size.height
        bar.frame = r
      }
      f.origin.x = left * zoom + step * CGFloat(i)
      f.origin.y = top * zoom
      b.setFrameOrigin(f.origin)
    }
  }
}

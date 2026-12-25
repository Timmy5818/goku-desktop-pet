import Cocoa
import FlutterMacOS

/// 設定視窗：標題列藏起來，紅黃綠按鈕移進浮起的側欄裡（跟 macOS 26 的系統設定一樣）。
/// 畫面要的大小、標題、拉動都由 Dart 透過 goku/win 呼叫。
class MainFlutterWindow: NSWindow {
  private var zoom: CGFloat = 1

  private var chat: ChatWindowParts?

  override func awakeFromNib() {
    // 聊天視窗：側欄、工具列用系統元件
    if ProcessInfo.processInfo.environment["KINTOUN_UI"] == "chat" {
      chat = ChatWindowParts(window: self)
      startWinshot()
      super.awakeFromNib()
      return
    }
    let vc = FlutterViewController()
    contentViewController = vc
    titlebarAppearsTransparent = true
    titleVisibility = .hidden
    styleMask.insert(.fullSizeContentView)
    isMovableByWindowBackground = false
    setContentSize(NSSize(width: 980, height: 700))
    orderOut(nil) // 拿到資料再顯示，避免閃一下空白

    RegisterGeneratedPlugins(registry: vc)
    vc.registrar(forPlugin: "GokuSwitch").register(NativeSwitchFactory(messenger: vc.engine.binaryMessenger), withId: "goku/switch")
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
    startWinshot()
    // 開發用：GOKU_PRESSTEST=1 時，5 秒後對畫面上第 2 個系統開關按住、拖過去拖回來再拖過去放開，順便每 40ms 存圖
    if let dir = ProcessInfo.processInfo.environment["GOKU_WINSHOT"], ProcessInfo.processInfo.environment["GOKU_PRESSTEST"] != nil {
      DispatchQueue.main.asyncAfter(deadline: .now() + 5) { [weak self] in self?.pressTest(dir) }
    }
    super.awakeFromNib()
  }

  private func startWinshot() {
    // 開發用：GOKU_WINSHOT=資料夾 時每 2 秒把整個視窗（含系統開關）存成圖
    if let dir = ProcessInfo.processInfo.environment["GOKU_WINSHOT"] {
      var n = 0
      Timer.scheduledTimer(withTimeInterval: 2, repeats: true) { [weak self] _ in
        guard let self = self, self.isVisible,
              let f = dlsym(dlopen(nil, RTLD_NOW), "CGWindowListCreateImage") else { return }
        typealias Cap = @convention(c) (CGRect, UInt32, UInt32, UInt32) -> Unmanaged<CGImage>?
        let cap = unsafeBitCast(f, to: Cap.self)
        if let img = cap(.null, 1 << 3, UInt32(self.windowNumber), 1 << 3 | 1 << 0)?.takeRetainedValue() {
          try? NSBitmapImageRep(cgImage: img).representation(using: .png, properties: [:])?
            .write(to: URL(fileURLWithPath: dir).appendingPathComponent(String(format: "w%02d.png", n)))
          n += 1
        }
      }
    }
  }

  private func pressTest(_ dir: String) {
    func all(_ v: NSView) -> [NSSwitch] { (v as? NSSwitch).map { [$0] } ?? v.subviews.flatMap(all) }
    let sws = all(contentView!.superview!).sorted { $0.convert($0.bounds, to: nil).maxY > $1.convert($1.bounds, to: nil).maxY }
    guard sws.count > 1 else { return }
    let s = sws[1]
    typealias Cap = @convention(c) (CGRect, UInt32, UInt32, UInt32) -> Unmanaged<CGImage>?
    let cap = unsafeBitCast(dlsym(dlopen(nil, RTLD_NOW), "CGWindowListCreateImage")!, to: Cap.self)
    let r = s.convert(s.bounds, to: nil)
    var n = 0
    func grab() {
      if let img = cap(.null, 1 << 3, UInt32(windowNumber), 1 << 3 | 1 << 0)?.takeRetainedValue(), let c = img.cropping(to: CGRect(x: r.minX - 20, y: frame.height - r.maxY - 12, width: r.width + 40, height: r.height + 24)) {
        try? NSBitmapImageRep(cgImage: c).representation(using: .png, properties: [:])?
          .write(to: URL(fileURLWithPath: dir).appendingPathComponent(String(format: "p%03d.png", n)))
      }
      n += 1
    }
    let on = s.state == .on
    let x0 = on ? r.maxX - 14 : r.minX + 12
    var xs: [CGFloat] = Array(repeating: x0, count: 6)
    let d: CGFloat = on ? -28 : 28
    for i in 1...10 { xs.append(x0 + d * CGFloat(i) / 10) }
    xs += Array(repeating: x0 + d, count: 5)
    for i in 1...10 { xs.append(x0 + d - d * CGFloat(i) / 10) }
    xs += Array(repeating: x0, count: 3)
    for i in 1...5 { xs.append(x0 + d * CGFloat(i) / 5) }
    xs += [-1] + Array(repeating: -2, count: 14)
    func ev(_ t: NSEvent.EventType, _ x: CGFloat) -> NSEvent {
      NSEvent.mouseEvent(with: t, location: NSPoint(x: x, y: r.midY), modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: t == .leftMouseUp ? 0 : 1)!
    }
    var i = 0
    var last = x0
    let tm = Timer(timeInterval: 0.04, repeats: true) { [weak self] t in
      grab()
      if i >= xs.count { t.invalidate(); return }
      let x = xs[i]; i += 1
      if x == -1 { self?.postEvent(ev(.leftMouseUp, last), atStart: false) } else if x >= 0 { self?.postEvent(ev(.leftMouseDragged, x), atStart: false); last = x }
    }
    RunLoop.main.add(tm, forMode: .common)
    sendEvent(ev(.leftMouseDown, x0))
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


/// 把系統真正的開關（NSSwitch）放進 Flutter 畫面裡，按住變玻璃、拖曳、果凍感都和系統一模一樣。
/// Dart 那邊用 AppKitView(viewType: "goku/switch")；每個開關有自己的 goku/switch/<id> 通道。
class NativeSwitchFactory: NSObject, FlutterPlatformViewFactory {
  private let messenger: FlutterBinaryMessenger
  init(messenger: FlutterBinaryMessenger) { self.messenger = messenger }

  func create(withViewIdentifier viewId: Int64, arguments args: Any?) -> NSView {
    NativeSwitchView(id: viewId, args: args as? [String: Any] ?? [:], messenger: messenger)
  }

  func createArgsCodec() -> (NSObjectProtocol & FlutterMessageCodec)? { FlutterStandardMessageCodec.sharedInstance() }
}

class NativeSwitchView: NSView {
  private let sw = NSSwitch()
  private let ch: FlutterMethodChannel

  init(id: Int64, args: [String: Any], messenger: FlutterBinaryMessenger) {
    ch = FlutterMethodChannel(name: "goku/switch/\(id)", binaryMessenger: messenger)
    super.init(frame: .zero)
    sw.controlSize = .small
    sw.focusRingType = .none
    sw.state = (args["on"] as? Bool ?? false) ? .on : .off
    sw.isEnabled = args["enabled"] as? Bool ?? true
    sw.target = self
    sw.action = #selector(flip)
    sw.translatesAutoresizingMaskIntoConstraints = false
    addSubview(sw)
    NSLayoutConstraint.activate([
      sw.centerXAnchor.constraint(equalTo: centerXAnchor),
      sw.centerYAnchor.constraint(equalTo: centerYAnchor),
    ])
    ch.setMethodCallHandler { [weak self] call, result in
      let a = call.arguments as? [String: Any] ?? [:]
      if call.method == "set", let self = self {
        let on: NSControl.StateValue = (a["on"] as? Bool ?? false) ? .on : .off
        if self.sw.state != on { self.sw.animator().state = on }
        self.sw.isEnabled = a["enabled"] as? Bool ?? true
      }
      result(nil)
    }
  }

  required init?(coder: NSCoder) { fatalError() }

  @objc private func flip() { ch.invokeMethod("flip", arguments: sw.state == .on) }

  deinit { ch.setMethodCallHandler(nil) }
}


// MARK: - 聊天視窗

/// 聊天視窗的系統元件：左邊側欄（搜尋＋對話清單）、上方工具列。右邊對話是 Flutter。
final class ChatWindowParts: NSObject, NSToolbarDelegate {
  private weak var window: NSWindow?
  private let side = ChatSidebar()
  private var ch: FlutterMethodChannel!

  init(window: NSWindow) {
    self.window = window
    super.init()
    let vc = FlutterViewController()
    RegisterGeneratedPlugins(registry: vc)
    ch = FlutterMethodChannel(name: "goku/chat", binaryMessenger: vc.engine.binaryMessenger)
    side.onSelect = { [weak self] i in self?.ch.invokeMethod("select", arguments: i) }
    ch.setMethodCallHandler { [weak self] call, result in
      if call.method == "sessions", let a = call.arguments as? [String: Any] {
        self?.side.set(a["items"] as? [[String: String]] ?? [], sel: a["sel"] as? Int ?? 0)
      }
      result(nil)
    }

    let split = NSSplitViewController()
    let sItem = NSSplitViewItem(sidebarWithViewController: side)
    sItem.minimumThickness = 220
    sItem.maximumThickness = 380
    sItem.canCollapse = true
    split.addSplitViewItem(sItem)
    let cItem = NSSplitViewItem(viewController: vc)
    cItem.minimumThickness = 460
    split.addSplitViewItem(cItem)

    window.contentViewController = split
    window.styleMask.insert(.fullSizeContentView)
    window.titleVisibility = .hidden
    window.title = "筋斗雲"
    window.toolbarStyle = .unified
    let tb = NSToolbar(identifier: "chat")
    tb.delegate = self
    tb.displayMode = .iconOnly
    tb.allowsUserCustomization = false
    window.toolbar = tb
    window.setContentSize(NSSize(width: 1120, height: 740))
    window.contentMinSize = NSSize(width: 760, height: 480)
    split.splitView.setPosition(270, ofDividerAt: 0)
    if ProcessInfo.processInfo.environment["GOKU_DARK"] != nil { NSApp.appearance = NSAppearance(named: .darkAqua) }
    window.center()
    NSApp.activate(ignoringOtherApps: true)
    window.makeKeyAndOrderFront(nil)
    side.focus()
  }

  @objc private func noop() {}
  @objc private func newChat() {
    side.clear()
    ch.invokeMethod("new", arguments: nil)
  }

  private enum ID {
    static let list = NSToolbarItem.Identifier("list")
    static let new = NSToolbarItem.Identifier("new")
    static let again = NSToolbarItem.Identifier("again")
    static let act = NSToolbarItem.Identifier("act")
    static let more = NSToolbarItem.Identifier("more")
  }

  func toolbarDefaultItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] {
    [.flexibleSpace, .toggleSidebar, ID.list, .sidebarTrackingSeparator, ID.new, .flexibleSpace, ID.again, ID.act, ID.more]
  }

  func toolbarAllowedItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] {
    toolbarDefaultItemIdentifiers(toolbar)
  }

  func toolbar(_ toolbar: NSToolbar, itemForItemIdentifier id: NSToolbarItem.Identifier, willBeInsertedIntoToolbar flag: Bool) -> NSToolbarItem? {
    func img(_ n: String, _ label: String) -> NSImage? { NSImage(systemSymbolName: n, accessibilityDescription: label) }
    func menu(_ titles: [String]) -> NSMenu {
      let m = NSMenu()
      for t in titles { m.addItem(t == "-" ? .separator() : NSMenuItem(title: t, action: nil, keyEquivalent: "")) }
      return m
    }
    switch id {
    case ID.list:
      let it = NSMenuToolbarItem(itemIdentifier: id)
      it.image = img("list.bullet", "清單")
      it.label = "清單"
      it.showsIndicator = false
      it.menu = menu(["依專案分組", "依日期排列", "-", "只顯示 Claude Code", "顯示全部 AI"])
      return it
    case ID.new:
      let it = NSToolbarItem(itemIdentifier: id)
      it.target = self
      it.action = #selector(newChat)
      it.image = img("plus", "新對話")
      it.label = "新對話"
      it.isBordered = true
      return it
    case ID.again:
      let it = NSToolbarItem(itemIdentifier: id)
      it.target = self
      it.action = #selector(noop)
      it.title = "重新產生"
      it.label = "重新產生"
      it.isBordered = true
      return it
    case ID.act:
      let g = NSToolbarItemGroup(itemIdentifier: id, images: [img("trash", "刪除")!, img("square.and.arrow.up", "分享")!],
                                 selectionMode: .momentary, labels: ["刪除", "分享"], target: self, action: #selector(noop))
      return g
    case ID.more:
      let it = NSMenuToolbarItem(itemIdentifier: id)
      it.image = img("ellipsis", "更多")
      it.label = "更多"
      it.showsIndicator = false
      it.menu = menu(["重新命名", "匯出成 Markdown", "-", "在 Finder 中顯示專案", "Git 面板"])
      return it
    default:
      return NSToolbarItem(itemIdentifier: id)
    }
  }
}

/// 左邊側欄：搜尋框＋依專案分組的對話清單（標題兩行、日期一行）
final class ChatSidebar: NSViewController, NSTableViewDataSource, NSTableViewDelegate {
  var onSelect: ((Int) -> Void)?
  private var items: [[String: String]] = []
  private let table = NSTableView()

  override func loadView() {
    let root = NSView()
    let search = NSSearchField()
    search.placeholderString = "搜尋對話"
    search.translatesAutoresizingMaskIntoConstraints = false
    root.addSubview(search)

    let col = NSTableColumn(identifier: .init("c"))
    table.addTableColumn(col)
    table.headerView = nil
    table.style = .sourceList
    table.rowSizeStyle = .custom
    table.intercellSpacing = NSSize(width: 0, height: 2)
    table.backgroundColor = .clear
    table.dataSource = self
    table.delegate = self
    let scroll = NSScrollView()
    scroll.documentView = table
    scroll.drawsBackground = false
    scroll.hasVerticalScroller = true
    scroll.autohidesScrollers = true
    scroll.translatesAutoresizingMaskIntoConstraints = false
    root.addSubview(scroll)
    NSLayoutConstraint.activate([
      search.topAnchor.constraint(equalTo: root.safeAreaLayoutGuide.topAnchor, constant: 6),
      search.leadingAnchor.constraint(equalTo: root.leadingAnchor, constant: 12),
      search.trailingAnchor.constraint(equalTo: root.trailingAnchor, constant: -12),
      scroll.topAnchor.constraint(equalTo: search.bottomAnchor, constant: 8),
      scroll.leadingAnchor.constraint(equalTo: root.leadingAnchor),
      scroll.trailingAnchor.constraint(equalTo: root.trailingAnchor),
      scroll.bottomAnchor.constraint(equalTo: root.bottomAnchor),
    ])
    view = root
  }

  func focus() { view.window?.makeFirstResponder(table) }

  private var quiet = false

  func set(_ items: [[String: String]], sel: Int) {
    quiet = true
    let top = table.enclosingScrollView?.contentView.bounds.origin
    self.items = items
    table.reloadData()
    if sel >= 0 { table.selectRowIndexes([sel], byExtendingSelection: false) } else { table.deselectAll(nil) }
    if let top = top { table.enclosingScrollView?.contentView.scroll(to: top) }
    quiet = false
  }

  func clear() {
    quiet = true
    table.deselectAll(nil)
    quiet = false
  }

  func numberOfRows(in tableView: NSTableView) -> Int { items.count }

  func tableView(_ tableView: NSTableView, isGroupRow row: Int) -> Bool { items[row]["group"] != nil }

  func tableView(_ tableView: NSTableView, shouldSelectRow row: Int) -> Bool { items[row]["group"] == nil }

  func tableView(_ tableView: NSTableView, heightOfRow row: Int) -> CGFloat { items[row]["group"] != nil ? 28 : 58 }

  func tableViewSelectionDidChange(_ notification: Notification) {
    if !quiet, table.selectedRow >= 0 { onSelect?(table.selectedRow) }
  }

  func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
    let it = items[row]
    if let g = it["group"] {
      let t = NSTextField(labelWithString: g)
      t.font = .systemFont(ofSize: 11, weight: .semibold)
      t.textColor = .secondaryLabelColor
      let v = NSTableCellView()
      t.translatesAutoresizingMaskIntoConstraints = false
      v.addSubview(t)
      NSLayoutConstraint.activate([
        t.leadingAnchor.constraint(equalTo: v.leadingAnchor, constant: 8),
        t.bottomAnchor.constraint(equalTo: v.bottomAnchor, constant: -4),
      ])
      return v
    }
    let v = NSTableCellView()
    let title = NSTextField(wrappingLabelWithString: it["title"] ?? "")
    title.font = .systemFont(ofSize: 13)
    title.maximumNumberOfLines = 2
    title.lineBreakMode = .byTruncatingTail
    title.cell?.truncatesLastVisibleLine = true
    let date = NSTextField(labelWithString: it["date"] ?? "")
    date.font = .systemFont(ofSize: 11)
    date.textColor = .secondaryLabelColor
    v.textField = title
    for x in [title, date] {
      x.translatesAutoresizingMaskIntoConstraints = false
      v.addSubview(x)
    }
    NSLayoutConstraint.activate([
      title.topAnchor.constraint(equalTo: v.topAnchor, constant: 6),
      title.leadingAnchor.constraint(equalTo: v.leadingAnchor, constant: 8),
      title.trailingAnchor.constraint(equalTo: v.trailingAnchor, constant: -8),
      date.topAnchor.constraint(equalTo: title.bottomAnchor, constant: 1),
      date.leadingAnchor.constraint(equalTo: title.leadingAnchor),
    ])
    return v
  }
}

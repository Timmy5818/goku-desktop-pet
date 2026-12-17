---
name: goku-pet-dev
description: 開發、修改、測試、打包或發布「悟空桌面寵物」時使用（Rust，Windows + macOS）。包含架構、不能改壞的規則、踩過的坑、換動畫與台詞的流程、發布前檢查。改任何程式、動畫、台詞、安裝檔之前先讀。
---

# 悟空桌面寵物開發指南

一個 Rust 執行檔，動畫、字型、圖示全部包在裡面。只有 `src/platform/` 分系統，其他都共用。

| 檔案 | 負責什麼 |
|---|---|
| `src/main.rs` | 事件迴圈、滑鼠、把各部分接起來、命令列參數 |
| `src/layout.rs` | 位置計算：自動置右、不超出螢幕、改大小。**純計算，有測試** |
| `src/state.rs` | 狀態規則：工作中／開心／睡著 |
| `src/clip.rs` | 解動畫、縮放、壓縮暫存、判斷滑鼠是否在身上 |
| `src/canvas.rs` | 畫人物、對話泡泡、睡覺的 Z |
| `src/lines.rs` | 台詞 |
| `src/menu.rs` | 選單內容與動作 |
| `src/settings_window.rs` | 設定、匯入、顯示時機、台詞視窗（畫面在 `ui/`） |
| `src/wallpaper.rs` | 設定視窗縮圖用的桌布與螢幕資訊 |
| `src/hooks.rs` | 修改 Claude Code 的 `settings.json` |
| `src/platform/{mac,win}.rs` | 視窗、滑鼠位置、螢幕清單。兩邊的 `Surface` 函式必須一樣 |

新功能的規劃在 `docs/PLAN.md`，動工前先看，做完要更新狀態。`ui/settings.html` 是設定視窗的外觀，資料目前是假的。

## 不能改壞的規則

1. **畫質不能變差。** 動畫一律用**無損** WebP。有損就算品質 100，顏色邊緣仍然有誤差（PSNR 約 38 dB）。`tools/make_clips.py` 會逐格核對，不要拿掉。
2. **人物不能超出螢幕。** 改大小時固定的是**腳底**；曾經固定頭頂，放大就掉到螢幕下面。
3. **自動置右對齊「身體右緣」**，不是影片方框。每支動畫左右留白不同，對齊方框人會忽左忽右。
4. **透明處和影子要能點穿**。身體的判斷是透明度 > 200（`BODY_ALPHA`）；影子最深約 158。加深影子時要一起確認。
5. **不能弄壞使用者的 `~/.claude/settings.json`。** 讀不懂就停手；只動自己的項目；寫入前備份。
6. **不要把個人資料放進來**：IP、電腦名稱、使用者路徑、信箱。這是公開的儲存庫。
7. 自動狀態只有三種：工作中、開心、睡著。「等待」「閒置」只能手動指定。

## 踩過的坑

**共通**
- 像素一律是 BGRA，而且顏色**已經乘上透明度**。縮放要在乘過之後做，不然邊緣會有黑邊。縮放後顏色不能大於透明度，否則 Windows 會出現亮點。
- 整支動畫不壓縮要一百多 MB。現在用 LZ4 壓著放，播到哪解到哪。不要改成全部攤開。
- 選單打勾項目被點時，系統會自己翻轉打勾，所以每次動作後都要 `sync_menu()`。

**Windows**
- 用 `UpdateLayeredWindow` 顯示。**不要呼叫 winit 會改視窗樣式的函式**（`set_window_level`、`set_cursor_hittest`、`set_visible`…）：winit 會整組重寫樣式，`WS_EX_LAYERED` 會不見，畫面就消失。要改就在 `win.rs` 直接呼叫系統函式。
- 座標是實際像素，縮放比例放在 `Screen::ui`；macOS 的座標是點，`ui` 固定 1、像素倍率放在 `px`。
- 寫進 Claude Code 的路徑要用 `/`，因為它用 Git Bash 執行，`\` 會被吃掉。
- 解除安裝前要先 `--remove-hooks`，不然 Claude Code 之後會一直找不到程式。

**設定視窗（wry）**
- 一定要用 `build_as_child`。`build` 會換掉 winit 的內容層，切換視窗時 winit 會當掉。
- 子視窗要擋住後面：Windows 用 `EnableWindow`，macOS 靠掛成子視窗＋網頁的 `inert`＋把焦點彈回去。關閉時**先解鎖主視窗再關子視窗**，順序反了 Windows 會把焦點交給別的程式。
- 視窗之間傳資料走 IPC（`child:` → `onChild`），內容一律先網址編碼，並通過 `safe()` 檢查才放進程式碼。
- macOS 的桌布要「拍桌布那一層」（`wallpaper.rs`）。讀檔案路徑不可靠：輪播桌布只會拿到資料夾。不需要螢幕錄製權限。
- macOS 的紅黃綠按鈕位置是自己移的，系統改大小、切換焦點時會重排，要再呼叫 `place_traffic_lights`。
- 設定畫面的圖用 `tools/make_ui_images.py` 產生的小圖，不要直接放 `assets/clips` 的無損原檔，會很卡。

**macOS**
- 系統座標往上為正，程式裡往下為正，只在 `mac.rs` 換算。
- ARM 版一定要簽章（ad-hoc 就行），沒簽會直接打不開。
- 沒有「螢幕錄製」權限就截不到桌面。檢查畫面用 `--snapshot`，不需要權限。

## 常做的事

**改台詞**：改 `src/lines.rs` → `tools/make_font.py <NotoSansJP[wght].ttf> <NotoSansTC[wght].ttf>` → `cargo test`。每句固定兩行：第一行日文、第二行中文，各用各的字型（繁中字型沒有「戦」這類日文漢字）。字型只包含用到的字，漏做這步新字會空白；測試會擋，也會擋太長的台詞。

**換動畫**：準備 800×800、透明背景、頭尾相接的 `goku-<狀態>.mov` → `tools/make_clips.py <資料夾>`（無損壓縮，一支約 5 分鐘）→ 圖示要更新就跑 `tools/make_icon.py` → `cargo test`。
速度寫在 `make_clips.py` 的 `FPS`。五支動畫要同一套衣服、腳踩同一條線（底部往上 42 px）。

**看畫面**：
```bash
cargo run --release -- --snapshot out.webp happy 17 280 說話   # 檔名 狀態 第幾格 大小 [有這個就顯示泡泡]
```

**不影響自己設定的測試**：設 `GOKU_PET_DIR=<暫存資料夾>` 再執行，設定、狀態檔、防重複開啟的鎖都會改放那裡。
測連動時用假的家目錄，不要動到真的設定：`HOME=<暫存資料夾> goku-pet --install-hooks`（移除用 `--remove-hooks`；Windows 不吃 `HOME`，請靠單元測試）。
模擬 Claude Code：`goku-pet --claude-state working`，結束用 `happy`。

**實機測試 Windows**：從 SSH 開的程式看不到桌面，要用工作排程（`schtasks /IT`）在登入中的桌面執行測試腳本，才能截圖和模擬滑鼠。測完刪掉排程與暫存檔。

## 發布

```bash
tools/setup-mac.sh      # 第一次才要；不要改用 brew 裝，Intel Mac 會從頭編譯還會換掉系統的 python3
cargo test && cargo clippy -- -D warnings
tools/package.sh        # dist/ 產出 Intel、Apple 晶片、Windows 安裝檔與免安裝版
gh release create v<版本> dist/GokuPet-<版本>-* dist/SHA256SUMS.txt
```

發布前確認：
- [ ] `Cargo.toml` 版本改了，README 的下載檔名也對
- [ ] `cargo test`、`cargo clippy` 都過
- [ ] **Windows 和 macOS 都真的打開看過**，不是只有編譯成功
- [ ] 五種狀態、四種大小、自動置右、拖曳、右鍵選單
- [ ] Windows：安裝 → 開啟 → 解除安裝，沒有留下開機啟動和 Claude Code 通知
- [ ] `strings` 檢查執行檔，沒有自己的使用者路徑
- [ ] git 提交的作者信箱是 GitHub 的 noreply

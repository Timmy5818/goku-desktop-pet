<div align="center">

<img src="assets/icon.png" width="128" alt="筋斗雲">

# 筋斗雲

**住在你桌面右下角的小夥伴。你的 AI 在工作時，他也跟著打電腦；做完了，他會跳起來慶祝。**

[![Release](https://img.shields.io/github/v/release/Timmy5818/kintoun?label=下載)](https://github.com/Timmy5818/kintoun/releases/latest)
![平台](https://img.shields.io/badge/平台-Windows%20x64%20%7C%20macOS%20Intel%20%7C%20macOS%20Apple%20晶片-blue)
![Rust](https://img.shields.io/badge/Rust-2024-orange)
![Flutter](https://img.shields.io/badge/設定視窗-Flutter-02569B)

<img src="packs/goku/preview/working.webp" width="260" alt="工作中"> <img src="packs/goku/preview/happy.webp" width="260" alt="開心"> <img src="packs/goku/preview/sleeping.webp" width="260" alt="睡著">

*A tiny, native desktop pet for Windows and macOS that reacts to Claude Code, Codex, GitHub Copilot and Google Antigravity. Written in Rust. Available in English, 日本語 and 繁體中文.*

</div>

## 特色

- 🖥️ **Windows 和 macOS 都能用**，同一套 Rust 程式，不需要另外安裝任何東西
- 🪶 **很省資源**：沒有內嵌瀏覽器，實測數字見[下面](#資源用量)
- 🤖 **跟著 AI 換動作**：支援 Claude Code、Codex、GitHub Copilot、Google Antigravity，也能接自己的 AI API
- 🧩 **可以換成自己的角色**：匯入動態 WebP、APNG、GIF，自己決定什麼時候出現
- ⏰ **不用 AI 也能玩**：照排程、開啟某個程式、電腦沒人用時換動作
- 💬 **點一下會說話**，台詞、字型、顏色都能改，日文可以標假名
- 🌏 **三種介面語言**：繁體中文、日本語、English
- 👆 **不擋路**：只有點在人物身上才算點到，透明的地方會直接點到後面的視窗
- 🎞️ **畫質無損**：動畫每一格都跟原始影片完全相同

## 下載與安裝

目前最新版：**2.0.0**。點檔名就能下載，其他版本在 [Releases](https://github.com/Timmy5818/kintoun/releases)。

| 你的電腦 | 檔案 |
|---|---|
| Windows 10／11（64 位元） | **[Kintoun-2.0.0-Windows-x64-Setup.exe](https://github.com/Timmy5818/kintoun/releases/download/v2.0.0/Kintoun-2.0.0-Windows-x64-Setup.exe)**（安裝檔） |
| Windows，不想安裝 | **[Kintoun-2.0.0-Windows-x64-Portable.zip](https://github.com/Timmy5818/kintoun/releases/download/v2.0.0/Kintoun-2.0.0-Windows-x64-Portable.zip)**（解壓縮就能用，資料夾裡的檔案要放在一起） |
| Mac，Apple 晶片（M1 之後） | **[Kintoun-2.0.0-macOS-AppleSilicon.dmg](https://github.com/Timmy5818/kintoun/releases/download/v2.0.0/Kintoun-2.0.0-macOS-AppleSilicon.dmg)** |
| Mac，Intel | **[Kintoun-2.0.0-macOS-Intel.dmg](https://github.com/Timmy5818/kintoun/releases/download/v2.0.0/Kintoun-2.0.0-macOS-Intel.dmg)** |

> Mac 不確定是哪一種？左上角蘋果選單 → 關於這台 Mac，看「晶片」或「處理器」。需要 macOS 11 以上。

程式沒有購買付費的開發者簽章，所以**第一次打開時系統會警告**：

<details>
<summary><b>Windows：「Windows 已保護您的電腦」</b></summary>

按「**其他資訊**」→「**仍要執行**」。安裝不需要系統管理員權限。
</details>

<details>
<summary><b>macOS：「無法打開」或「無法驗證開發者」</b></summary>

1. 打開 dmg，把「筋斗雲」拖進「應用程式」
2. 打開一次，看到警告後按「完成」
3. 到「系統設定 → 隱私權與安全性」，往下找到這個程式，按「**強制打開**」

或是在終端機輸入：

```bash
xattr -dr com.apple.quarantine "/Applications/筋斗雲.app"
```
</details>

想確認下載的檔案是完整的，可以比對 Release 裡的 `SHA256SUMS.txt`（由雲端打包時產生）。

要進一步確認「這個檔案真的是這份原始碼在 GitHub 上編出來的、中途沒有被換掉」，
裝了 [GitHub CLI](https://cli.github.com) 之後執行：

```bash
gh attestation verify Kintoun-2.0.0-Windows-x64-Setup.exe --repo Timmy5818/kintoun
```

雜湊檔和安裝檔放在同一個地方，所以雜湊只擋得住「下載壞掉」；上面這個指令
核對的是 GitHub 簽發的建置來源證明，才擋得住「被人換掉」。2.0.0 以前的版本沒有這個證明（而且舊版叫 GokuPet，已經下架）。

## 使用方式

| 動作 | 效果 |
|---|---|
| 左鍵點人物 | 說一句話；睡著時會先醒來 |
| 按住拖曳 | 移動位置（勾了「自動置右」時，放開會靠回右邊） |
| 右鍵點人物，或點系統圖示 | 打開選單 |

<img src="docs/windows-menu.png" width="420" alt="Windows 上的右鍵選單">

其他設定都在選單的「**設定…**」裡。程式已經在執行時再打開一次，也會開啟設定。

## 設定

| 一般 | 人物與狀態 |
|:---:|:---:|
| <img src="docs/settings-general.png" width="400" alt="一般設定"> | <img src="docs/settings-characters.png" width="400" alt="人物與狀態"> |
| 開機啟動、介面縮放（75～200%）、語言、備份 | 設定檔、每個狀態用哪個角色、整套匯入匯出 |
| **外觀與位置** | **AI 連動** |
| <img src="docs/settings-position.png" width="400" alt="外觀與位置"> | <img src="docs/settings-ai.png" width="400" alt="AI 連動"> |
| 直接拖曳縮圖上的人物；大小、透明度、層級、鎖定 | 總開關、要連動哪些工具 |
| **顯示時機** | **台詞** |
| <img src="docs/settings-when.png" width="400" alt="顯示時機"> | <img src="docs/settings-lines.png" width="400" alt="編輯台詞"> |
| 排程、開啟程式、電腦沒人用、AI 的各種動作 | Markdown、假名、字型、大小、顏色 |

macOS 上的開關直接用系統的開關，按住、拖曳的手感和系統設定一樣。Windows 上是同樣的版面，開關和拉條是 Windows 的樣子：

<img src="docs/windows-settings.png" width="640" alt="Windows 上的設定視窗">

### 預設角色

預設附的角色是**悟空**（`packs/goku/`）。程式本身不綁定任何角色，
在「設定 → 人物與狀態」可以整套換掉，見[換成自己的角色](#換成自己的角色)。

### 五種動作

| 工作中 | 開心 | 睡著 | 等待 | 閒置 |
|:---:|:---:|:---:|:---:|:---:|
| <img src="packs/goku/preview/working.webp" width="150"> | <img src="packs/goku/preview/happy.webp" width="150"> | <img src="packs/goku/preview/sleeping.webp" width="150"> | <img src="packs/goku/preview/waiting.webp" width="150"> | <img src="packs/goku/preview/idle.webp" width="150"> |
| AI 正在跑 | 平常、剛做完 | 30 分鐘沒用 AI，或 15 分鐘沒動電腦 | AI 等你回覆 | 手動指定 |

這是預設值，全部可以在「顯示時機」修改，也能新增自己的狀態。

## 連動 AI 工具

在「設定 → AI 連動」打開要用的工具，再重新打開那個工具就會生效。

| 工具 | 通知寫在哪裡 | 注意 |
|---|---|---|
| Claude Code | `~/.claude/settings.json` | |
| Codex | `~/.codex/hooks.json` | 第一次要在 Codex 輸入 `/hooks` 按信任 |
| GitHub Copilot | `~/.copilot/hooks/kintoun.json` | 支援 Copilot CLI |
| Google Antigravity | `~/.gemini/config/hooks.json` | App、IDE、指令版共用；沒有「等你回覆」的通知 |

- 只會記下「思考中」「做完」這類一個單字，**不會讀取你的對話內容**
- 原本的設定都保留，修改前會備份；格式看不懂時完全不動
- 關掉就會移除。**刪除 macOS 版之前請先關掉 AI 連動**；Windows 解除安裝時會自動移除

### 其他 AI 或自己的 API

「自訂連動」有兩種方式：

- **AI API 轉接**：把聊天軟體的 API 網址改成畫面上給的 `http://127.0.0.1:47821/…`，筋斗雲就知道 AI 正在回覆。只在你的電腦裡轉送，不記錄內容和金鑰，也只接受本機連線。
- **執行指令**：任何程式在開始和結束時各執行一行。

## 換成自己的角色

「設定 → 人物與狀態」可以換掉單一狀態，或用一個資料夾／ZIP 匯入整套。

| 項目 | 可以接受 | 建議 |
|---|---|---|
| 格式 | 動態 WebP、APNG、GIF、靜態 PNG | 動態 WebP |
| 背景 | 必須透明 | 透明 |
| 尺寸 | 正方形，256～1024 | 800×800 |
| 長度 | 1～8 秒，最多 120 格，每秒 8～30 格 | 3～4 秒，每秒 12～16 格 |
| 檔案大小 | 30 MB 以內 | 約 10 MB |

不符合會擋下來並說明怎麼改。匯入視窗裡有 AI 產生動畫的步驟、提示詞和範例檔。

## 實際畫面

| Windows 11 | macOS |
|:---:|:---:|
| <img src="docs/windows-working.png" width="300" alt="Windows 上工作中"> | <img src="docs/macos-happy.png" width="300" alt="macOS 上開心"> |

## 資源用量

| | CPU（單一核心） | 記憶體 |
|---|---|---|
| Windows 11 | 約 0.5～1.2% | 私有 5～10 MB |
| macOS（Intel） | 約 2～6% | 15～30 MB |

大小 200～360、畫面縮放 100% 時的實測。人物越大、螢幕縮放越高，用量會多一些。

**設定視窗打開時**另外會用到：

| | 剛打開 | 每一頁都看過、匯入過檔案 |
|---|---|---|
| Windows 11 | 約 130 MB | 約 170 MB |
| macOS（Intel） | 約 50 MB | 約 100～130 MB |

設定視窗是獨立的程式，關掉就全部歸還。1.1.0 以前用系統的網頁元件，Windows 上要約 300 MB。

省資源的方法：動畫先縮成要顯示的大小，壓縮後放在記憶體，播到哪一格才解開哪一格；視窗完全被蓋住時（macOS）不重畫。

## 自己編譯

需要 [Rust](https://rustup.rs) 1.92 以上；設定視窗另外需要 [Flutter](https://docs.flutter.dev/get-started/install) 3.50：

```bash
git clone https://github.com/Timmy5818/kintoun.git
cd kintoun
(cd app && flutter build macos --release)   # Windows 改成 flutter build windows --release
cargo run --release
```

正式的安裝檔由 GitHub 雲端打包（`.github/workflows/build.yml`）。在 Mac 上自己做 dmg：`tools/setup-mac.sh`（第一次）→ `tools/package.sh`。

<details>
<summary><b>程式架構</b></summary>

```
src/main.rs             本體：事件迴圈，把各部分接起來
src/engine.rs           現在該顯示哪個狀態（純規則）
src/sessions.rs         各個 AI 正在做什麼
src/hooks.rs            在 AI 工具裡加上、移除通知
src/relay.rs            AI API 轉接
src/config.rs           設定檔與檢查
src/library.rs          人物、整套匯入匯出、備份
src/anim.rs  clip.rs    解開動畫、檢查規格、播放
src/text.rs  canvas.rs  台詞排版、畫人物和泡泡
src/layout.rs           位置計算（自動置右、不超出螢幕）
src/settings_window.rs  設定視窗的資料與檢查（獨立程序）
app/                    設定視窗的畫面（Flutter）
src/platform/           Windows 與 macOS 各自的部分
assets/  tools/         動畫與圖示；做素材、打包
```

除了 `src/platform/` 和 `app/` 裡的視窗設定，兩個平台共用同一份程式。
要修改的話，請先看 [開發指南](.claude/skills/kintoun-dev/SKILL.md)，用 Claude Code 開發時會自動讀取。
</details>

## 常見問題

**人物不見了？** 系統圖示 → 回到右下角。還是看不到，把「顯示層級」改成「最上層」。

**設定存在哪裡？** Windows：`%APPDATA%\Kintoun`；macOS：`~/Library/Application Support/Kintoun`。

**怎麼移除？** Windows：設定 → 應用程式 → 解除安裝。macOS：先在設定裡關掉「使用 AI 連動」和「開機自動啟動」，再把程式丟到垃圾桶。

## 聲明

這是**非官方、非營利的粉絲作品**，與鳥山明、Bird Studio、集英社、東映動畫沒有任何關係，也沒有經過授權。《七龍珠》與孫悟空的權利屬於原權利人；角色動畫由 AI 產生。素材集中在 `packs/goku/`，與程式本身分開。請勿用於商業用途。權利人若有疑慮，請開 [Issue](https://github.com/Timmy5818/kintoun/issues)，會盡快處理。

本專案也與 Anthropic、OpenAI、GitHub、Google 無關，各工具的名稱與標誌屬於各公司。

## 授權

程式碼（`src/`、`app/`、`tools/`、`packaging/`）採用 **MIT**：[LICENSE](LICENSE)。

`assets/` 裡的角色動畫與圖示**不在 MIT 範圍內，保留一切權利**，詳見 [NOTICE.md](NOTICE.md)。

使用的開源軟體與授權：[docs/THIRD_PARTY.md](docs/THIRD_PARTY.md)。接下來的計畫：[docs/PLAN.md](docs/PLAN.md)。

<div align="center">

<img src="assets/icon.png" width="128" alt="悟空桌面寵物">

# 悟空桌面寵物

**住在你桌面右下角的小悟空。你用 Claude Code 工作時，他也跟著打電腦；做完了，他會跳起來慶祝。**

[![Release](https://img.shields.io/github/v/release/Timmy5818/goku-desktop-pet?label=下載)](https://github.com/Timmy5818/goku-desktop-pet/releases/latest)
![平台](https://img.shields.io/badge/平台-Windows%20x64%20%7C%20macOS%20Intel%20%7C%20macOS%20Apple%20晶片-blue)
![Rust](https://img.shields.io/badge/Rust-2024-orange)

<img src="docs/working.webp" width="260" alt="工作中的悟空"> <img src="docs/happy.webp" width="260" alt="開心的悟空"> <img src="docs/sleeping.webp" width="260" alt="睡著的悟空">

*A tiny, native desktop pet for Windows and macOS that reacts to Claude Code. Written in Rust. UI is in Traditional Chinese.*

</div>

## 特色

- 🖥️ **Windows 和 macOS 都能用**，同一套 Rust 程式，不需要另外安裝任何東西
- 🪶 **很省資源**：沒有內嵌瀏覽器，實測數字見[下面](#資源用量)
- 🤖 **跟著 Claude Code 換動作**：工作中、完成、睡著
- 💬 **點一下會說話**，日文附假名，加上中文翻譯
- 👆 **不擋路**：只有點在悟空身上才算點到，透明的地方會直接點到後面的視窗
- 🎞️ **畫質無損**：動畫每一格都跟原始影片完全相同

## 下載與安裝

到 **[Releases](https://github.com/Timmy5818/goku-desktop-pet/releases/latest)** 下載：

| 你的電腦 | 檔案 |
|---|---|
| Windows 10／11（64 位元） | `GokuPet-1.0.0-Windows-x64-Setup.exe`（安裝檔） |
| Windows，不想安裝 | `GokuPet-1.0.0-Windows-x64-Portable.zip`（解壓縮就能用） |
| Mac，Apple 晶片（M1 之後） | `GokuPet-1.0.0-macOS-AppleSilicon.dmg` |
| Mac，Intel | `GokuPet-1.0.0-macOS-Intel.dmg` |

> Mac 不確定是哪一種？左上角蘋果選單 → 關於這台 Mac，看「晶片」或「處理器」。需要 macOS 11 以上。

程式沒有購買付費的開發者簽章，所以**第一次打開時系統會警告**：

<details>
<summary><b>Windows：「Windows 已保護您的電腦」</b></summary>

按「**其他資訊**」→「**仍要執行**」。安裝不需要系統管理員權限。
</details>

<details>
<summary><b>macOS：「無法打開」或「無法驗證開發者」</b></summary>

1. 打開 dmg，把「悟空桌面寵物」拖進「應用程式」
2. 打開一次，看到警告後按「完成」
3. 到「系統設定 → 隱私權與安全性」，往下找到這個程式，按「**強制打開**」

或是在終端機輸入：

```bash
xattr -dr com.apple.quarantine "/Applications/悟空桌面寵物.app"
```
</details>

想確認檔案沒有被改過，可以比對 Release 裡的 `SHA256SUMS.txt`。

## 使用方式

| 動作 | 效果 |
|---|---|
| 左鍵點悟空 | 說一句話；睡著時會先醒來 |
| 按住拖曳 | 移動位置（勾了「自動置右」時，放開會靠回右邊） |
| 右鍵點悟空，或點系統圖示 | 打開選單 |

<img src="docs/windows-menu.png" width="420" alt="Windows 上的右鍵選單">

| 選單 | 說明 |
|---|---|
| 顯示層級 | 最上層／一般視窗／貼在桌面上 |
| 大小 | 140／200／280／360 |
| 自動置右 | 不管換什麼動作，身體右邊都對齊同一條線 |
| 回到右下角 | 找不到悟空時按這個 |
| 手動指定狀態 | 固定播某一個動作，選「自動」恢復 |
| 開機自動啟動 | 登入後自動出現 |

### 五種動作

| 工作中 | 開心 | 睡著 | 等待 | 閒置 |
|:---:|:---:|:---:|:---:|:---:|
| <img src="docs/working.webp" width="150"> | <img src="docs/happy.webp" width="150"> | <img src="docs/sleeping.webp" width="150"> | <img src="docs/waiting.webp" width="150"> | <img src="docs/idle.webp" width="150"> |
| Claude Code 正在跑 | 平常、剛做完 | 30 分鐘沒工作 | 手動指定 | 手動指定 |

## 連動 Claude Code

在選單勾選「**連動 Claude Code（安裝通知）**」，重開 Claude Code 就會生效。

它會在 `~/.claude/settings.json` 加上五個 [hooks](https://code.claude.com/docs/en/hooks)，在工作開始和結束時告訴悟空：

- 只會寫下「工作中」這類一個單字，**不會讀取你的對話，也不會連上網路**
- 原本的設定都會保留，修改前會備份成 `settings.json.goku-pet-backup`
- 取消勾選就會移除。**刪除 macOS 版之前請先取消勾選**；Windows 解除安裝時會自動移除
- 換了程式位置（例如從下載資料夾搬到應用程式），請取消再重新勾選

沒有用 Claude Code 也可以玩，悟空會自己開心、自己睡著。

## 實際畫面

| Windows 11 | macOS |
|:---:|:---:|
| <img src="docs/windows-working.png" width="300" alt="Windows 上工作中的悟空"> | <img src="docs/macos-happy.png" width="300" alt="macOS 上開心的悟空"> |

## 資源用量

| | CPU（單一核心） | 記憶體 |
|---|---|---|
| Windows 11 | 約 0～1.2% | 私有 4～12 MB（含共用 24～39 MB） |
| macOS（Intel） | 約 2～4% | 15～32 MB |

大小 140～360、畫面縮放 100% 時的實測。人物越大、螢幕縮放越高，用量會多一些。

省資源的方法：動畫先縮成要顯示的大小，壓縮後放在記憶體，播到哪一格才解開哪一格；視窗完全被蓋住時（macOS）不重畫。

## 自己編譯

需要 [Rust](https://rustup.rs) 1.89 以上：

```bash
git clone https://github.com/Timmy5818/goku-desktop-pet.git
cd goku-desktop-pet
cargo run --release
```

在 Mac 上一次做出所有平台的安裝檔：

```bash
tools/setup-mac.sh   # 第一次才需要，工具都放在專案的 .tools/
tools/package.sh     # 產出在 dist/
```

<details>
<summary><b>程式架構</b></summary>

```
src/main.rs        事件迴圈，把各部分接起來
src/layout.rs      位置計算（自動置右、不超出螢幕）
src/state.rs       狀態規則
src/clip.rs        動畫解碼與暫存
src/canvas.rs      畫人物、對話泡泡
src/menu.rs        選單
src/hooks.rs       Claude Code 連動
src/platform/      Windows 與 macOS 各自的視窗處理
assets/            動畫、字型、圖示（都會包進程式裡）
tools/             做素材、打包
```

除了 `src/platform/`，兩個平台共用同一份程式。
要修改的話，請先看 [開發指南](.claude/skills/goku-pet-dev/SKILL.md)，用 Claude Code 開發時會自動讀取。
</details>

## 常見問題

**悟空不見了？** 系統圖示 → 回到右下角。還是看不到，把「顯示層級」改成「最上層」。

**設定存在哪裡？** Windows：`%APPDATA%\GokuPet`；macOS：`~/Library/Application Support/GokuPet`。

**怎麼移除？** Windows：設定 → 應用程式 → 解除安裝。macOS：先取消勾選「連動 Claude Code」和「開機自動啟動」，再把程式丟到垃圾桶。

## 聲明

這是**非官方、非營利的粉絲作品**，與鳥山明、Bird Studio、集英社、東映動畫沒有任何關係，也沒有經過授權。《七龍珠》與孫悟空的權利屬於原權利人；角色動畫由 AI 產生。請勿用於商業用途。權利人若有疑慮，請開 [Issue](https://github.com/Timmy5818/goku-desktop-pet/issues)，會盡快處理。

本專案也與 Anthropic 無關。對話泡泡的字型是 [Noto Sans](https://fonts.google.com/noto)，採用 [SIL Open Font License](assets/font/OFL.txt)。

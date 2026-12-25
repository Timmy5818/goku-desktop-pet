# 開發規劃

做之前先看這份，做完一項就更新。最後更新：2026-12-25（第二階段範圍定案）。

| 階段 | 內容 | 狀態 |
|---|---|---|
| 1 | 設定視窗、AI 連動、人物與匯入、備份、三種語言 | ✅ 1.1.0 |
| 1.5 | 設定視窗改用 Flutter（Windows 記憶體約 300 → 130～170 MB，不再需要 WebView2） | ✅ 1.2.0 |
| 2-1 | 點人物出現的聊天泡泡 | ⬜（和 2-2 一起做、一起發布） |
| 2-2 | 完整聊天視窗＋Git 面板 | ⬜ |

**共同原則**

- 選單只多一個「設定…」，其他項目不增加。
- 沒開設定或聊天視窗時，資源用量要維持現在的水準（CPU 約 1～4%、記憶體約 4～32 MB）。
- 畫質不能變差，內建動畫維持無損。
- Windows 和 macOS 同時支援，兩邊都要實測過才發布。

---

## 第一階段：設定視窗

### 做法

設定畫面用 **Flutter** 畫（`app/`），資料、檢查、存檔、匯入匯出都在 Rust（`src/settings_window.rs`）。1.1.0 原本用系統的網頁元件（WebKit／WebView2），Windows 上要約 300 MB，1.2.0 改寫後約 130～170 MB，也不再需要 WebView2。

- 視窗**關掉就整個釋放**，平常不佔記憶體。
- 畫面只讀包在程式裡的檔案，不連外部網站。
- 外觀和 1.1.0 一樣（`docs/settings-*.png`）；改畫面後用自動截圖逐頁比對。
- 第二階段的聊天視窗也用 Flutter：長文、Markdown、選取複製都做得到，風格和設定視窗一致。

## 第二階段：聊天

### 範圍（2026-12-25 使用者定案）

- **2-1 泡泡和 2-2 聊天視窗一起做**，共用同一套「跟 AI 對話」的底層；泡泡可一鍵展開成完整視窗。
- **全部做完才發布**（不分版陸續發）。
- **功能以 Claude 桌面版為主**；claudecodeui 只當補充參考。
- **畫面跟設定視窗同一套**：macOS 盡量用系統原生元件；Windows 自己畫。
- **版面參考 macOS／iPadOS 27 的 Image Playground**（使用者 2026-12-25 給的 Apple 官方截圖，圖片有版權，不放進儲存庫）：
  - 左邊側欄：每列「兩行標題（超過用…）＋日期（今天／星期幾）」，**不放縮圖**（使用者 2026-12-25 指定），列之間細分隔線，選中的整列藍底圓角；側欄從視窗頂端延伸到底。
  - 側欄上方工具列：清單選單、收合側欄、＋新對話，都是圓形玻璃按鈕。
  - 右邊工具列（靠右）：膠囊文字按鈕（例如「重新產生」）、刪除＋分享合在一個膠囊、⋯ 更多。
  - 右邊內容置中、寬度有上限；最上面是可編輯的標題（旁邊小鉛筆）。
  - 最下面是膠囊形輸入框＋右邊一顆圓形按鈕，底下一行很小的灰色提醒文字。
  - 深色模式為主，也要支援淺色。

### 共用設定（設定視窗的「聊天」分頁）

- 聊天功能開關，預設關閉。
- 選擇用哪個 AI（第一版全部都要）：
  - Claude Code、Codex、GitHub Copilot、Google Antigravity（本機已裝好、登入好的指令版工具）
  - **自訂：SSH 遠端工具**：用 SSH 連到 VPS 等遠端主機，直接跑那台上已裝好的 Claude Code 等工具，改的是遠端的檔案，使用者不用自己登入
  - **自訂：AI 服務網址**：OpenAI 相容等 API，填網址和金鑰
- 每次開新 Session，或接續預設 Session。
- **權限確認可在設定裡切換**：預設每次都跳確認（可按「這次對話都允許」）；也可改成照 AI 工具自己的權限設定。
- 背景圖、透明度、位置、聊天泡泡樣式、字型與字級。

### 2-1 人物聊天泡泡

開啟聊天後，點悟空會出現輸入泡泡，直接打字，回覆也顯示在泡泡裡。沒開啟時，點一下維持現在的說話功能。

### 2-2 聊天視窗（第一版全部要有）

- 左邊對話清單：搜尋、改名、刪除、依專案分組、接續舊對話。
- 右邊對話：逐字顯示、Markdown、程式碼上色、工具執行過程、停止產生。
- 輸入區：上傳圖片和檔案、拖放、貼上。
- 斜線指令（例如切換模型）、權限模式切換、AI 要求同意時的確認畫面。
- **Git 面板**：看改了什麼、提交、切分支。
- 不做：內建終端機、檔案瀏覽編輯、MCP 伺服器管理、TaskMaster。

> **授權注意**：claudecodeui 是 **AGPL-3.0**。只能參考功能和操作方式，**不能複製它的程式碼、樣式檔或圖片**，否則整個專案都要改用 AGPL。

### 技術方向（2026-12-25 查過官方文件）

Rust 端寫三種接法，各家輸出先轉成同一種內部格式，畫面只認這一種：

| AI | 接法 | 對話清單 | 權限詢問 |
|---|---|---|---|
| Claude Code | `claude -p --output-format stream-json --input-format stream-json --verbose --include-partial-messages` | `--resume <id>`；清單讀 `~/.claude/projects/…/*.jsonl`（官方說格式會變，解析要寬鬆） | `--permission-prompt-tool`（由本程式提供的 MCP 工具回答） |
| Codex | `codex app-server`（JSON-RPC，官方 VS Code 擴充也用這個） | `thread/list`、`thread/resume` | 伺服器送 `requestApproval` 過來，回 accept／acceptForSession／decline |
| Copilot | `copilot --acp --stdio`（ACP，預覽版） | `--resume`；`~/.copilot/session-state/` | ACP `session/request_permission` |
| Antigravity | `agy acp`（ACP） | `--conversation <id>` | ACP `session/request_permission` |
| SSH 遠端 | 用 `ssh` 在遠端跑上面同樣的指令，走同一套解析 | 同上 | 同上 |
| 自訂網址 | OpenAI 相容 API，金鑰放鑰匙圈／認證管理員 | 本程式自己存 | 無工具，不需要 |

**服務條款（重要）**

- **Claude**：只能啟動使用者自己登入、**未修改的 `claude` 指令**，本程式**不碰登入資料**。**不要用 Agent SDK 或 claude-agent-acp**，官方寫明用 Agent SDK 做產品要改用 API 金鑰。
- **Antigravity**：條款明文允許用第三方介面（ACP）或無介面模式包住未修改的 agy；禁止直接拿它的登入資料、當模型代理。
- **Codex**：官方允許開源、本機執行的程式透過 app-server 使用 ChatGPT 方案；要用自己的程式名稱，不能冒充 OpenAI。
- **Copilot**：官方自己提供 ACP 伺服器，沒有禁止條款。
- 一律不預設略過權限確認（不帶 `--dangerously-skip-permissions`、`bypassPermissions`、`/yolo` 這類參數）。

---

## 待決定

- [ ] Codex、Copilot 要在有安裝的電腦上實測（Claude Code、Antigravity 已實測）
- [ ] Apple 晶片的 Mac 實測
- [ ] 專案要用什麼授權（目前沒有，別人不能合法修改）
- [ ] 正式名稱和 logo

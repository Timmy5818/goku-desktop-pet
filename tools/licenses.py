#!/usr/bin/env python3
"""列出程式用到的開源套件與授權 → docs/THIRD_PARTY.md。要先裝好 Rust。"""
import json, subprocess
from pathlib import Path
R = Path(__file__).resolve().parent.parent
seen = {}
for t in ("x86_64-apple-darwin", "aarch64-apple-darwin", "x86_64-pc-windows-gnu"):
    m = json.loads(subprocess.run(["cargo", "metadata", "--format-version=1", "--locked", "--filter-platform", t], cwd=R, capture_output=True, check=True).stdout)
    used, todo = set(), [m["resolve"]["root"]]
    nodes = {n["id"]: n for n in m["resolve"]["nodes"]}
    while todo:
        i = todo.pop()
        if i in used: continue
        used.add(i)
        todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    for p in m["packages"]:
        if p["id"] in used and p["name"] != "goku-pet": seen[p["name"], p["version"]] = (p["license"] or "見專案說明", p["repository"] or "")
out = ["# 使用的開源軟體 / Third-party software", "",
       "| 名稱 | 版本 | 授權 |", "|---|---|---|"]
out += [f"| [{n}]({r}) | {v} | {l} |" if r else f"| {n} | {v} | {l} |" for (n, v), (l, r) in sorted(seen.items())]
out += ["", "## 其他", "", "| 項目 | 授權 |", "|---|---|",
        "| [Noto Sans JP / TC](https://fonts.google.com/noto)（內嵌部分字元） | SIL Open Font License 1.1，全文見 `assets/font/OFL.txt` |",
        "| [lobe-icons](https://github.com/lobehub/lobe-icons)（AI 工具圖示） | MIT，全文見 `ui/logo/LICENSE`；各標誌屬於各公司 |",
        "| Microsoft Edge WebView2 Loader（只有 Windows 版） | Microsoft 授權條款，隨 [webview2-com](https://github.com/wravery/webview2-rs) 提供 |", ""]
(R / "docs/THIRD_PARTY.md").write_text("\n".join(out), "utf-8")
print(len(seen), "個套件"); bad = [k for k, (l, _) in seen.items() if "GPL" in l and "OR" not in l]; print("需要注意：", bad or "沒有")

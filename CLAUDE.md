# Pathie

Windows 系統匣小工具：偵測剪貼簿內容，若是有效的絕對路徑或 http(s) 網址就自動開啟。
Rust + Tauri 2 後端，React 前端（設定視窗與開啟成功浮窗）。方向與待辦見 BACKLOG.md。

## 協作規則
- 一律用繁體中文回覆。
- 新功能、架構調整：先說明方案、確認方向再實作；前提不確定就問，不自行假設。小修改（改字、調欄位、單點 bug）直接做。
- 歷史以 git log 為準，不另寫歷程或說明文件。本檔保持 100 行內、不貼程式碼。

## Git
- 開工先 `git status`；session 前就有的未提交改動是 Mochi 手改的，先告知，不併入自己的 commit
  （同檔混在一起用 `git add -p` 分開，分不開就問）。改既有功能前先看相關檔案的 `git log`。
- 原子化 commit：一件事一個、可單獨 revert；重構與功能分開；完成一個邏輯單元就 commit。
- 只 stage 自己改的檔案，禁止 `git add -A`、`git commit -a`。commit 前跑：改 Rust 跑 `cd src-tauri && cargo test`，改前端跑 `npm run build`。
- 訊息：中文一行說做了什麼；原因從 diff 看不出來時才寫 body。
- 分支用英文加類型前綴：`feat/xxx`、`fix/xxx`、`docs/xxx`。merge 一律 `--no-ff`，不 squash、不 rebase。
- push、force push、reset --hard、刪分支、改寫已 push 歷史：先問 Mochi。

## BACKLOG.md（屬於 Mochi）
- 分 Now / Next / Ideas / Parked，每項一行，不寫規格。
- 「記一下：xxx」→ 直接加到 Ideas，不用確認。不自行移動項目，不自行加到 Now / Next。
- 一段開發結束：刪掉已完成項目；新發現的待辦只提建議；檢查本檔的結構、慣例、產品決策是否過時，過時就更新。
- 問下一步：讀 BACKLOG.md 和近期 git log，比較優先序，指出依賴或可合併處。

## 產品決策（改之前先問）
- 不打擾：更新只在「關於」頁手動檢查，啟動時不檢查、不通知；不做失敗提示（太吵）。
- 視覺／UI 重做：等 Mochi 先做出 mock，之前不動視覺相關程式碼。

## 結構
- `src-tauri/src/logic.rs`：純邏輯（解析路徑/網址、安全判斷、頻率上限），不碰 Win32，含多數測試
- `src-tauri/src/platform.rs`：Win32 層（剪貼簿監聽、ShellExecute、開機啟動、舊登錄檔設定）；日後 Mac 版換這層
- `src-tauri/src/settings.rs`：`%APPDATA%\Pathie\settings.json` 讀寫；無 JSON 時從登錄檔 `HKCU\Software\Pathie` 搬一次
- `src-tauri/src/update.rs`：「關於」頁的檢查更新／一鍵更新（GitHub Releases → 驗證 SHA-256 → `Pathie-Setup.exe /VERYSILENT /UPDATE`）；
  啟動時不檢查、不通知
- `src-tauri/src/app.rs`：共用狀態與 `handle_clipboard` / `act_on`
- `src-tauri/src/tray.rs`、`toast.rs`、`commands.rs`、`main.rs`：系統匣、浮窗、前端 IPC、啟動流程
- `ui/src/`：`App.tsx` 設定視窗、`toast.tsx` 浮窗、`pages/` 各分頁、`components/ui/` shadcn 風格元件、
  `lib/store.ts` 前端狀態（以後端為準）、`index.css` 色票（換皮只改這裡）
- `installer.iss`：Inno Setup 安裝程式；`icon/`：圖示來源

## 慣例
- 前端：React 19 + TS + Tailwind v4 + shadcn 風格（Radix）、圖示用 lucide；Tailwind 尺寸是 rem，
  不要把 `html` 字級改掉（曾因此讓開關歪掉）
- 設定欄位新增要同步：`settings.rs`、`ui/src/lib/store.ts` 的 `Settings` 型別、對應分頁
- 版本號在 `src-tauri/Cargo.toml`（與 Cargo.lock），升版 chore 直接在 main

## 指令
- 測試：`cd src-tauri && cargo test`
- 前端型別檢查+打包：`npm run build`
- 開發：`npm run tauri -- dev`（debug 版會連 Vite，單獨執行 debug exe 會顯示 localhost 拒絕連線）
- 發佈建置：`npm run tauri -- build --no-bundle` → `src-tauri/target/release/Pathie.exe`
- 啟動參數：`--settings` 直接開設定視窗、`--autostart` 開機自動啟動（不彈首次導覽與啟動通知）
- 除錯 WebView：環境變數 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`

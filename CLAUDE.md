# Pathie

Windows tray utility: watches the clipboard and, when it holds a valid absolute path or an http(s) URL, opens it.
Rust + Tauri 2 backend, React frontend (settings window and the "opened" toast). Direction and to-dos live in BACKLOG.md.

## Collaboration
- Always reply to Mochi in Traditional Chinese (zh-TW).
- New features or architecture changes: propose the approach and confirm direction before implementing; ask about
  unclear assumptions instead of guessing. Small changes (wording, a field, a single-point bug) can be done directly.
- Git log is the history; don't write changelogs or extra explanatory docs. Keep this file under 100 lines, no code dumps.

## Git
- Start with `git status`. Uncommitted changes that existed before the session are Mochi's manual edits: mention them
  and keep them out of your commits (split mixed files with `git add -p`; ask if they can't be split).
  Before changing an existing feature, read the relevant files' `git log`.
- Atomic commits: one thing per commit, revertable on its own; keep refactors and features separate; commit as each
  logical unit is done.
- Stage only files you changed; never `git add -A` or `git commit -a`. Before committing, run `cd src-tauri && cargo test`
  for Rust changes and `npm run build` for frontend changes.
- Commit messages: one-line summary in Traditional Chinese saying what was done; add a body only when the reason isn't
  visible from the diff.
- Branches: English with a type prefix (`feat/xxx`, `fix/xxx`, `docs/xxx`). Merge with `--no-ff` only; no squash, no rebase.
- Ask Mochi before push, force push, `reset --hard`, deleting branches, or rewriting pushed history.

## BACKLOG.md (owned by Mochi)
- Sections Now / Next / Ideas / Parked; one line per item, no specs.
- "記一下：xxx" ("note this: xxx") → append to Ideas without asking. Never move items between sections or add to Now / Next yourself.
- At the end of a work stage: delete finished items; only suggest newly found to-dos; check whether this file's
  structure, conventions, or product decisions are now outdated and update them if so.
- When asked what's next: read BACKLOG.md and recent git log, compare priorities, point out dependencies or merges.

## Product decisions (ask before changing)
- Don't interrupt the user: updates are checked only manually on the About (「關於」) page; no check or notification at
  startup; no failure toasts (too noisy).
- Visual / UI redesign: wait for Mochi's mock; don't touch visual code before that.

## Structure
- `src-tauri/src/logic.rs`: pure logic (path/URL parsing, safety checks, rate limit), no Win32; holds most tests
- `src-tauri/src/platform.rs`: Win32 layer (clipboard listener, ShellExecute, autostart, legacy registry settings); a Mac port replaces this layer
- `src-tauri/src/settings.rs`: reads/writes `%APPDATA%\Pathie\settings.json`; without JSON, migrates once from registry `HKCU\Software\Pathie`
- `src-tauri/src/update.rs`: About page check-for-update / one-click update (GitHub Releases → verify SHA-256 → `Pathie-Setup.exe /VERYSILENT /UPDATE`);
  never checks or notifies at startup
- `src-tauri/src/app.rs`: shared state and `handle_clipboard` / `act_on`
- `src-tauri/src/tray.rs`, `toast.rs`, `commands.rs`, `main.rs`: tray, toast window, frontend IPC, startup flow
- `ui/src/`: `App.tsx` settings window, `toast.tsx` toast, `pages/` tabs, `components/ui/` shadcn-style components,
  `lib/store.ts` frontend state (backend is the source of truth), `index.css` color tokens (reskin only here)
- `installer.iss`: Inno Setup installer; `icon/`: icon sources

## Conventions
- Frontend: React 19 + TS + Tailwind v4 + shadcn style (Radix), lucide icons. Tailwind sizes are rem;
  don't change the `html` font size (it once misaligned the switches)
- Adding a settings field: update `settings.rs`, the `Settings` type in `ui/src/lib/store.ts`, and the matching tab
- Version lives in `src-tauri/Cargo.toml` (and Cargo.lock); version-bump chores go straight to main

## Commands
- Tests: `cd src-tauri && cargo test`
- Frontend type check + bundle: `npm run build`
- Dev: `npm run tauri -- dev` (the debug build loads Vite; running the debug exe alone shows "localhost refused to connect")
- Release build: `npm run tauri -- build --no-bundle` → `src-tauri/target/release/Pathie.exe`
- Launch flags: `--settings` opens the settings window; `--autostart` for boot start (no first-run tour or startup notification)
- Debug WebView: env var `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`

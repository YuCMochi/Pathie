# 一鍵更新實測：建置並安裝一份假的舊版，再把目前版本打包成「新版」，發成 GitHub Release。
# 用法(PowerShell,在 repo 任一處):  .\scripts\test-update.ps1
# 需要：Node/Rust 建置環境、Inno Setup 6;有 GitHub CLI (gh) 會直接發 Release,沒有就開瀏覽器讓你上傳。
# 測完刪掉測試 Release:  gh release delete v<版本> --cleanup-tag
param([string]$OldVersion = "0.2.9")
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)

$iscc = (Get-Command ISCC -ErrorAction SilentlyContinue).Source
if (-not $iscc) {
  # 系統安裝在 Program Files (x86);每使用者安裝在 %LOCALAPPDATA%\Programs
  $iscc = @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe") |
    Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $iscc) { throw "找不到 ISCC.exe,請先安裝 Inno Setup 6" }
if (git status --porcelain src-tauri) { throw "src-tauri 有未提交的改動，請先 commit 或 stash" }

$cargo = (Resolve-Path "src-tauri\Cargo.toml").Path
$toml = [IO.File]::ReadAllText($cargo)
$newVersion = ([regex]'(?m)^version = "([^"]+)"').Match($toml).Groups[1].Value
$branch = git branch --show-current
$repo = "YuCMochi/Pathie"

function Build([string]$ver) {
  npm run tauri -- build --no-bundle
  if ($LASTEXITCODE) { throw "建置失敗" }
  & $iscc "/DAppVersion=$ver" installer.iss
  if ($LASTEXITCODE) { throw "打包安裝程式失敗" }
}

Write-Host "`n== 1/4 建置假的舊版 v$OldVersion" -ForegroundColor Cyan
try {
  # .NET 寫檔是 UTF-8 無 BOM;PowerShell 5 的 Set-Content 會把中文註解寫壞
  [IO.File]::WriteAllText($cargo, ([regex]'(?m)^version = "[^"]+"').Replace($toml, "version = `"$OldVersion`"", 1))
  Build $OldVersion
  Copy-Item dist\Pathie-Setup.exe dist\Pathie-Setup-old.exe -Force
} finally {
  git checkout -- src-tauri/Cargo.toml src-tauri/Cargo.lock
}

Write-Host "`n== 2/4 安裝 v$OldVersion" -ForegroundColor Cyan
# 執行中的 Pathie 會讓靜默安裝中止
Get-Process Pathie -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 500
Start-Process dist\Pathie-Setup-old.exe -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART" -Wait

Write-Host "`n== 3/4 建置「新版」v$newVersion" -ForegroundColor Cyan
Build $newVersion

Write-Host "`n== 4/4 發佈 Release v$newVersion(分支 $branch,必須已 push)" -ForegroundColor Cyan
if (Get-Command gh -ErrorAction SilentlyContinue) {
  if ((Read-Host "要用 gh 建立公開 Release v$newVersion 嗎?(y/N)") -eq "y") {
    gh release create "v$newVersion" dist\Pathie-Setup.exe --repo $repo --target $branch --title "v$newVersion" --notes "一鍵更新測試"
    if ($LASTEXITCODE) { throw "建立 Release 失敗" }
  }
} else {
  Write-Host "沒有 gh:請在開啟的頁面上傳 dist\Pathie-Setup.exe,按 Publish(不要勾 pre-release、不要存草稿)"
  Start-Process "https://github.com/$repo/releases/new?tag=v$newVersion&target=$branch&title=v$newVersion"
  explorer.exe /select,"$((Resolve-Path dist\Pathie-Setup.exe).Path)"
  Read-Host "發佈好之後按 Enter"
}

$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{B3A7C0E1-5D2F-4A68-8E19-7F4C2D9A6B05}_is1"
$installed = Join-Path (Get-ItemProperty $key).InstallLocation "Pathie.exe"
Start-Process $installed -ArgumentList "--settings"
Write-Host "`n已開啟 v$OldVersion 的設定視窗：到「關於」按「檢查更新」→「下載並更新」。" -ForegroundColor Green
Write-Host "預期:Pathie 關閉，幾秒後設定視窗自己開回來，「關於」顯示 v$newVersion。"

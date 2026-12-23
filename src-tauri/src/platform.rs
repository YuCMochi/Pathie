// Win32 平台層：開啟/選取、環境變數、前景視窗、開機自動啟動(Run 值)。

use std::cell::RefCell;
use std::path::PathBuf;
use std::time::Duration;

use windows::core::{w, Interface, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::Urlmon::URLDownloadToFileW;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED};
use windows::Win32::System::DataExchange::AddClipboardFormatListener;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_MOUSE};
use windows::Win32::UI::Shell::{
    ILCreateFromPathW, ILFree, IShellWindows, IWebBrowser2, PathCreateFromUrlW, SHOpenFolderAndSelectItems, ShellExecuteW,
    ShellWindows,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
use winreg::RegKey;

use crate::logic::{is_browser_exe, same_folder, FileAction, RATE_DEFAULT, RATE_OPTIONS};
use crate::settings::Settings;

// 開機自動啟動 (Run 值)
pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const RUN_VALUE: &str = "Pathie";
// 開機自動啟動時帶的參數，用來跳過「已啟動」通知
pub const AUTOSTART_ARG: &str = "--autostart";
// 啟動（或重複啟動）時直接開啟設定視窗
pub const SETTINGS_ARG: &str = "--settings";

/// 目前前景視窗是否屬於瀏覽器；查不到（權限不足等）一律視為否，維持原行為
pub fn foreground_is_browser() -> bool {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        ok.is_ok() && is_browser_exe(&String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// 在檔案總管開啟所在資料夾並選取該檔案
///
/// 不用 `explorer /select`：它每次都開新視窗；SHOpenFolderAndSelectItems 會重用
/// 已開啟該資料夾的視窗（需要先 CoInitializeEx，見 main）。
pub fn reveal(path: &str) {
    let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let pidl = ILCreateFromPathW(PCWSTR(wide.as_ptr()));
        if pidl.is_null() {
            return;
        }
        // cidl=0：pidl 本身就是要選取的項目，Explorer 會自己找出父資料夾
        let _ = SHOpenFolderAndSelectItems(pidl, Some(&[]), 0);
        ILFree(Some(pidl));
    }
}

/// 用預設程式開啟路徑或網址（等同在檔案總管雙擊）
pub fn shell_open(target: &str) {
    shell_execute(target, None);
}

fn shell_execute(target: &str, params: Option<&str>) {
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() };
    let (t, p) = (wide(target), params.map(wide));
    unsafe {
        ShellExecuteW(
            HWND::default(),
            PCWSTR::null(),
            PCWSTR(t.as_ptr()),
            p.as_ref().map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr())),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// 等檔案總管開好 `folder` 的視窗，沒在最前面就拉上來（在背景執行緒進行，不卡剪貼簿監聽）。
///
/// Pathie 在背景執行，Windows 的前景鎖定不讓背景程式觸發的視窗搶到前面，只會閃工作列。
/// 不在開啟前用 AllowSetForegroundWindow 授權：使用者下一次輸入（放開 Ctrl+C）就會失效。
pub fn bring_folder_to_front(folder: String) {
    std::thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            return;
        }
        // 檔案總管開新視窗要一點時間；最多等 3 秒，之後才出現的就不管，免得打斷使用者
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(100));
            let windows = folder_windows(&folder).unwrap_or_default();
            let Some(&hwnd) = windows.last() else { continue };
            if windows.contains(&GetForegroundWindow()) || force_foreground(hwnd) {
                break;
            }
        }
        CoUninitialize();
    });
}

/// 目前顯示 `folder` 的檔案總管視窗
unsafe fn folder_windows(folder: &str) -> windows::core::Result<Vec<HWND>> {
    let shell: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
    let mut found = Vec::new();
    for i in 0..shell.Count()? {
        // 視窗可能剛好關閉或還沒準備好，跳過就好
        let Ok(browser) = shell.Item(&i.into()).and_then(|d| d.cast::<IWebBrowser2>()) else { continue };
        let (Ok(url), Ok(hwnd)) = (browser.LocationURL(), browser.HWND()) else { continue };
        if url_to_path(&url.to_string()).is_some_and(|p| same_folder(&p, folder)) {
            found.push(HWND(hwnd.0 as *mut _));
        }
    }
    Ok(found)
}

/// 把視窗拉到最前面；回傳是否成功
unsafe fn force_foreground(hwnd: HWND) -> bool {
    if IsIconic(hwnd).as_bool() {
        let _ = ShowWindow(hwnd, SW_RESTORE);
    }
    // 只有「最後收到輸入的程式」能設定前景視窗，所以先送一個不移動、不按鍵的空滑鼠輸入取得資格
    let input = INPUT { r#type: INPUT_MOUSE, ..Default::default() };
    SendInput(&[input], size_of::<INPUT>() as i32);
    let _ = SetForegroundWindow(hwnd);
    GetForegroundWindow() == hwnd
}

/// `new Uri(x).LocalPath` 的對應 API：percent-decoding 與 UNC 都交給 shlwapi，
/// 省掉一個 url crate。
pub fn url_to_path(url: &str) -> Option<String> {
    let src: Vec<u16> = url.encode_utf16().chain(Some(0)).collect();
    let mut buf = vec![0u16; 4096];
    let mut len = buf.len() as u32;
    unsafe {
        PathCreateFromUrlW(PCWSTR(src.as_ptr()), PWSTR(buf.as_mut_ptr()), &mut len, 0).ok()?;
    }
    Some(String::from_utf16_lossy(&buf[..len as usize]))
}

pub fn expand_env(s: &str) -> String {
    let src: Vec<u16> = s.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let n = ExpandEnvironmentStringsW(PCWSTR(src.as_ptr()), None);
        if n == 0 {
            return s.to_owned();
        }
        let mut buf = vec![0u16; n as usize];
        let written = ExpandEnvironmentStringsW(PCWSTR(src.as_ptr()), Some(&mut buf));
        if written == 0 {
            return s.to_owned();
        }
        // 回傳值含結尾的 null
        String::from_utf16_lossy(&buf[..(written as usize).saturating_sub(1)])
    }
}

pub fn exe_path() -> String {
    std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub fn is_startup_enabled() -> bool {
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN_KEY) else {
        return false;
    };
    let Ok(val) = key.get_value::<String, _>(RUN_VALUE) else {
        return false;
    };
    let exe = exe_path();
    !exe.is_empty() && run_value_path(&val).eq_ignore_ascii_case(&exe)
}

/// 取出 Run 值裡的 exe 路徑。新格式是 `"路徑" --autostart`，
/// v2.1.0 以前（含 C# 版）寫的是 `"路徑"`，兩種都要認得。
fn run_value_path(val: &str) -> &str {
    let val = val.trim();
    match val.strip_prefix('"').and_then(|rest| rest.split_once('"')) {
        Some((path, _args)) => path,
        None => val.trim_end_matches(AUTOSTART_ARG).trim_end(),
    }
}

pub fn set_startup(enable: bool) {
    let Ok(key) =
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE)
    else {
        return;
    };
    if enable {
        let value = format!("\"{}\" {AUTOSTART_ARG}", exe_path());
        let _ = key.set_value(RUN_VALUE, &value);
    } else {
        let _ = key.delete_value(RUN_VALUE);
    }
}

// --- 更新 ----------------------------------------------------------------

/// installer.iss 的 AppId；Inno Setup 會把安裝位置寫在 `Uninstall\{AppId}_is1`
const UNINSTALL_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{B3A7C0E1-5D2F-4A68-8E19-7F4C2D9A6B05}_is1";

/// 目前執行的 exe 是不是安裝程式裝的那份（不是就是免安裝版）。
/// 安裝程式一律是每使用者安裝（PrivilegesRequired=lowest），位置只會記在 HKCU。
pub fn is_installed() -> bool {
    let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)) else {
        return false;
    };
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(UNINSTALL_KEY)
        .and_then(|k| k.get_value::<String, _>("InstallLocation"))
        .is_ok_and(|loc| PathBuf::from(loc.trim_end_matches('\\')).as_os_str().eq_ignore_ascii_case(dir.as_os_str()))
}

/// 下載到指定檔案（同步，會卡住呼叫的執行緒）。用系統內建的 urlmon，省掉 HTTP 套件。
pub fn download(url: &str, dest: &std::path::Path) -> Result<(), String> {
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() };
    let (u, d) = (wide(url), wide(&dest.to_string_lossy()));
    unsafe {
        // 已初始化過（含 STA）會回錯誤，不影響下載
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        URLDownloadToFileW(None, PCWSTR(u.as_ptr()), PCWSTR(d.as_ptr()), 0, None).map_err(|e| e.message())
    }
}

/// 啟動安裝程式（不等它結束）
pub fn run_installer(path: &std::path::Path, args: &str) {
    shell_execute(&path.to_string_lossy(), Some(args));
}

// --- 設定檔位置與舊版(登錄檔)設定 ---------------------------------------

/// `%APPDATA%\Pathie`
pub fn config_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Pathie")
}

/// 0.2.x 以前存在 `HKCU\Software\Pathie` 的設定；沒有這個機碼回傳 None（全新安裝）
pub fn legacy_settings() -> Option<Settings> {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Pathie").ok()?;
    let num = |name: &str| key.get_value::<u32, _>(name).ok();
    let flag = |name: &str, default: bool| num(name).map_or(default, |v| v != 0);
    Some(Settings {
        file_action: num("FileAction").and_then(FileAction::from_u32).unwrap_or_default(),
        allow_unc: flag("AllowUnc", false),
        open_url: flag("OpenUrl", true),
        skip_url_from_browser: flag("SkipUrlFromBrowser", true),
        rate_limit_per_minute: num("RateLimitPerMinute")
            .filter(|n| RATE_OPTIONS.contains(n))
            .unwrap_or(RATE_DEFAULT),
        ..Default::default()
    })
}

// --- 剪貼簿監聽 ------------------------------------------------------------

thread_local! {
    static ON_UPDATE: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

/// 在獨立執行緒開一個隱藏視窗訂閱剪貼簿變動，每次變動呼叫 `on_update`。
/// 不用 HWND_MESSAGE：message-only window 搭剪貼簿監聽有已知的雷。
pub fn spawn_clipboard_listener(on_update: impl Fn() + Send + 'static) {
    std::thread::spawn(move || unsafe {
        // SHOpenFolderAndSelectItems 需要 COM；STA 對應有訊息迴圈的執行緒
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        ON_UPDATE.with(|c| *c.borrow_mut() = Some(Box::new(on_update)));
        let Ok(hinst) = GetModuleHandleW(None) else { return };
        let class = w!("PathieClipboardWnd");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(clipboard_proc),
            hInstance: hinst.into(),
            lpszClassName: class,
            ..Default::default()
        });
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("Pathie"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            hinst,
            None,
        ) else {
            return;
        };
        let _ = AddClipboardFormatListener(hwnd);
        let mut msg = MSG::default();
        // > 0：GetMessageW 出錯時回 -1，用 as_bool() 會變成無窮迴圈
        while GetMessageW(&mut msg, HWND::default(), 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

unsafe extern "system" fn clipboard_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_CLIPBOARDUPDATE {
        ON_UPDATE.with(|c| {
            if let Some(f) = c.borrow().as_ref() {
                f();
            }
        });
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_value_path_reads_old_and_new_formats() {
        let exe = r"C:\Program Files\My App\Pathie.exe";
        let cases = [
            format!("\"{exe}\" --autostart"), // 新格式
            format!("\"{exe}\""),             // v2.1.0 以前、C# 版
            format!("  \"{exe}\"  "),
        ];
        for v in &cases {
            assert_eq!(run_value_path(v), exe, "無法解析: {v:?}");
        }
        // 沒加引號（不是我們寫的，但別人手動改過也要能讀）
        assert_eq!(run_value_path(r"C:\x\a.exe"), r"C:\x\a.exe");
        assert_eq!(run_value_path(r"C:\x\a.exe --autostart"), r"C:\x\a.exe");
    }
}

// ============================================================
// browsersss —— Windows 11 默认浏览器选择中间件（纯裸 Win32 学习版）
// ============================================================
// #![windows_subsystem = "windows"] 会告诉链接器这是一个 GUI 程序：
// 双击或被系统拉起时不会闪出黑色控制台窗口。
#![windows_subsystem = "windows"]

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    COLORREF, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWCP_ROUND, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontW,
    CreatePen, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, EnumFontFamiliesExW,
    FillRect, GetDC, GetMonitorInfoW, InvalidateRect, MonitorFromPoint, ReleaseDC, RoundRect,
    SelectObject, SetBkMode, SetTextColor, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, BLENDFUNCTION, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    DIB_RGB_COLORS, DT_CALCRECT, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
    DT_WORDBREAK, FF_DONTCARE, FF_MODERN, FW_BOLD, FW_MEDIUM, FW_NORMAL, FW_SEMIBOLD, HBRUSH, HDC,
    HFONT, HGDIOBJ, LOGFONTW, MONITORINFO, MONITOR_DEFAULTTONEAREST, OUT_DEFAULT_PRECIS,
    PAINTSTRUCT, PS_NULL, SRCCOPY, TEXTMETRICW, TRANSPARENT,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegEnumKeyExW, RegOpenKeyExW,
    RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ,
    KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_DOWN, VK_ESCAPE, VK_NEXT, VK_PRIOR, VK_RETURN,
    VK_UP,
};
use windows::Win32::UI::Shell::{ExtractIconExW, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, DispatchMessageW, DrawIconEx,
    GetCursorPos, GetMessageW, GetWindowLongPtrW, KillTimer, LoadCursorW, MessageBoxW, MoveWindow,
    PostQuitMessage, PrivateExtractIconsW, RegisterClassW, SetForegroundWindow, SetTimer,
    SetWindowLongPtrW, ShowWindow, TranslateMessage, UpdateLayeredWindow, CREATESTRUCTW, DI_NORMAL,
    GWLP_USERDATA, HICON, IDC_ARROW, IDC_HAND, LR_DEFAULTCOLOR, MB_ICONERROR, MB_ICONINFORMATION,
    MB_OK, MB_YESNO, MESSAGEBOX_STYLE, MSG, SW_SHOWNORMAL, ULW_ALPHA, WA_INACTIVE, WM_ACTIVATE,
    WM_CREATE, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT,
    WM_RBUTTONDOWN, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

// ============================================================
// 指南模块（单一数据源，纯文本分类列表，无 Markdown 符号）
// ============================================================
const GUIDE_TEXT: &str = "\
一、交互方式
• 浏览器选择窗
  - 点击顶栏整行：复制 URL 到剪贴板（显示 C! 0.8s）
  - 点击列表整行：打开对应浏览器
  - 数字键 1–9：直接打开对应浏览器
  - ↑ / ↓ + Enter：切换并确认
  - Esc、点击窗口外，或右键点击弹窗内任意位置：关闭弹窗
• 管理窗（双击 exe）
  - 点击或按 1–3：执行对应操作
  - ↑ / ↓ + Enter：切换并确认
  - Esc、点击窗口外，或右键点击弹窗内任意位置：关闭窗口
• 本指南窗口
  - 滚轮或 ↑ / ↓ / PageUp / PageDown：滚动
  - Esc、点击窗口外，或右键点击弹窗内任意位置：关闭窗口

二、进程生命周期与占用
• 窗口关闭即彻底退出，无托盘图标、无后台驻留
• 不写开机自启项或系统服务，重启电脑后不占内存和 CPU
• 默认浏览器注册项保存在 HKCU，重启后依然有效

三、移动与重编译
• 移动 exe 到新文件夹
  - 须在新位置重新点击「注册默认浏览器」
  - 旧路径失效后点链接会找不到程序
• 同路径重编译覆盖 exe
  - 无需重新注册
• 多次移动并重新注册
  - 不会堆积重复注册表项
  - 仅原地覆盖固定 3 处 HKCU 位置：
    - Software\\Classes\\browsersss.URL
    - Software\\Clients\\StartMenuInternet\\browsersss
    - Software\\RegisteredApplications（browsersss 单项）

四、切回默认浏览器与彻底清理
1. 打开 Windows 11「设置 → 应用 → 默认应用」
2. 搜索 Chrome / Edge 等并点击「设为默认值」
3. 点击本程序的「删除注册表」（或执行 --unregister）
4. 删除 browsersss.exe 与同目录 browsersss.json

五、配置文件 browsersss.json
• 位置：与 browsersss.exe 同目录
• 字段说明
  - hide_names：隐藏的浏览器关键词数组（字符串须加双引号）
    - 示例：[\"Internet Explorer\"]
  - custom_browsers：手动补充便携版浏览器或 Profile 启动参数
  - max_url_chars：顶栏 URL 最大字符数（默认 72）
  - always_on_top：弹窗是否始终置顶（默认 true）

六、命令行参数
• --register：注册到当前用户 HKCU
• --unregister：清除自建 HKCU 项
• --guide：打开本指南
• --list：列出已识别浏览器
• <URL>：弹出浏览器选择窗";

// ============================================================
// 常量定义：注册表命名空间与 Figma 极简配色
// ============================================================
const APP_ID: &str = "browsersss";
const PROG_ID: &str = "browsersss.URL";
const PROG_ID_KEY: &str = r"Software\Classes\browsersss.URL";
const START_MENU_KEY: &str = r"Software\Clients\StartMenuInternet\browsersss";
const CAPABILITIES_KEY: &str = r"Software\Clients\StartMenuInternet\browsersss\Capabilities";
const REGISTERED_APPS_KEY: &str = r"Software\RegisteredApplications";

const PICKER_CLASS_NAME: &str = "BrowsersssPickerWindow";
const MANAGER_CLASS_NAME: &str = "BrowsersssManagerWindow";
const GUIDE_CLASS_NAME: &str = "BrowsersssGuideWindow";
const CONFIG_FILE_NAME: &str = "browsersss.json";

const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_MOUSEWHEEL: u32 = 0x020A;
const TIMER_COPY_FEEDBACK: usize = 1;
const CF_UNICODETEXT_ID: u32 = 13;

// COLORREF 顺序为 0x00BBGGRR（与 Figma Frame 1.svg 一致）
const COL_BG: COLORREF = COLORREF(0x0000_0000);           // #000000 纯黑底
const COL_PILL: COLORREF = COLORREF(0x0026_2626);         // #262626 白 15% 胶囊高亮
const COL_SCROLLBAR: COLORREF = COLORREF(0x004A_4A4A);    // 指南滚动指示条
const COL_TEXT: COLORREF = COLORREF(0x00FF_FFFF);         // #FFFFFF 纯白文字
const COL_MUTED: COLORREF = COLORREF(0x00B3_B3B3);        // #B3B3B3 白 70%（URL 与序号）

// ============================================================
// 配置文件结构（严格限定在 exe 同目录 browsersss.json）
// ============================================================
#[derive(Debug, Clone, Serialize, Deserialize)]
struct AppConfig {
    #[serde(default)]
    hide_names: Vec<String>,
    #[serde(default)]
    custom_browsers: Vec<CustomBrowser>,
    #[serde(default = "default_max_url_chars")]
    max_url_chars: usize,
    #[serde(default = "default_always_on_top")]
    always_on_top: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CustomBrowser {
    name: String,
    exe: String,
    #[serde(default)]
    args: Vec<String>,
}

fn default_max_url_chars() -> usize {
    72
}

fn default_always_on_top() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            hide_names: Vec::new(),
            custom_browsers: Vec::new(),
            max_url_chars: default_max_url_chars(),
            always_on_top: default_always_on_top(),
        }
    }
}

/// 单个浏览器候选条目（优先使用 PrivateExtractIconsW 提取 64×64 高清图标）
#[derive(Debug, Clone)]
struct BrowserEntry {
    name: String,
    exe: PathBuf,
    args: Vec<String>,
    icon: HICON,
}

// ============================================================
// Win32 字符串、剪贴板与弹窗辅助
// ============================================================
fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

/// 不带末尾 \0 的 UTF-16 切片（给 DrawTextW 使用，避免末尾渲染出缺字方框）
fn to_wide_no_nul(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().collect()
}

fn from_wide_slice(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

fn msg_box(title: &str, text: &str, flags: MESSAGEBOX_STYLE) -> i32 {
    let t = to_wide(title);
    let m = to_wide(text);
    unsafe { MessageBoxW(HWND::default(), PCWSTR(m.as_ptr()), PCWSTR(t.as_ptr()), flags).0 }
}

fn copy_text_to_clipboard(hwnd: HWND, text: &str) -> bool {
    let wide = to_wide(text);
    let bytes = wide.len() * size_of::<u16>();

    unsafe {
        if OpenClipboard(hwnd).is_err() {
            return false;
        }
        let _ = EmptyClipboard();

        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, bytes) else {
            let _ = CloseClipboard();
            return false;
        };

        let locked = GlobalLock(hmem) as *mut u16;
        if locked.is_null() {
            let _ = CloseClipboard();
            return false;
        }

        std::ptr::copy_nonoverlapping(wide.as_ptr(), locked, wide.len());
        let _ = GlobalUnlock(hmem);

        let ok = SetClipboardData(CF_UNICODETEXT_ID, HANDLE(hmem.0)).is_ok();
        let _ = CloseClipboard();
        ok
    }
}

// ============================================================
// 配置文件读写：绝不向 AppData / Temp / 系统目录写入任何文件
// ============================================================
fn exe_path() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| format!("无法获取当前程序路径：{e}"))
}

fn config_path() -> Result<PathBuf, String> {
    let exe = exe_path()?;
    let dir = exe
        .parent()
        .ok_or_else(|| "无法获取当前程序所在目录".to_string())?;
    Ok(dir.join(CONFIG_FILE_NAME))
}

fn load_or_create_config() -> AppConfig {
    let Ok(path) = config_path() else {
        return AppConfig::default();
    };
    if !path.exists() {
        let default_cfg = AppConfig::default();
        if let Ok(json) = serde_json::to_string_pretty(&default_cfg) {
            let _ = fs::write(&path, json);
        }
        return default_cfg;
    }
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<AppConfig>(&s).ok())
        .unwrap_or_default()
}

// ============================================================
// 注册表基础封装（仅操作 HKCU 独立命名空间，每个打开的 HKEY 都会 RegCloseKey）
// ============================================================
fn reg_set_sz(root: HKEY, subkey: &str, value_name: Option<&str>, data: &str) -> Result<(), String> {
    let sub_w = to_wide(subkey);
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            root,
            PCWSTR(sub_w.as_ptr()),
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut hkey,
            None,
        )
    };
    if status.is_err() {
        return Err(format!("创建/打开注册表项失败：{subkey} ({status:?})"));
    }

    let name_w = value_name.map(to_wide);
    let name_ptr = match &name_w {
        Some(v) => PCWSTR(v.as_ptr()),
        None => PCWSTR::null(),
    };
    let data_w = to_wide(data);
    let byte_slice =
        unsafe { std::slice::from_raw_parts(data_w.as_ptr() as *const u8, data_w.len() * 2) };

    let set_status = unsafe { RegSetValueExW(hkey, name_ptr, 0, REG_SZ, Some(byte_slice)) };
    unsafe {
        let _ = RegCloseKey(hkey);
    }

    if set_status.is_err() {
        return Err(format!("写入注册表值失败：{subkey} ({set_status:?})"));
    }
    Ok(())
}

fn reg_get_sz(root: HKEY, subkey: &str, value_name: Option<&str>) -> Option<String> {
    let sub_w = to_wide(subkey);
    let mut hkey = HKEY::default();
    let open_status =
        unsafe { RegOpenKeyExW(root, PCWSTR(sub_w.as_ptr()), 0, KEY_READ, &mut hkey) };
    if open_status.is_err() {
        return None;
    }

    let name_w = value_name.map(to_wide);
    let name_ptr = match &name_w {
        Some(v) => PCWSTR(v.as_ptr()),
        None => PCWSTR::null(),
    };

    let mut reg_type = REG_VALUE_TYPE::default();
    let mut data_len: u32 = 0;
    let query_len = unsafe {
        RegQueryValueExW(hkey, name_ptr, None, Some(&mut reg_type), None, Some(&mut data_len))
    };
    if query_len.is_err() || data_len == 0 {
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        return None;
    }

    let mut buf = vec![0u8; data_len as usize];
    let query_data = unsafe {
        RegQueryValueExW(
            hkey,
            name_ptr,
            None,
            Some(&mut reg_type),
            Some(buf.as_mut_ptr()),
            Some(&mut data_len),
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }

    if query_data.is_err() {
        return None;
    }

    let u16_slice =
        unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const u16, (data_len as usize) / 2) };
    let s = from_wide_slice(u16_slice).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

fn reg_enum_subkeys(root: HKEY, subkey: &str) -> Vec<String> {
    let sub_w = to_wide(subkey);
    let mut hkey = HKEY::default();
    let open_status =
        unsafe { RegOpenKeyExW(root, PCWSTR(sub_w.as_ptr()), 0, KEY_READ, &mut hkey) };
    if open_status.is_err() {
        return Vec::new();
    }

    let mut names = Vec::new();
    let mut index = 0u32;
    loop {
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        let status = unsafe {
            RegEnumKeyExW(
                hkey,
                index,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
                None,
                PWSTR::null(),
                None,
                None,
            )
        };
        if status.is_err() {
            break;
        }
        names.push(String::from_utf16_lossy(&buf[..len as usize]));
        index += 1;
    }

    unsafe {
        let _ = RegCloseKey(hkey);
    }
    names
}

fn reg_delete_tree(root: HKEY, subkey: &str) {
    let sub_w = to_wide(subkey);
    unsafe {
        let _ = RegDeleteTreeW(root, PCWSTR(sub_w.as_ptr()));
    }
}

fn reg_delete_value(root: HKEY, subkey: &str, value_name: &str) {
    let sub_w = to_wide(subkey);
    let mut hkey = HKEY::default();
    let open_status =
        unsafe { RegOpenKeyExW(root, PCWSTR(sub_w.as_ptr()), 0, KEY_SET_VALUE, &mut hkey) };
    if open_status.is_ok() {
        let val_w = to_wide(value_name);
        unsafe {
            let _ = RegDeleteValueW(hkey, PCWSTR(val_w.as_ptr()));
            let _ = RegCloseKey(hkey);
        }
    }
}

// ============================================================
// 注册 / 卸载当前用户 http/https 协议处理器（固定键名，覆盖写入不堆积）
// ============================================================
fn register_app() -> Result<(), String> {
    let exe = exe_path()?;
    let exe_str = exe.to_string_lossy().to_string();
    let cmd = format!("\"{exe_str}\" \"%1\"");
    let icon = format!("\"{exe_str}\",0");

    reg_set_sz(HKEY_CURRENT_USER, PROG_ID_KEY, None, "browsersss URL")?;
    reg_set_sz(HKEY_CURRENT_USER, PROG_ID_KEY, Some("URL Protocol"), "")?;
    reg_set_sz(HKEY_CURRENT_USER, &format!(r"{PROG_ID_KEY}\DefaultIcon"), None, &icon)?;
    reg_set_sz(
        HKEY_CURRENT_USER,
        &format!(r"{PROG_ID_KEY}\shell\open\command"),
        None,
        &cmd,
    )?;

    reg_set_sz(HKEY_CURRENT_USER, START_MENU_KEY, None, APP_ID)?;
    reg_set_sz(
        HKEY_CURRENT_USER,
        &format!(r"{START_MENU_KEY}\DefaultIcon"),
        None,
        &icon,
    )?;
    reg_set_sz(
        HKEY_CURRENT_USER,
        &format!(r"{START_MENU_KEY}\shell\open\command"),
        None,
        &cmd,
    )?;
    reg_set_sz(HKEY_CURRENT_USER, CAPABILITIES_KEY, Some("ApplicationName"), APP_ID)?;
    reg_set_sz(
        HKEY_CURRENT_USER,
        CAPABILITIES_KEY,
        Some("ApplicationDescription"),
        "打开链接时手动选择浏览器（纯裸 Win32 轻量中间件）",
    )?;
    reg_set_sz(HKEY_CURRENT_USER, CAPABILITIES_KEY, Some("ApplicationIcon"), &icon)?;
    reg_set_sz(
        HKEY_CURRENT_USER,
        &format!(r"{CAPABILITIES_KEY}\URLAssociations"),
        Some("http"),
        PROG_ID,
    )?;
    reg_set_sz(
        HKEY_CURRENT_USER,
        &format!(r"{CAPABILITIES_KEY}\URLAssociations"),
        Some("https"),
        PROG_ID,
    )?;

    reg_set_sz(
        HKEY_CURRENT_USER,
        REGISTERED_APPS_KEY,
        Some(APP_ID),
        CAPABILITIES_KEY,
    )?;

    let _ = load_or_create_config();
    Ok(())
}

fn unregister_app() {
    reg_delete_value(HKEY_CURRENT_USER, REGISTERED_APPS_KEY, APP_ID);
    reg_delete_tree(HKEY_CURRENT_USER, START_MENU_KEY);
    reg_delete_tree(HKEY_CURRENT_USER, PROG_ID_KEY);
}

// ============================================================
// 浏览器命令行解析与自动枚举（高清图标提取 + 防自身循环调用）
// ============================================================
fn parse_command_line(raw: &str) -> Option<(PathBuf, Vec<String>)> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }

    let (exe_part, rest) = if let Some(after_quote) = s.strip_prefix('"') {
        let end = after_quote.find('"')?;
        (&after_quote[..end], after_quote[end + 1..].trim())
    } else if let Some(idx) = s.find(".exe").or_else(|| s.find(".EXE")) {
        let end = idx + 4;
        (&s[..end], s[end..].trim())
    } else {
        match s.find(char::is_whitespace) {
            Some(pos) => (&s[..pos], s[pos..].trim()),
            None => (s, ""),
        }
    };

    let exe = PathBuf::from(exe_part);
    if !exe.exists() {
        return None;
    }

    Some((exe, split_args(rest)))
}

fn split_args(s: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;

    for ch in s.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

/// 优先用 PrivateExtractIconsW 直接请求 64×64 高清图标层（避免 32×32 在高 DPI 下被拉糊）。
fn extract_browser_icon_hd(exe: &Path) -> HICON {
    let wide = to_wide(&exe.to_string_lossy());
    if wide.len() <= 260 {
        let mut path_buf = [0u16; 260];
        path_buf[..wide.len()].copy_from_slice(&wide);
        let mut icons = [HICON::default(); 1];
        let got = unsafe {
            PrivateExtractIconsW(
                &path_buf,
                0,
                64,
                64,
                Some(&mut icons),
                None,
                LR_DEFAULTCOLOR.0,
            )
        };
        if got > 0 && got != u32::MAX && !icons[0].is_invalid() {
            return icons[0];
        }
    }

    // 回退：ExtractIconExW
    let mut large = HICON::default();
    let mut small = HICON::default();
    let count = unsafe {
        ExtractIconExW(
            PCWSTR(wide.as_ptr()),
            0,
            Some(&mut large),
            Some(&mut small),
            1,
        )
    };
    if count > 0 && !large.is_invalid() {
        if !small.is_invalid() {
            unsafe {
                let _ = DestroyIcon(small);
            }
        }
        large
    } else if count > 0 && !small.is_invalid() {
        small
    } else {
        HICON::default()
    }
}

fn normalized_lower(p: &Path) -> String {
    p.to_string_lossy().to_lowercase()
}

fn discover_browsers(cfg: &AppConfig) -> Vec<BrowserEntry> {
    let self_lower = exe_path()
        .map(|p| normalized_lower(&p))
        .unwrap_or_default();
    let hide_lower: Vec<String> = cfg.hide_names.iter().map(|s| s.to_lowercase()).collect();

    let mut seen_keys = HashSet::new();
    let mut list = Vec::new();

    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let base = r"Software\Clients\StartMenuInternet";
        for sub in reg_enum_subkeys(root, base) {
            if sub.eq_ignore_ascii_case(APP_ID) {
                continue;
            }
            let entry_key = format!(r"{base}\{sub}");
            let cmd_key = format!(r"{entry_key}\shell\open\command");
            let Some(raw_cmd) = reg_get_sz(root, &cmd_key, None) else {
                continue;
            };
            let Some((exe, args)) = parse_command_line(&raw_cmd) else {
                continue;
            };

            let exe_lower = normalized_lower(&exe);
            if !self_lower.is_empty() && exe_lower == self_lower {
                continue;
            }

            let name = reg_get_sz(root, &entry_key, None)
                .or_else(|| {
                    reg_get_sz(
                        root,
                        &format!(r"{entry_key}\Capabilities"),
                        Some("ApplicationName"),
                    )
                })
                .unwrap_or_else(|| sub.clone());

            let name_lower = name.to_lowercase();
            if hide_lower.iter().any(|h| name_lower.contains(h)) {
                continue;
            }

            let dedup_key = format!("{exe_lower}|{}", args.join(" "));
            if !seen_keys.insert(dedup_key) {
                continue;
            }

            list.push(BrowserEntry {
                name,
                icon: extract_browser_icon_hd(&exe),
                exe,
                args,
            });
        }
    }

    for custom in &cfg.custom_browsers {
        let exe = PathBuf::from(&custom.exe);
        if !exe.exists() {
            continue;
        }
        let exe_lower = normalized_lower(&exe);
        if !self_lower.is_empty() && exe_lower == self_lower {
            continue;
        }
        list.push(BrowserEntry {
            name: custom.name.clone(),
            icon: extract_browser_icon_hd(&exe),
            exe,
            args: custom.args.clone(),
        });
    }

    list
}

fn release_browser_icons(browsers: &mut [BrowserEntry]) {
    for b in browsers {
        if !b.icon.is_invalid() {
            unsafe {
                let _ = DestroyIcon(b.icon);
            }
            b.icon = HICON::default();
        }
    }
}

fn launch_browser(entry: &BrowserEntry, url: &str) {
    let mut cmd = Command::new(&entry.exe);
    let mut replaced = false;
    for arg in &entry.args {
        if arg.contains("%1") {
            cmd.arg(arg.replace("%1", url));
            replaced = true;
        } else {
            cmd.arg(arg);
        }
    }
    if !replaced {
        cmd.arg(url);
    }
    let _ = cmd.spawn();
}

// ============================================================
// GDI 字体、精确复制图标与窗口通用工具
// ============================================================
fn make_font(face_name: &str, dpi: i32, height_px: i32, weight: i32, italic: bool, pitch: u32) -> HFONT {
    let face = to_wide(face_name);
    let scaled = (height_px * dpi + 48) / 96;
    unsafe {
        CreateFontW(
            -scaled,
            0,
            0,
            0,
            weight,
            if italic { 1 } else { 0 },
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            CLEARTYPE_QUALITY.0 as u32,
            pitch,
            PCWSTR(face.as_ptr()),
        )
    }
}

unsafe extern "system" fn font_enum_cb(
    _lf: *const LOGFONTW,
    _tm: *const TEXTMETRICW,
    _font_type: u32,
    lparam: LPARAM,
) -> i32 {
    unsafe {
        *(lparam.0 as *mut bool) = true;
    }
    0 // 找到即停止枚举
}

fn is_font_installed(name: &str) -> bool {
    let mut found = false;
    let mut lf = LOGFONTW::default();
    let wide = to_wide(name);
    let len = wide.len().min(lf.lfFaceName.len());
    lf.lfFaceName[..len].copy_from_slice(&wide[..len]);
    lf.lfCharSet = DEFAULT_CHARSET;
    unsafe {
        let hdc = GetDC(HWND::default());
        if !hdc.is_invalid() {
            let _ = EnumFontFamiliesExW(
                hdc,
                &lf,
                Some(font_enum_cb),
                LPARAM(&mut found as *mut bool as isize),
                0,
            );
            let _ = ReleaseDC(HWND::default(), hdc);
        }
    }
    found
}

/// 英文等宽字体优先级：JetBrains Mono（若本机已安装）→ Consolas
fn resolved_mono_font_name() -> &'static str {
    static MONO_FACE: OnceLock<&'static str> = OnceLock::new();
    MONO_FACE.get_or_init(|| {
        if is_font_installed("JetBrains Mono") {
            "JetBrains Mono"
        } else {
            "Consolas"
        }
    })
}

fn make_mono_font(dpi: i32, height_px: i32, weight: i32, italic: bool) -> HFONT {
    make_font(
        resolved_mono_font_name(),
        dpi,
        height_px,
        weight,
        italic,
        (DEFAULT_PITCH.0 | FF_MODERN.0) as u32,
    )
}

/// 中文 UI 字体：Microsoft YaHei UI（微软雅黑）
fn make_cjk_font(dpi: i32, height_px: i32, weight: i32) -> HFONT {
    make_font(
        "Microsoft YaHei UI",
        dpi,
        height_px,
        weight,
        false,
        (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
    )
}

fn delete_gdi_font(f: &mut HFONT) {
    if !f.is_invalid() {
        unsafe {
            let _ = DeleteObject(HGDIOBJ(f.0));
        }
        *f = HFONT::default();
    }
}

fn clamp_to_monitor(pt: POINT, w: i32, h: i32, center: bool) -> (i32, i32) {
    let monitor = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let mut x = pt.x + 8;
    let mut y = pt.y + 8;
    if unsafe { GetMonitorInfoW(monitor, &mut mi) }.as_bool() {
        let work = mi.rcWork;
        if center {
            x = work.left + (work.right - work.left - w) / 2;
            y = work.top + (work.bottom - work.top - h) / 2;
        } else {
            if x + w > work.right {
                x = (work.right - w).max(work.left);
            }
            if y + h > work.bottom {
                y = (work.bottom - h).max(work.top);
            }
        }
    }
    (x, y)
}

unsafe fn get_window_state<'a, T>(hwnd: HWND) -> Option<&'a mut T> {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut T;
    if ptr.is_null() {
        None
    } else {
        Some(unsafe { &mut *ptr })
    }
}

fn enable_per_monitor_dpi() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

fn apply_win11_round_corners(hwnd: HWND) {
    let preference = DWMWCP_ROUND;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &preference as *const DWM_WINDOW_CORNER_PREFERENCE as *const _,
            size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );
    }
}

// ============================================================
// iOS 60% 平滑圆角（Squircle）半透明纯黑底绘制
// 只在四个角的小方块内计算超椭圆抗锯齿，中间区域直接整行填充。
// ============================================================
fn fill_squircle_bg(pixels: &mut [u8], w: i32, h: i32, radius: f32, alpha: u8) {
    if w <= 0 || h <= 0 {
        return;
    }
    let r = radius.min(w as f32 * 0.5).min(h as f32 * 0.5).max(0.0);
    let ri = r.ceil() as i32;
    // Figma 60% Corner smoothing 近似超椭圆指数 p ≈ 2.8
    let p: f32 = 2.8;
    let inv_p: f32 = 1.0 / p;
    let af = alpha as f32;

    for y in 0..h {
        let in_y_corner = y < ri || y >= h - ri;
        if !in_y_corner {
            // 中间整行完全不裁角，直接写 (0, 0, 0, alpha)
            let row_start = (y * w * 4) as usize;
            let row_end = row_start + (w * 4) as usize;
            for px in pixels[row_start..row_end].chunks_exact_mut(4) {
                px[3] = alpha;
            }
            continue;
        }
        let dy = if y < ri {
            (r - (y as f32 + 0.5)).max(0.0)
        } else {
            ((y as f32 + 0.5) - (h as f32 - r)).max(0.0)
        };
        let dy_p = (dy / r).powf(p);
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            if x >= ri && x < w - ri {
                pixels[idx + 3] = alpha;
                continue;
            }
            let dx = if x < ri {
                (r - (x as f32 + 0.5)).max(0.0)
            } else {
                ((x as f32 + 0.5) - (w as f32 - r)).max(0.0)
            };
            let norm = (dx / r).powf(p) + dy_p;
            let dist = (norm.powf(inv_p) - 1.0) * r;
            if dist < 0.5 {
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                pixels[idx + 3] = (af * cov + 0.5) as u8;
            }
        }
    }
}

/// 创建 32 位自顶向下 BGRA DIB 内存画布（初始全透明，透出 Acrylic 毛玻璃）。
unsafe fn create_bgra_dib(w: i32, h: i32) -> Option<(HDC, HGDIOBJ, *mut u8, usize)> {
    if w <= 0 || h <= 0 {
        return None;
    }
    unsafe {
        let mem_dc = CreateCompatibleDC(HDC::default());
        if mem_dc.is_invalid() {
            return None;
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // 负值表示自顶向下（row 0 在顶部）
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let Ok(bmp) = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(mem_dc);
            return None;
        };
        if bits.is_null() {
            let _ = DeleteObject(HGDIOBJ(bmp.0));
            let _ = DeleteDC(mem_dc);
            return None;
        }
        let old_obj = SelectObject(mem_dc, HGDIOBJ(bmp.0));
        let byte_len = (w as usize) * (h as usize) * 4;
        std::ptr::write_bytes(bits as *mut u8, 0, byte_len);
        Some((mem_dc, old_obj, bits as *mut u8, byte_len))
    }
}

#[inline]
fn blend_premul_bgra(dst: &mut [u8], idx: usize, sr: u8, sg: u8, sb: u8, sa: u8) {
    if sa == 0 {
        return;
    }
    let a = sa as u32;
    let inv_a = 255 - a;
    let pr = (sr as u32 * a + 127) / 255;
    let pg = (sg as u32 * a + 127) / 255;
    let pb = (sb as u32 * a + 127) / 255;

    let db = dst[idx] as u32;
    let dg = dst[idx + 1] as u32;
    let dr = dst[idx + 2] as u32;
    let da = dst[idx + 3] as u32;

    dst[idx] = (pb + (db * inv_a + 127) / 255).min(255) as u8;
    dst[idx + 1] = (pg + (dg * inv_a + 127) / 255).min(255) as u8;
    dst[idx + 2] = (pr + (dr * inv_a + 127) / 255).min(255) as u8;
    dst[idx + 3] = (a + (da * inv_a + 127) / 255).min(255) as u8;
}

#[inline]
fn colorref_rgb(c: COLORREF) -> (u8, u8, u8) {
    let v = c.0;
    ((v & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, ((v >> 16) & 0xFF) as u8)
}

/// 计算点 (px, py) 到圆角矩形的有符号距离（负值在内部，正值在外部）
#[inline]
fn rounded_rect_sdf(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let hw = w * 0.5;
    let hh = h * 0.5;
    let r = r.min(hw).min(hh).max(0.0);
    let dx = (px - (x + hw)).abs() - (hw - r);
    let dy = (py - (y + hh)).abs() - (hh - r);
    let out_x = dx.max(0.0);
    let out_y = dy.max(0.0);
    (out_x * out_x + out_y * out_y).sqrt() + dx.max(dy).min(0.0) - r
}

/// 在 32 位预乘 BGRA 画布上绘制从左向右渐隐的半透明胶囊（含极细渐隐高光描边）。
#[allow(clippy::too_many_arguments)]
fn fill_gradient_pill_aa(
    pixels: &mut [u8],
    buf_w: i32,
    buf_h: i32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    peak_fill_a: u8,
    peak_stroke_a: u8,
) {
    let r = h * 0.5;
    let inv_w = if w > 1.0 { 1.0 / w } else { 0.0 };
    let min_x = (x.floor() as i32 - 1).max(0);
    let min_y = (y.floor() as i32 - 1).max(0);
    let max_x = ((x + w).ceil() as i32 + 1).min(buf_w - 1);
    let max_y = ((y + h).ceil() as i32 + 1).min(buf_h - 1);
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let fx = px as f32 + 0.5;
            let fy = py as f32 + 0.5;
            let d = rounded_rect_sdf(fx, fy, x, y, w, h, r);
            if d < 0.5 {
                let t = ((fx - x) * inv_w).clamp(0.0, 1.0);
                // 缓动衰减：左侧清晰明亮，向右平滑淡出至完全透明
                let fade = (1.0 - t).powf(1.55);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                let idx = ((py * buf_w + px) * 4) as usize;
                let fill_a = (peak_fill_a as f32 * fade * cov + 0.5) as u8;
                if fill_a > 0 {
                    blend_premul_bgra(pixels, idx, 255, 255, 255, fill_a);
                }
                // 外缘约 1px 的极细高光描边，同样向右渐隐
                if d > -1.35 {
                    let ring_cov = (1.0 - ((d + 0.35).abs() / 0.85)).clamp(0.0, 1.0);
                    let stroke_a = (peak_stroke_a as f32 * fade * ring_cov + 0.5) as u8;
                    if stroke_a > 0 {
                        blend_premul_bgra(pixels, idx, 255, 255, 255, stroke_a);
                    }
                }
            }
        }
    }
}

/// 在透明毛玻璃画布上绘制清晰抗锯齿文字：
/// 先用 GDI 在临时黑底 DIB 上渲染白字，再按亮度提取覆盖率 alpha 后预乘合成到主画布。
#[allow(clippy::too_many_arguments)]
fn draw_text_on_bgra(
    dst_pixels: &mut [u8],
    buf_w: i32,
    buf_h: i32,
    font: HFONT,
    text: &str,
    rc: RECT,
    color: COLORREF,
    flags: u32,
) {
    let rw = (rc.right - rc.left).max(0);
    let rh = (rc.bottom - rc.top).max(0);
    if rw == 0 || rh == 0 || text.is_empty() {
        return;
    }
    let Some((tmp_dc, tmp_old, tmp_bits, tmp_len)) = (unsafe { create_bgra_dib(rw, rh) }) else {
        return;
    };
    unsafe {
        let prev_f = SelectObject(tmp_dc, HGDIOBJ(font.0));
        SetBkMode(tmp_dc, TRANSPARENT);
        SetTextColor(tmp_dc, COL_TEXT);
        let mut local_rc = RECT {
            left: 0,
            top: 0,
            right: rw,
            bottom: rh,
        };
        let mut wide = to_wide_no_nul(text);
        DrawTextW(
            tmp_dc,
            &mut wide,
            &mut local_rc,
            windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT(flags),
        );
        let src = std::slice::from_raw_parts(tmp_bits, tmp_len);
        let (cr, cg, cb) = colorref_rgb(color);
        for py in 0..rh {
            let dy = rc.top + py;
            if dy < 0 || dy >= buf_h {
                continue;
            }
            for px in 0..rw {
                let dx = rc.left + px;
                if dx < 0 || dx >= buf_w {
                    continue;
                }
                let s_idx = ((py * rw + px) * 4) as usize;
                // 取 RGB 平均值作为灰度覆盖率，避免 ClearType 次像素取 max 导致笔画发粗
                let cov = ((src[s_idx] as u16 + src[s_idx + 1] as u16 + src[s_idx + 2] as u16 + 1)
                    / 3) as u8;
                if cov > 0 {
                    let d_idx = ((dy * buf_w + dx) * 4) as usize;
                    blend_premul_bgra(dst_pixels, d_idx, cr, cg, cb, cov);
                }
            }
        }
        SelectObject(tmp_dc, prev_f);
        let bmp_obj = SelectObject(tmp_dc, tmp_old);
        let _ = DeleteObject(bmp_obj);
        let _ = DeleteDC(tmp_dc);
    }
}

/// 将 HICON 按原始 32 位 Alpha 通道清晰合成到主 BGRA 画布（兼容旧式 1-bit 遮罩图标）。
fn draw_icon_on_bgra(
    dst_pixels: &mut [u8],
    buf_w: i32,
    buf_h: i32,
    icon: HICON,
    x: i32,
    y: i32,
    size: i32,
) {
    if icon.is_invalid() || size <= 0 {
        return;
    }
    let Some((tmp_dc, tmp_old, tmp_bits, tmp_len)) = (unsafe { create_bgra_dib(size, size) }) else {
        return;
    };
    unsafe {
        let _ = DrawIconEx(tmp_dc, 0, 0, icon, size, size, 0, HBRUSH::default(), DI_NORMAL);
        let src = std::slice::from_raw_parts(tmp_bits, tmp_len);
        for py in 0..size {
            let dy = y + py;
            if dy < 0 || dy >= buf_h {
                continue;
            }
            for px in 0..size {
                let dx = x + px;
                if dx < 0 || dx >= buf_w {
                    continue;
                }
                let s_idx = ((py * size + px) * 4) as usize;
                let b = src[s_idx];
                let g = src[s_idx + 1];
                let r = src[s_idx + 2];
                let mut a = src[s_idx + 3];
                if a == 0 && (r | g | b) != 0 {
                    a = 255;
                }
                if a > 0 {
                    let d_idx = ((dy * buf_w + dx) * 4) as usize;
                    let inv_a = 255 - a as u32;
                    let da = dst_pixels[d_idx + 3] as u32;
                    dst_pixels[d_idx] =
                        (b as u32 + (dst_pixels[d_idx] as u32 * inv_a + 127) / 255).min(255) as u8;
                    dst_pixels[d_idx + 1] = (g as u32
                        + (dst_pixels[d_idx + 1] as u32 * inv_a + 127) / 255)
                        .min(255) as u8;
                    dst_pixels[d_idx + 2] = (r as u32
                        + (dst_pixels[d_idx + 2] as u32 * inv_a + 127) / 255)
                        .min(255) as u8;
                    dst_pixels[d_idx + 3] =
                        (a as u32 + (da * inv_a + 127) / 255).min(255) as u8;
                }
            }
        }
        let bmp_obj = SelectObject(tmp_dc, tmp_old);
        let _ = DeleteObject(bmp_obj);
        let _ = DeleteDC(tmp_dc);
    }
}

fn truncate_url(url: &str, max_chars: usize) -> String {
    let count = url.chars().count();
    if count <= max_chars || max_chars < 8 {
        return url.to_string();
    }
    let head: String = url.chars().take(max_chars - 1).collect();
    format!("{head}…")
}

// ============================================================
// 窗口 1：浏览器选择悬浮窗（Figma Frame 1.svg 层级与比例）
//   - 英文等宽使用 Cascadia Mono，中文提示/名称使用 Microsoft YaHei UI
//   - 悬停/选中行：胶囊底 #262626 + 序号/图标/名称三者同步放大
// ============================================================
struct PickerState {
    url: String,
    display_url: String,
    browsers: Vec<BrowserEntry>,
    selected: Option<usize>,
    hover_header: bool,
    copied_flash: bool,
    tracking_leave: bool,
    dpi: u32,
    pad_x: i32,
    pad_top: i32,
    pad_bottom: i32,
    header_h: i32,
    gap_after_header: i32,
    row_h: i32,
    pill_h: i32,
    width: i32,
    font_url: HFONT,
    font_copied: HFONT,
    font_index: HFONT,
    font_index_active: HFONT,
    font_name: HFONT,
    font_name_active: HFONT,
    font_name_cjk: HFONT,
    font_name_cjk_active: HFONT,
}

impl PickerState {
    fn scale(&self, px: i32) -> i32 {
        (px * self.dpi as i32 + 48) / 96
    }

    fn header_top(&self) -> i32 {
        self.pad_top
    }

    fn header_bottom(&self) -> i32 {
        self.pad_top + self.header_h
    }

    fn list_top(&self) -> i32 {
        self.header_bottom() + self.gap_after_header
    }

    fn total_height(&self) -> i32 {
        self.list_top() + (self.browsers.len().max(1) as i32) * self.row_h + self.pad_bottom
    }

    fn is_header_hit(&self, y: i32) -> bool {
        y >= self.header_top() && y < self.header_bottom()
    }

    fn row_at_y(&self, y: i32) -> Option<usize> {
        let top = self.list_top();
        if y < top {
            return None;
        }
        let idx = (y - top) / self.row_h;
        if idx >= 0 && (idx as usize) < self.browsers.len() {
            Some(idx as usize)
        } else {
            None
        }
    }

    fn release_fonts(&mut self) {
        for f in [
            &mut self.font_url,
            &mut self.font_copied,
            &mut self.font_index,
            &mut self.font_index_active,
            &mut self.font_name,
            &mut self.font_name_active,
            &mut self.font_name_cjk,
            &mut self.font_name_cjk_active,
        ] {
            delete_gdi_font(f);
        }
    }

    fn recalc_metrics(&mut self, dpi: u32) {
        self.dpi = dpi.max(96);
        self.width = self.scale(430);
        self.pad_x = self.scale(26);
        self.pad_top = self.scale(16);
        self.header_h = self.scale(42);
        self.gap_after_header = self.scale(14);
        self.row_h = self.scale(56);
        self.pill_h = self.scale(44);
        self.pad_bottom = self.scale(20);

        self.release_fonts();
        let d = self.dpi as i32;
        // Figma 1620px → 430px（×0.2654）：链接 48→13px，C! 64→17px，普通行 64→17px，悬停行 96→25px
        self.font_url = make_mono_font(d, 13, FW_NORMAL.0 as i32, true);
        self.font_copied = make_mono_font(d, 17, FW_NORMAL.0 as i32, true);
        self.font_index = make_mono_font(d, 17, FW_NORMAL.0 as i32, false);
        self.font_index_active = make_mono_font(d, 25, FW_MEDIUM.0 as i32, false);
        self.font_name = make_mono_font(d, 17, FW_NORMAL.0 as i32, false);
        self.font_name_active = make_mono_font(d, 25, FW_SEMIBOLD.0 as i32, false);
        self.font_name_cjk = make_cjk_font(d, 16, FW_NORMAL.0 as i32);
        self.font_name_cjk_active = make_cjk_font(d, 23, FW_SEMIBOLD.0 as i32);
    }
}

impl Drop for PickerState {
    fn drop(&mut self) {
        self.release_fonts();
        release_browser_icons(&mut self.browsers);
    }
}

unsafe extern "system" fn picker_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = unsafe { &*(lparam.0 as *const CREATESTRUCTW) };
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize) };
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) == WA_INACTIVE as usize {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if let Some(state) = unsafe { get_window_state::<PickerState>(hwnd) } {
                if !state.tracking_leave {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = unsafe { TrackMouseEvent(&mut tme) };
                    state.tracking_leave = true;
                }
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let new_hover_header = state.is_header_hit(y);
                let new_selected = state.row_at_y(y);
                let mut need_repaint = false;

                if state.hover_header != new_hover_header {
                    state.hover_header = new_hover_header;
                    need_repaint = true;
                }
                if state.selected != new_selected {
                    state.selected = new_selected;
                    need_repaint = true;
                }
                if new_selected.is_some() || new_hover_header {
                    unsafe {
                        let _ = LoadCursorW(HINSTANCE::default(), IDC_HAND);
                    }
                }
                if need_repaint {
                    paint_picker(hwnd, state);
                }
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            if let Some(state) = unsafe { get_window_state::<PickerState>(hwnd) } {
                state.tracking_leave = false;
                if state.hover_header || state.selected.is_some() {
                    state.hover_header = false;
                    state.selected = None;
                    paint_picker(hwnd, state);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            if let Some(state) = unsafe { get_window_state::<PickerState>(hwnd) } {
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                if state.is_header_hit(y) {
                    if copy_text_to_clipboard(hwnd, &state.url) {
                        state.copied_flash = true;
                        unsafe {
                            let _ = SetTimer(hwnd, TIMER_COPY_FEEDBACK, 800, None);
                        }
                        paint_picker(hwnd, state);
                    }
                } else if let Some(idx) = state.row_at_y(y) {
                    launch_browser(&state.browsers[idx], &state.url);
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                }
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_COPY_FEEDBACK {
                unsafe {
                    let _ = KillTimer(hwnd, TIMER_COPY_FEEDBACK);
                }
                if let Some(state) = unsafe { get_window_state::<PickerState>(hwnd) } {
                    state.copied_flash = false;
                    paint_picker(hwnd, state);
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if let Some(state) = unsafe { get_window_state::<PickerState>(hwnd) } {
                let vk = wparam.0 as u16;
                if vk == VK_ESCAPE.0 {
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                } else if vk == VK_UP.0 && !state.browsers.is_empty() {
                    state.selected = Some(match state.selected {
                        Some(0) | None => state.browsers.len() - 1,
                        Some(idx) => idx - 1,
                    });
                    paint_picker(hwnd, state);
                } else if vk == VK_DOWN.0 && !state.browsers.is_empty() {
                    state.selected = Some(match state.selected {
                        Some(idx) => (idx + 1) % state.browsers.len(),
                        None => 0,
                    });
                    paint_picker(hwnd, state);
                } else if vk == VK_RETURN.0 && !state.browsers.is_empty() {
                    let idx = state.selected.unwrap_or(0);
                    launch_browser(&state.browsers[idx], &state.url);
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                } else if (b'1' as u16..=b'9' as u16).contains(&vk) {
                    let idx = (vk - b'1' as u16) as usize;
                    if idx < state.browsers.len() {
                        launch_browser(&state.browsers[idx], &state.url);
                        unsafe {
                            let _ = DestroyWindow(hwnd);
                        }
                    }
                }
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            unsafe {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(hwnd, &mut ps);
                let _ = EndPaint(hwnd, &ps);
            }
            if let Some(state) = unsafe { get_window_state::<PickerState>(hwnd) } {
                paint_picker(hwnd, state);
            }
            LRESULT(0)
        }
        WM_RBUTTONDOWN => LRESULT(0),
        WM_RBUTTONUP => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe {
                let _ = KillTimer(hwnd, TIMER_COPY_FEEDBACK);
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn paint_picker(hwnd: HWND, state: &PickerState) {
    let w = state.width;
    let h = state.total_height();
    unsafe {
        let Some((mem_dc, mem_old, mem_bits, mem_len)) = create_bgra_dib(w, h) else {
            return;
        };
        let pixels = std::slice::from_raw_parts_mut(mem_bits, mem_len);
        // Figma image_f0b6fb.jpg：#000000 86%（alpha = 219）+ 96/1620 比例（25px）iOS 60% 平滑大圆角
        fill_squircle_bg(pixels, w, h, state.scale(25) as f32, 219);

        // ---------- 顶栏 hitbox（左红线：胶囊对齐 pad_x；右红线：文字对齐 pill_left） ----------
        let h_top = state.header_top();
        let h_bot = state.header_bottom();
        let num_col_w = state.scale(28);
        let pill_left = state.pad_x + num_col_w;
        let pill_right = w - state.pad_x;

        if state.hover_header || state.copied_flash {
            let hx = state.pad_x as f32;
            let hw = (pill_right - state.pad_x) as f32;
            let hh = (h_bot - h_top) as f32;
            fill_gradient_pill_aa(pixels, w, h, hx, h_top as f32, hw, hh, 56, 0);
        }

        let (url_text, url_color, url_font) = if state.copied_flash {
            ("C!", COL_TEXT, state.font_copied)
        } else if state.hover_header {
            (state.display_url.as_str(), COL_TEXT, state.font_url)
        } else {
            (state.display_url.as_str(), COL_MUTED, state.font_url)
        };
        let header_rc = RECT {
            left: pill_left,
            top: h_top,
            right: pill_right,
            bottom: h_bot,
        };
        draw_text_on_bgra(
            pixels,
            w,
            h,
            url_font,
            url_text,
            header_rc,
            url_color,
            (DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX).0,
        );

        // ---------- 列表区（list > hitbox_N，50 : 25 间距比例） ----------
        let list_top = state.list_top();
        let icon_normal = state.scale(24);
        let icon_active = state.scale(40);

        for (i, entry) in state.browsers.iter().enumerate() {
            let is_active = Some(i) == state.selected;
            let row_top = list_top + (i as i32) * state.row_h;
            let row_mid = row_top + state.row_h / 2;

            // 左侧序号：悬停/选中时同步放大并提亮
            let idx_rc = RECT {
                left: state.pad_x,
                top: row_top,
                right: pill_left,
                bottom: row_top + state.row_h,
            };
            let idx_label = if i < 9 { format!("{}", i + 1) } else { "·".to_string() };
            draw_text_on_bgra(
                pixels,
                w,
                h,
                if is_active {
                    state.font_index_active
                } else {
                    state.font_index
                },
                &idx_label,
                idx_rc,
                if is_active { COL_TEXT } else { COL_MUTED },
                (DT_LEFT | DT_VCENTER | DT_SINGLELINE).0,
            );

            // 选中/悬停胶囊背景（左→右渐隐半透明白，无描边）
            if is_active {
                let pt = (row_mid - state.pill_h / 2) as f32;
                let ph = state.pill_h as f32;
                let pw = (pill_right - pill_left) as f32;
                fill_gradient_pill_aa(pixels, w, h, pill_left as f32, pt, pw, ph, 56, 0);
            }

            // 高清图标：悬停/选中同步放大（24px → 40px），与浏览器名保持一致间距
            let icon_size = if is_active { icon_active } else { icon_normal };
            let icon_x = pill_left;
            let icon_y = row_mid - icon_size / 2;
            if !entry.icon.is_invalid() {
                draw_icon_on_bgra(pixels, w, h, entry.icon, icon_x, icon_y, icon_size);
            }

            // 英文浏览器名使用 JetBrains Mono → Consolas，含中文时固定使用 Microsoft YaHei UI
            let has_non_ascii = !entry.name.is_ascii();
            let font_use = match (is_active, has_non_ascii) {
                (true, true) => state.font_name_cjk_active,
                (false, true) => state.font_name_cjk,
                (true, false) => state.font_name_active,
                (false, false) => state.font_name,
            };
            let text_left = icon_x + icon_size + state.scale(7);
            let text_rc = RECT {
                left: text_left,
                top: row_top,
                right: pill_right - state.scale(14),
                bottom: row_top + state.row_h,
            };
            draw_text_on_bgra(
                pixels,
                w,
                h,
                font_use,
                &entry.name,
                text_rc,
                COL_TEXT,
                (DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX).0,
            );
        }

        let pt_src = POINT { x: 0, y: 0 };
        let size = SIZE { cx: w, cy: h };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let _ = UpdateLayeredWindow(
            hwnd,
            HDC::default(),
            None,
            Some(&size),
            mem_dc,
            Some(&pt_src),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        let bmp_obj = SelectObject(mem_dc, mem_old);
        let _ = DeleteObject(bmp_obj);
        let _ = DeleteDC(mem_dc);
    }
}

fn show_picker(url: String, cfg: &AppConfig) {
    let browsers = discover_browsers(cfg);
    if browsers.is_empty() {
        msg_box(
            APP_ID,
            "未检测到可用的浏览器。\n请检查同目录下的 browsersss.json，或确认本机已安装浏览器。",
            MB_OK | MB_ICONERROR,
        );
        return;
    }

    enable_per_monitor_dpi();
    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let class_w = to_wide(PICKER_CLASS_NAME);

    let wc = WNDCLASSW {
        lpfnWndProc: Some(picker_wnd_proc),
        hInstance: HINSTANCE(hinstance.0),
        hCursor: unsafe { LoadCursorW(HINSTANCE::default(), IDC_ARROW).unwrap_or_default() },
        lpszClassName: PCWSTR(class_w.as_ptr()),
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&wc);
    }

    let mut state = Box::new(PickerState {
        display_url: truncate_url(&url, cfg.max_url_chars),
        url,
        browsers,
        selected: None,
        hover_header: false,
        copied_flash: false,
        tracking_leave: false,
        dpi: 96,
        pad_x: 26,
        pad_top: 16,
        pad_bottom: 20,
        header_h: 42,
        gap_after_header: 14,
        row_h: 56,
        pill_h: 42,
        width: 430,
        font_url: HFONT::default(),
        font_copied: HFONT::default(),
        font_index: HFONT::default(),
        font_index_active: HFONT::default(),
        font_name: HFONT::default(),
        font_name_active: HFONT::default(),
        font_name_cjk: HFONT::default(),
        font_name_cjk_active: HFONT::default(),
    });
    state.recalc_metrics(96);

    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }

    let ex_style = if cfg.always_on_top {
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED
    } else {
        WS_EX_TOOLWINDOW | WS_EX_LAYERED
    };

    let state_ptr = Box::into_raw(state);
    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            PCWSTR(class_w.as_ptr()),
            PCWSTR(to_wide(APP_ID).as_ptr()),
            WS_POPUP,
            pt.x,
            pt.y,
            (*state_ptr).width,
            (*state_ptr).total_height(),
            HWND::default(),
            None,
            HINSTANCE(hinstance.0),
            Some(state_ptr as *const _),
        )
    };

    let Ok(hwnd) = hwnd else {
        unsafe { drop(Box::from_raw(state_ptr)) };
        return;
    };

    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        if dpi > 0 && dpi != (*state_ptr).dpi {
            (*state_ptr).recalc_metrics(dpi);
        }

        let w = (*state_ptr).width;
        let h = (*state_ptr).total_height();
        let (x, y) = clamp_to_monitor(pt, w, h, false);

        let _ = MoveWindow(hwnd, x, y, w, h, false);
        paint_picker(hwnd, &*state_ptr);
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(hwnd);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        drop(Box::from_raw(state_ptr));
    }
}

// ============================================================
// 窗口 2：双击 exe 启动的管理界面（中文微软雅黑 + 序号同步放大）
// ============================================================
const MANAGER_ITEMS: [&str; 3] = ["注册默认浏览器", "使用指南", "删除注册表"];

struct ManagerState {
    selected: Option<usize>,
    chosen_action: Option<usize>,
    tracking_leave: bool,
    dpi: u32,
    pad_x: i32,
    pad_top: i32,
    pad_bottom: i32,
    header_h: i32,
    gap_after_header: i32,
    row_h: i32,
    pill_h: i32,
    width: i32,
    font_header: HFONT,
    font_index: HFONT,
    font_index_active: HFONT,
    font_name: HFONT,
    font_name_active: HFONT,
}

impl ManagerState {
    fn scale(&self, px: i32) -> i32 {
        (px * self.dpi as i32 + 48) / 96
    }

    fn list_top(&self) -> i32 {
        self.pad_top + self.header_h + self.gap_after_header
    }

    fn total_height(&self) -> i32 {
        self.list_top() + (MANAGER_ITEMS.len() as i32) * self.row_h + self.pad_bottom
    }

    fn row_at_y(&self, y: i32) -> Option<usize> {
        let top = self.list_top();
        if y < top {
            return None;
        }
        let idx = (y - top) / self.row_h;
        if idx >= 0 && (idx as usize) < MANAGER_ITEMS.len() {
            Some(idx as usize)
        } else {
            None
        }
    }

    fn release_fonts(&mut self) {
        for f in [
            &mut self.font_header,
            &mut self.font_index,
            &mut self.font_index_active,
            &mut self.font_name,
            &mut self.font_name_active,
        ] {
            delete_gdi_font(f);
        }
    }

    fn recalc_metrics(&mut self, dpi: u32) {
        self.dpi = dpi.max(96);
        self.width = self.scale(420);
        self.pad_x = self.scale(26);
        self.pad_top = self.scale(16);
        self.header_h = self.scale(40);
        self.gap_after_header = self.scale(12);
        self.row_h = self.scale(54);
        self.pill_h = self.scale(44);
        self.pad_bottom = self.scale(20);

        self.release_fonts();
        let d = self.dpi as i32;
        self.font_header = make_mono_font(d, 13, FW_NORMAL.0 as i32, true);
        self.font_index = make_mono_font(d, 17, FW_NORMAL.0 as i32, false);
        self.font_index_active = make_mono_font(d, 25, FW_MEDIUM.0 as i32, false);
        self.font_name = make_cjk_font(d, 16, FW_NORMAL.0 as i32);
        self.font_name_active = make_cjk_font(d, 23, FW_SEMIBOLD.0 as i32);
    }
}

impl Drop for ManagerState {
    fn drop(&mut self) {
        self.release_fonts();
    }
}

unsafe extern "system" fn manager_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = unsafe { &*(lparam.0 as *const CREATESTRUCTW) };
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize) };
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) == WA_INACTIVE as usize {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if let Some(state) = unsafe { get_window_state::<ManagerState>(hwnd) } {
                if !state.tracking_leave {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = unsafe { TrackMouseEvent(&mut tme) };
                    state.tracking_leave = true;
                }
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let new_selected = state.row_at_y(y);
                if state.selected != new_selected {
                    state.selected = new_selected;
                    unsafe {
                        let _ = InvalidateRect(hwnd, None, false);
                    }
                }
                if new_selected.is_some() {
                    unsafe {
                        let _ = LoadCursorW(HINSTANCE::default(), IDC_HAND);
                    }
                }
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            if let Some(state) = unsafe { get_window_state::<ManagerState>(hwnd) } {
                state.tracking_leave = false;
                if state.selected.take().is_some() {
                    unsafe {
                        let _ = InvalidateRect(hwnd, None, false);
                    }
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            if let Some(state) = unsafe { get_window_state::<ManagerState>(hwnd) } {
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                if let Some(idx) = state.row_at_y(y) {
                    state.chosen_action = Some(idx);
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if let Some(state) = unsafe { get_window_state::<ManagerState>(hwnd) } {
                let vk = wparam.0 as u16;
                if vk == VK_ESCAPE.0 {
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                } else if vk == VK_UP.0 {
                    state.selected = Some(match state.selected {
                        Some(0) | None => MANAGER_ITEMS.len() - 1,
                        Some(idx) => idx - 1,
                    });
                    unsafe {
                        let _ = InvalidateRect(hwnd, None, false);
                    }
                } else if vk == VK_DOWN.0 {
                    state.selected = Some(match state.selected {
                        Some(idx) => (idx + 1) % MANAGER_ITEMS.len(),
                        None => 0,
                    });
                    unsafe {
                        let _ = InvalidateRect(hwnd, None, false);
                    }
                } else if vk == VK_RETURN.0 {
                    state.chosen_action = Some(state.selected.unwrap_or(0));
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                } else if (b'1' as u16..=b'3' as u16).contains(&vk) {
                    state.chosen_action = Some((vk - b'1' as u16) as usize);
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                }
            }
            LRESULT(0)
        }
        WM_PAINT => {
            if let Some(state) = unsafe { get_window_state::<ManagerState>(hwnd) } {
                paint_manager(hwnd, state);
            }
            LRESULT(0)
        }
        WM_RBUTTONDOWN => LRESULT(0),
        WM_RBUTTONUP => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn paint_manager(hwnd: HWND, state: &ManagerState) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let full_rc = RECT {
            left: 0,
            top: 0,
            right: state.width,
            bottom: state.total_height(),
        };

        let bg_brush = CreateSolidBrush(COL_BG);
        let pill_brush = CreateSolidBrush(COL_PILL);
        let pill_pen = CreatePen(PS_NULL, 0, COL_PILL);

        FillRect(hdc, &full_rc, bg_brush);
        SetBkMode(hdc, TRANSPARENT);

        let old_font = SelectObject(hdc, HGDIOBJ(state.font_header.0));
        SetTextColor(hdc, COL_MUTED);
        let mut header_rc = RECT {
            left: state.pad_x,
            top: state.pad_top,
            right: state.width - state.pad_x,
            bottom: state.pad_top + state.header_h,
        };
        let mut title_w = to_wide_no_nul("browsersss");
        DrawTextW(hdc, &mut title_w, &mut header_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

        let list_top = state.list_top();
        let num_col_w = state.scale(30);
        let pill_left = state.pad_x + num_col_w;
        let pill_right = state.width - state.pad_x;

        for (i, title) in MANAGER_ITEMS.iter().enumerate() {
            let is_active = Some(i) == state.selected;
            let row_top = list_top + (i as i32) * state.row_h;
            let row_mid = row_top + state.row_h / 2;

            SelectObject(
                hdc,
                HGDIOBJ(if is_active {
                    state.font_index_active.0
                } else {
                    state.font_index.0
                }),
            );
            SetTextColor(hdc, if is_active { COL_TEXT } else { COL_MUTED });
            let mut idx_rc = RECT {
                left: state.pad_x,
                top: row_top,
                right: pill_left,
                bottom: row_top + state.row_h,
            };
            let mut idx_w = to_wide_no_nul(&format!("{}", i + 1));
            DrawTextW(hdc, &mut idx_w, &mut idx_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

            if is_active {
                let pt = row_mid - state.pill_h / 2;
                let pb = pt + state.pill_h;
                let old_p = SelectObject(hdc, HGDIOBJ(pill_pen.0));
                let old_b = SelectObject(hdc, HGDIOBJ(pill_brush.0));
                let _ = RoundRect(hdc, pill_left, pt, pill_right, pb, state.pill_h, state.pill_h);
                SelectObject(hdc, old_b);
                SelectObject(hdc, old_p);
            }

            SelectObject(
                hdc,
                HGDIOBJ(if is_active {
                    state.font_name_active.0
                } else {
                    state.font_name.0
                }),
            );
            SetTextColor(hdc, COL_TEXT);
            let mut text_rc = RECT {
                left: pill_left + state.scale(18),
                top: row_top,
                right: pill_right - state.scale(14),
                bottom: row_top + state.row_h,
            };
            let mut name_w = to_wide_no_nul(title);
            DrawTextW(
                hdc,
                &mut name_w,
                &mut text_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }

        SelectObject(hdc, old_font);
        let _ = DeleteObject(HGDIOBJ(pill_pen.0));
        let _ = DeleteObject(HGDIOBJ(pill_brush.0));
        let _ = DeleteObject(HGDIOBJ(bg_brush.0));
        let _ = EndPaint(hwnd, &ps);
    }
}

fn show_manager() {
    enable_per_monitor_dpi();
    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let class_w = to_wide(MANAGER_CLASS_NAME);

    let wc = WNDCLASSW {
        lpfnWndProc: Some(manager_wnd_proc),
        hInstance: HINSTANCE(hinstance.0),
        hCursor: unsafe { LoadCursorW(HINSTANCE::default(), IDC_ARROW).unwrap_or_default() },
        lpszClassName: PCWSTR(class_w.as_ptr()),
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&wc);
    }

    let mut state = Box::new(ManagerState {
        selected: None,
        chosen_action: None,
        tracking_leave: false,
        dpi: 96,
        pad_x: 26,
        pad_top: 16,
        pad_bottom: 20,
        header_h: 40,
        gap_after_header: 12,
        row_h: 54,
        pill_h: 42,
        width: 420,
        font_header: HFONT::default(),
        font_index: HFONT::default(),
        font_index_active: HFONT::default(),
        font_name: HFONT::default(),
        font_name_active: HFONT::default(),
    });
    state.recalc_metrics(96);

    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }

    let state_ptr = Box::into_raw(state);
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            PCWSTR(class_w.as_ptr()),
            PCWSTR(to_wide(APP_ID).as_ptr()),
            WS_POPUP,
            0,
            0,
            (*state_ptr).width,
            (*state_ptr).total_height(),
            HWND::default(),
            None,
            HINSTANCE(hinstance.0),
            Some(state_ptr as *const _),
        )
    };

    let Ok(hwnd) = hwnd else {
        unsafe { drop(Box::from_raw(state_ptr)) };
        return;
    };

    apply_win11_round_corners(hwnd);

    let action = unsafe {
        let dpi = GetDpiForWindow(hwnd);
        if dpi > 0 && dpi != (*state_ptr).dpi {
            (*state_ptr).recalc_metrics(dpi);
        }

        let w = (*state_ptr).width;
        let h = (*state_ptr).total_height();
        let (x, y) = clamp_to_monitor(pt, w, h, true);

        let _ = MoveWindow(hwnd, x, y, w, h, true);
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(hwnd);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let boxed = Box::from_raw(state_ptr);
        boxed.chosen_action
    };

    match action {
        Some(0) => handle_register(),
        Some(1) => show_guide(),
        Some(2) => handle_unregister(),
        _ => {}
    }
}

// ============================================================
// 窗口 3：可滚动暗色「使用指南」窗口（微软雅黑，不再撑出屏幕）
// ============================================================
struct GuideState {
    text: String,
    scroll_y: i32,
    content_h: i32,
    dpi: u32,
    pad_x: i32,
    pad_y: i32,
    header_h: i32,
    width: i32,
    height: i32,
    font_title: HFONT,
    font_body: HFONT,
}

impl GuideState {
    fn scale(&self, px: i32) -> i32 {
        (px * self.dpi as i32 + 48) / 96
    }

    fn view_h(&self) -> i32 {
        (self.height - self.header_h - self.pad_y * 2).max(100)
    }

    fn max_scroll(&self) -> i32 {
        (self.content_h - self.view_h()).max(0)
    }

    fn clamp_scroll(&mut self) {
        self.scroll_y = self.scroll_y.clamp(0, self.max_scroll());
    }

    fn release_fonts(&mut self) {
        delete_gdi_font(&mut self.font_title);
        delete_gdi_font(&mut self.font_body);
    }

    fn recalc_metrics(&mut self, dpi: u32, max_h: i32) {
        self.dpi = dpi.max(96);
        self.pad_x = self.scale(26);
        self.pad_y = self.scale(18);
        self.header_h = self.scale(48);
        self.width = self.scale(560);
        self.height = self.scale(620).min(max_h);

        self.release_fonts();
        let d = self.dpi as i32;
        self.font_title = make_cjk_font(d, 25, FW_BOLD.0 as i32);
        self.font_body = make_cjk_font(d, 17, FW_NORMAL.0 as i32);
    }
}

impl Drop for GuideState {
    fn drop(&mut self) {
        self.release_fonts();
    }
}

unsafe extern "system" fn guide_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = unsafe { &*(lparam.0 as *const CREATESTRUCTW) };
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize) };
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) == WA_INACTIVE as usize {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            if let Some(state) = unsafe { get_window_state::<GuideState>(hwnd) } {
                let delta = ((wparam.0 >> 16) as i16) as i32;
                let step = state.scale(48);
                if delta > 0 {
                    state.scroll_y -= step;
                } else if delta < 0 {
                    state.scroll_y += step;
                }
                state.clamp_scroll();
                unsafe {
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if let Some(state) = unsafe { get_window_state::<GuideState>(hwnd) } {
                let vk = wparam.0 as u16;
                if vk == VK_ESCAPE.0 {
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                } else if vk == VK_UP.0 {
                    state.scroll_y -= state.scale(36);
                    state.clamp_scroll();
                    unsafe {
                        let _ = InvalidateRect(hwnd, None, false);
                    }
                } else if vk == VK_DOWN.0 {
                    state.scroll_y += state.scale(36);
                    state.clamp_scroll();
                    unsafe {
                        let _ = InvalidateRect(hwnd, None, false);
                    }
                } else if vk == VK_PRIOR.0 {
                    state.scroll_y -= state.view_h();
                    state.clamp_scroll();
                    unsafe {
                        let _ = InvalidateRect(hwnd, None, false);
                    }
                } else if vk == VK_NEXT.0 {
                    state.scroll_y += state.view_h();
                    state.clamp_scroll();
                    unsafe {
                        let _ = InvalidateRect(hwnd, None, false);
                    }
                }
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            if let Some(state) = unsafe { get_window_state::<GuideState>(hwnd) } {
                paint_guide(hwnd, state);
            }
            LRESULT(0)
        }
        WM_RBUTTONDOWN => LRESULT(0),
        WM_RBUTTONUP => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn paint_guide(hwnd: HWND, state: &mut GuideState) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let w = state.width;
        let h = state.height;
        let full_rc = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };

        // 双缓冲：先画到离屏位图，再一次性 BitBlt 上屏，彻底消除滚动闪烁
        let mem_dc = CreateCompatibleDC(hdc);
        let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
        let use_mem = !mem_dc.is_invalid() && !mem_bmp.is_invalid();
        let old_bmp = if use_mem {
            SelectObject(mem_dc, HGDIOBJ(mem_bmp.0))
        } else {
            HGDIOBJ::default()
        };
        let draw_dc = if use_mem { mem_dc } else { hdc };

        let bg_brush = CreateSolidBrush(COL_BG);
        let bar_brush = CreateSolidBrush(COL_SCROLLBAR);
        FillRect(draw_dc, &full_rc, bg_brush);
        SetBkMode(draw_dc, TRANSPARENT);

        // 计算正文总高度
        let text_w_px = w - state.pad_x * 2 - state.scale(10);
        let old_font = SelectObject(draw_dc, HGDIOBJ(state.font_body.0));
        let mut body_w = to_wide_no_nul(&state.text);
        let mut calc_rc = RECT {
            left: 0,
            top: 0,
            right: text_w_px,
            bottom: 0,
        };
        DrawTextW(
            draw_dc,
            &mut body_w,
            &mut calc_rc,
            DT_LEFT | DT_WORDBREAK | DT_NOPREFIX | DT_CALCRECT,
        );
        state.content_h = calc_rc.bottom;
        state.clamp_scroll();

        // 先画正文（按 scroll_y 偏移），再覆盖绘制顶部标题栏实现自然裁剪
        let body_top = state.header_h + state.pad_y - state.scroll_y;
        SetTextColor(draw_dc, COL_MUTED);
        let mut draw_rc = RECT {
            left: state.pad_x,
            top: body_top,
            right: state.pad_x + text_w_px,
            bottom: body_top + state.content_h,
        };
        DrawTextW(
            draw_dc,
            &mut body_w,
            &mut draw_rc,
            DT_LEFT | DT_WORDBREAK | DT_NOPREFIX,
        );

        // 顶部遮罩 + 标题
        let header_mask = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: state.header_h + state.pad_y / 2,
        };
        FillRect(draw_dc, &header_mask, bg_brush);

        SelectObject(draw_dc, HGDIOBJ(state.font_title.0));
        SetTextColor(draw_dc, COL_TEXT);
        let mut title_rc = RECT {
            left: state.pad_x,
            top: state.scale(8),
            right: w - state.pad_x,
            bottom: state.header_h + state.scale(4),
        };
        let mut title_w = to_wide_no_nul("browsersss 使用指南");
        DrawTextW(draw_dc, &mut title_w, &mut title_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

        // 底部留白遮罩
        let bot_mask = RECT {
            left: 0,
            top: h - state.pad_y,
            right: w,
            bottom: h,
        };
        FillRect(draw_dc, &bot_mask, bg_brush);

        // 若内容超出可视区，绘制右侧极细滚动条
        let max_s = state.max_scroll();
        if max_s > 0 {
            let track_top = state.header_h + state.pad_y;
            let track_h = state.view_h();
            let thumb_h = ((track_h as i64 * track_h as i64) / state.content_h as i64)
                .max(state.scale(28) as i64) as i32;
            let thumb_y = track_top + ((track_h - thumb_h) * state.scroll_y) / max_s;
            let thumb_x = w - state.scale(10);
            let thumb_rc = RECT {
                left: thumb_x,
                top: thumb_y,
                right: thumb_x + state.scale(4),
                bottom: thumb_y + thumb_h,
            };
            FillRect(draw_dc, &thumb_rc, bar_brush);
        }

        SelectObject(draw_dc, old_font);
        let _ = DeleteObject(HGDIOBJ(bar_brush.0));
        let _ = DeleteObject(HGDIOBJ(bg_brush.0));

        if use_mem {
            let _ = BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
            SelectObject(mem_dc, old_bmp);
        }
        if !mem_bmp.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(mem_bmp.0));
        }
        if !mem_dc.is_invalid() {
            let _ = DeleteDC(mem_dc);
        }
        let _ = EndPaint(hwnd, &ps);
    }
}

fn show_guide() {
    enable_per_monitor_dpi();
    let cfg_file = config_path()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| CONFIG_FILE_NAME.to_string());
    let text = format!("{GUIDE_TEXT}\n\n• 当前配置文件路径：{cfg_file}");

    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let class_w = to_wide(GUIDE_CLASS_NAME);
    let wc = WNDCLASSW {
        lpfnWndProc: Some(guide_wnd_proc),
        hInstance: HINSTANCE(hinstance.0),
        hCursor: unsafe { LoadCursorW(HINSTANCE::default(), IDC_ARROW).unwrap_or_default() },
        lpszClassName: PCWSTR(class_w.as_ptr()),
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&wc);
    }

    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    let monitor = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let max_h = if unsafe { GetMonitorInfoW(monitor, &mut mi) }.as_bool() {
        ((mi.rcWork.bottom - mi.rcWork.top) * 8) / 10
    } else {
        600
    };

    let mut state = Box::new(GuideState {
        text,
        scroll_y: 0,
        content_h: 0,
        dpi: 96,
        pad_x: 26,
        pad_y: 18,
        header_h: 48,
        width: 520,
        height: 580.min(max_h),
        font_title: HFONT::default(),
        font_body: HFONT::default(),
    });
    state.recalc_metrics(96, max_h);

    let state_ptr = Box::into_raw(state);
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            PCWSTR(class_w.as_ptr()),
            PCWSTR(to_wide("browsersss 使用指南").as_ptr()),
            WS_POPUP,
            0,
            0,
            (*state_ptr).width,
            (*state_ptr).height,
            HWND::default(),
            None,
            HINSTANCE(hinstance.0),
            Some(state_ptr as *const _),
        )
    };

    let Ok(hwnd) = hwnd else {
        unsafe { drop(Box::from_raw(state_ptr)) };
        return;
    };

    apply_win11_round_corners(hwnd);

    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        if dpi > 0 && dpi != (*state_ptr).dpi {
            (*state_ptr).recalc_metrics(dpi, max_h);
        }

        let w = (*state_ptr).width;
        let h = (*state_ptr).height;
        let (x, y) = clamp_to_monitor(pt, w, h, true);

        let _ = MoveWindow(hwnd, x, y, w, h, true);
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(hwnd);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        drop(Box::from_raw(state_ptr));
    }
}

// ============================================================
// 动作处理函数
// ============================================================
fn handle_register() {
    match register_app() {
        Ok(()) => {
            let choice = msg_box(
                APP_ID,
                "已注册 browsersss 到当前用户 HKCU。\n\n是否现在打开 Windows 11「默认应用」设置？",
                MB_YESNO | MB_ICONINFORMATION,
            );
            if choice == 6 {
                let op = to_wide("open");
                let uri = to_wide("ms-settings:defaultapps");
                unsafe {
                    let _ = ShellExecuteW(
                        HWND::default(),
                        PCWSTR(op.as_ptr()),
                        PCWSTR(uri.as_ptr()),
                        PCWSTR::null(),
                        PCWSTR::null(),
                        SW_SHOWNORMAL,
                    );
                }
            }
        }
        Err(e) => {
            msg_box(APP_ID, &format!("注册失败：\n{e}"), MB_OK | MB_ICONERROR);
        }
    }
}

fn handle_unregister() {
    unregister_app();
    msg_box(
        APP_ID,
        "已清除 browsersss 创建的全部 HKCU 注册表项。",
        MB_OK | MB_ICONINFORMATION,
    );
}

// ============================================================
// 程序入口
// ============================================================
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cfg = load_or_create_config();

    if args.is_empty() {
        show_manager();
        return;
    }

    match args[0].as_str() {
        "--register" => handle_register(),
        "--unregister" => handle_unregister(),
        "--guide" => show_guide(),
        "--list" => {
            let mut browsers = discover_browsers(&cfg);
            let body = if browsers.is_empty() {
                "未检测到可用浏览器。".to_string()
            } else {
                browsers
                    .iter()
                    .enumerate()
                    .map(|(i, b)| format!("{}. {} -> {}", i + 1, b.name, b.exe.display()))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            release_browser_icons(&mut browsers);
            msg_box("browsersss 已识别浏览器", &body, MB_OK | MB_ICONINFORMATION);
        }
        target => {
            show_picker(target.to_string(), &cfg);
        }
    }
}

use indicatif::{ProgressBar, ProgressStyle};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::env;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::fs;

// 缓存文件名常量：&str 是“字符串切片”（不可变借用，直接编进只读内存段）
const CACHE_FILE_NAME: &str = "ge-mu-info-list.json";

// env!() 在编译期读取 Cargo.toml 里的版本号；concat!() 在编译期直接拼成字符串常量（零运行时开销）。
// 以后升级版本只需要改 Cargo.toml 的 version，这里和 build.rs 都会自动同步。
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const APP_NAME: &str = concat!(
    "zqinfoss-",
    env!("CARGO_PKG_VERSION"),
    "-windows-amd64-portable"
);

// ============================================================
// 数据结构定义
// ============================================================

// #[derive(Serialize)] 会让 serde 自动生成“结构体 -> JSON”的转换代码。
// Option<String> 表示“可能有值（Some），也可能没有（None）”，替代其他语言的 null。
#[derive(Serialize)]
pub struct GameLinks {
    pub appid: u32,
    pub steamdb_url: String,
    pub hltb_url: Option<String>,
    pub query_method: String,
}

// ============================================================
// 辅助函数：路径、帮助信息与 URL 校验
// ============================================================

/// 获取默认缓存路径：<exe同级目录>/ge-mu-info-list.json
///
/// 返回 Option<PathBuf>：
/// - PathBuf 是“拥有所有权、可变”的路径类型（类似 String 之于 &str）。
/// - 函数体末尾的 `?` 操作符表示：如果是 None/Err 就立刻提前返回，否则解包继续往下执行。
/// - 这里故意不回退到当前工作目录，避免在其他位置留下未知文件。
fn get_default_cache_path() -> Option<PathBuf> {
    let exe_path = env::current_exe().ok()?; // Result 转 Option，失败直接返回 None
    let exe_dir = exe_path.parent()?;
    Some(exe_dir.join(CACHE_FILE_NAME))
}

/// 构造 GameLinks，避免在多处重复拼装 HLTB 链接
fn build_game_links(appid: u32, game_name: &str, query_method: &str) -> GameLinks {
    // urlencoding::encode 会把空格、特殊符号转成 %20 等安全 URL 字符
    let encoded_name = urlencoding::encode(game_name);
    GameLinks {
        appid,
        steamdb_url: format!("https://steamdb.info/app/{}/", appid),
        hltb_url: Some(format!("https://howlongtobeat.com/?q={}", encoded_name)),
        query_method: query_method.to_string(), // &str -> 拥有所有权的 String
    }
}

/// 打印简明易懂的帮助信息
fn print_help() {
    let cache_hint = match get_default_cache_path() {
        Some(p) => p.display().to_string(),
        None => format!("<exe目录>\\{}", CACHE_FILE_NAME),
    };

    // r#"..."# 是原始字符串字面量，里面不用反复转义引号和换行；
    // Rust 1.58+ 支持直接把变量名放进 {变量名} 里做格式化。
    println!(
        r#"{APP_NAME} (v{APP_VERSION})
给 Steam 游戏链接快速生成 SteamDB 和 HLTB 查询链接的小工具

直接怎么用：
  • 双击打开：进入交互窗口，粘贴 Steam 链接回车就能查；输入 ttt 退出。
  • 命令行查：{APP_NAME} <Steam游戏链接> [自定义缓存路径]
    （不填路径时，记录会存在程序旁边的 {cache_hint}）

管理本地记录（{CACHE_FILE_NAME}）：
  • {APP_NAME} cache list              看看存了哪些游戏
  • {APP_NAME} cache remove <appid>    删掉某一条记录
  • {APP_NAME} cache clear             直接删掉整个缓存文件

小提醒：
  • 除了上面这个缓存文件，程序不会在其他任何地方生成文件，exe 挪到哪都能直接用。
  • 如果链接里已经带了英文游戏名，根本不会读写缓存文件。

示例：
  {APP_NAME} "https://store.steampowered.com/app/282140/SOMA/"
  {APP_NAME} cache list"#
    );
}

/// 去掉协议头和查询/锚点后，严格确认域名为 store.steampowered.com
fn is_valid_steam_url(input: &str) -> bool {
    let trimmed = input.trim();
    // 链式调用：先尝试去掉 https://，不行再尝试去掉 http://，都没有就保持原样
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed);

    // 切掉 ?查询参数 和 #锚点
    let host_and_rest = without_scheme
        .split(['?', '#'])
        .next()
        .unwrap_or(without_scheme);

    // let Some(...) = ... else { ... } 是 Rust 的“条件解构提前返回”写法
    let Some((host, path)) = host_and_rest.split_once('/') else {
        return false;
    };

    let host_lower = host.to_ascii_lowercase();
    let path_lower = path.to_ascii_lowercase();

    host_lower == "store.steampowered.com"
        && (path_lower.starts_with("app/")
            || path_lower.starts_with("agecheck/app/")
            || path_lower.contains("/app/"))
}

/// 清理 URL 中的 slug：先解码已有百分号编码，再把下划线和连续空格折叠成单个空格
fn clean_slug(raw_slug: &str) -> String {
    // Cow<str>（写时复制）可能借用原字符串，也可能新分配；into_owned() 统一转成 String
    let decoded = urlencoding::decode(raw_slug)
        .map(|s| s.into_owned())
        .unwrap_or_else(|_| raw_slug.to_string());

    // 迭代器链式处理：分割 -> 过滤空段 -> 收集成 Vec -> 用空格拼回 String
    decoded
        .split(|c: char| c == '_' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// 判断游戏名是否包含中文、日文、韩文、西里尔等非拉丁文字
/// （保留拉丁带重音字符如 Pokémon / Brütal，不误伤 DirectSlug）
fn contains_non_latin_script(text: &str) -> bool {
    // .any(...) 会在遇到第一个返回 true 的字符时立刻短路返回。
    // matches! 宏用来判断某个值是否符合一串模式或 Unicode 码段区间。
    text.chars().any(|c| {
        matches!(
            c,
            '\u{3400}'..='\u{4DBF}' // CJK 扩展 A
            | '\u{4E00}'..='\u{9FFF}' // CJK 统一表意文字（中/日/韩汉字）
            | '\u{F900}'..='\u{FAFF}' // CJK 兼容汉字
            | '\u{3040}'..='\u{309F}' // 日语平假名
            | '\u{30A0}'..='\u{30FF}' // 日语片假名
            | '\u{31F0}'..='\u{31FF}' // 片假名语音扩展
            | '\u{FF65}'..='\u{FF9F}' // 半角片假名
            | '\u{1100}'..='\u{11FF}' // 韩文字母
            | '\u{3130}'..='\u{318F}' // 韩文兼容字母
            | '\u{AC00}'..='\u{D7AF}' // 韩文音节
            | '\u{0370}'..='\u{03FF}' // 希腊字母
            | '\u{0400}'..='\u{04FF}' // 西里尔字母（俄语等）
            | '\u{0590}'..='\u{05FF}' // 希伯来文
            | '\u{0600}'..='\u{06FF}' // 阿拉伯文
            | '\u{0900}'..='\u{097F}' // 天城文（印地语等）
            | '\u{0E00}'..='\u{0E7F}' // 泰文
        )
    })
}

// ============================================================
// 缓存读写函数（仅在写入时创建必要的父目录，读取绝不建目录）
// ============================================================

/// 参数 cache_path 使用借用类型 &Path（只读，不拿走调用者的所有权）
async fn load_cache(cache_path: &Path) -> HashMap<u32, String> {
    if !cache_path.exists() {
        return HashMap::new();
    }

    // .await 会把异步 I/O 交给 tokio 调度，不阻塞当前线程
    match fs::read_to_string(cache_path).await {
        Ok(data) => match serde_json::from_str::<HashMap<u32, String>>(&data) {
            Ok(map) => map,
            Err(e) => {
                eprintln!(
                    "⚠ 缓存文件 {} 内容已损坏（{}），将暂用空缓存。",
                    cache_path.display(),
                    e
                );
                HashMap::new()
            }
        },
        Err(e) => {
            eprintln!("⚠ 读取缓存文件 {} 失败：{}", cache_path.display(), e);
            HashMap::new()
        }
    }
}

async fn save_cache(cache_path: &Path, cache: &HashMap<u32, String>) {
    // 只有父目录非空且确实不存在时才创建，避免在当前目录做无意义调用
    if let Some(parent) = cache_path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            if let Err(e) = fs::create_dir_all(parent).await {
                eprintln!("⚠ 无法创建缓存目录 {}：{}", parent.display(), e);
                return;
            }
        }
    }

    if let Ok(data) = serde_json::to_string_pretty(cache) {
        if let Err(e) = fs::write(cache_path, data).await {
            eprintln!("⚠ 写入缓存文件 {} 失败：{}", cache_path.display(), e);
        }
    }
}

async fn remove_cache_file(cache_path: &Path) -> io::Result<()> {
    fs::remove_file(cache_path).await
}

// ============================================================
// 缓存管理命令处理
// ============================================================

/// 处理 cache list / remove / clear
/// cache 参数是 Option<&mut HashMap<...>>：
/// - 交互模式会传入 Some(&mut cache) 直接操作内存缓存
/// - 命令行单次调用传 None，内部按需从磁盘临时读取
async fn handle_cache_command(
    args: &[&str],
    cache_path: Option<&Path>,
    cache: Option<&mut HashMap<u32, String>>,
) {
    let Some(path) = cache_path else {
        eprintln!("无法确定 exe 所在目录，未操作本地缓存。");
        return;
    };

    if args.is_empty() {
        eprintln!("请指定要做的缓存操作：cache list | cache remove <appid> | cache clear");
        return;
    }

    match args[0] {
        "list" => {
            // 先声明 owned_cache 保证它的生命周期覆盖后面的借用 &owned_cache
            let owned_cache;
            let map = match cache {
                Some(m) => &*m, // &mut T 降级成只读借用 &T
                None => {
                    owned_cache = load_cache(path).await;
                    &owned_cache
                }
            };

            if map.is_empty() {
                println!("目前还没有保存任何记录。");
            } else {
                println!("已保存的记录 ({}):", path.display());
                // HashMap 遍历顺序是随机的，收集到 Vec 后按 appid 排序输出更好看
                let mut entries: Vec<_> = map.iter().collect();
                entries.sort_by_key(|(appid, _)| *appid);
                for (appid, name) in entries {
                    println!("  [{}] {}", appid, name);
                }
            }
        }
        "clear" => {
            if let Some(m) = cache {
                m.clear();
            }
            if path.exists() {
                match remove_cache_file(path).await {
                    Ok(_) => println!("✓ 已删除缓存文件 {}。", path.display()),
                    Err(e) => eprintln!("✗ 删除失败：{}", e),
                }
            } else {
                println!("缓存文件本来就不存在，不用删。");
            }
        }
        "remove" => {
            let Some(appid_str) = args.get(1) else {
                eprintln!("请提供要删除的 appid，例如：cache remove 282140");
                return;
            };
            let Ok(appid) = appid_str.parse::<u32>() else {
                eprintln!("appid 必须是纯数字。");
                return;
            };

            if !path.exists() {
                println!("目前还没有缓存文件，没找到 appid {}。", appid);
                return;
            }

            let mut owned_cache;
            let map = match cache {
                Some(m) => m,
                None => {
                    owned_cache = load_cache(path).await;
                    &mut owned_cache
                }
            };

            if map.remove(&appid).is_some() {
                // 删完最后一条时直接删除文件，避免留下只有 "{}" 的空文件
                if map.is_empty() {
                    match remove_cache_file(path).await {
                        Ok(_) => println!("✓ 已移除 appid {}，缓存已空并自动删除文件。", appid),
                        Err(e) => eprintln!("✗ 移除后删除空缓存文件失败：{}", e),
                    }
                } else {
                    save_cache(path, map).await;
                    println!("✓ 已移除 appid {}。", appid);
                }
            } else {
                println!("缓存里没有找到 appid {}。", appid);
            }
        }
        other => eprintln!("不认识的缓存操作：{}（支持 list / remove / clear）", other),
    }
}

// ============================================================
// Steam API 请求函数
// ============================================================

/// 询问用户是否重试网络请求
/// std::io::stdin().read_line 是阻塞操作，放进 spawn_blocking 避免卡住异步运行时
async fn ask_retry(progress_bar: &ProgressBar, message: String) -> bool {
    progress_bar.println(message);
    progress_bar.disable_steady_tick();

    let should_retry = tokio::task::spawn_blocking(|| {
        print!("是否重新尝试查询？(y/n): ");
        let _ = io::stdout().flush(); // stdout 有缓冲，用 flush 确保提示语立刻显示

        let stdin = io::stdin();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).is_ok() {
            let answer = line.trim().to_ascii_lowercase();
            return answer == "y" || answer == "yes";
        }
        false
    })
    .await
    .unwrap_or(false);

    progress_bar.enable_steady_tick(Duration::from_millis(80));
    should_retry
}

async fn fetch_name_from_steam(
    appid: u32,
    client: &reqwest::Client,
    progress_bar: &ProgressBar,
) -> Option<String> {
    // 加上 &l=english 强制 Steam 返回英文名，方便 HowLongToBeat 检索
    let url = format!(
        "https://store.steampowered.com/api/appdetails?appids={}&l=english",
        appid
    );

    loop {
        match client.get(&url).timeout(Duration::from_secs(5)).send().await {
            Ok(resp) => {
                if !resp.status().is_success() {
                    let msg = format!("⚠ Steam 返回异常状态码：{}", resp.status());
                    if ask_retry(progress_bar, msg).await {
                        tokio::time::sleep(Duration::from_millis(500)).await;
                        continue;
                    }
                    return None;
                }

                // 把响应体解析成动态 JSON 对象 serde_json::Value
                let json: Value = match resp.json().await {
                    Ok(v) => v,
                    Err(e) => {
                        progress_bar.println(format!("⚠ 解析 Steam 响应失败：{}", e));
                        return None;
                    }
                };

                let data_obj = json.get(appid.to_string())?;
                if data_obj.get("success")?.as_bool()? {
                    return data_obj["data"]["name"].as_str().map(|s| s.to_string());
                }
                return None;
            }
            Err(e) => {
                let msg = if e.is_timeout() {
                    "⚠ 请求超时（5 秒内未收到 Steam 响应）。".to_string()
                } else {
                    format!("⚠ 网络请求失败：{}", e)
                };

                if ask_retry(progress_bar, msg).await {
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    continue;
                }
                return None;
            }
        }
    }
}

// ============================================================
// 核心处理函数
// ============================================================

/// 返回 Result<GameLinks, String>：成功返回 Ok(结果)，失败返回 Err(中文错误说明)
pub async fn generate_links(
    steam_url: &str,
    cache_path: Option<&Path>,
    cache: &mut HashMap<u32, String>,
    client: &reqwest::Client,
    progress_bar: &ProgressBar,
) -> Result<GameLinks, String> {
    if !is_valid_steam_url(steam_url) {
        return Err(
            "无效输入：请粘贴形如 https://store.steampowered.com/app/<appid>/ 的 Steam 链接"
                .to_string(),
        );
    }

    progress_bar.set_message("正在解析 Steam URL...");

    // 同时去掉查询参数 ?... 和锚点 #...
    let clean_url = steam_url
        .trim()
        .split(['?', '#'])
        .next()
        .unwrap_or(steam_url);
    let parts: Vec<&str> = clean_url.split('/').filter(|p| !p.is_empty()).collect();

    // ok_or 把 Option 转换成 Result：None 时返回指定错误字符串
    let app_index = parts
        .iter()
        .position(|&p| p.eq_ignore_ascii_case("app"))
        .ok_or("无效输入：链接里没有找到 /app/ 路径段")?;

    let appid_str = parts
        .get(app_index + 1)
        .ok_or("URL 不完整：/app/ 后面缺少 appid")?;
    let appid: u32 = appid_str
        .parse()
        .map_err(|_| format!("无效的 appid：无法把 '{}' 解析成数字", appid_str))?;

    let raw_slug = parts.get(app_index + 2).copied().unwrap_or("");
    let cleaned_name = clean_slug(raw_slug);

    // 只有非空且不含中文/日文等非拉丁字符时，才直接拿 URL slug 拼 HLTB 链接
    if !cleaned_name.is_empty() {
        if !contains_non_latin_script(&cleaned_name) {
            progress_bar.set_message("✓ 直接从链接提取到游戏名");
            return Ok(build_game_links(appid, &cleaned_name, "DirectSlug"));
        }
        progress_bar.set_message("检测到非英文游戏名，改为查询英文名...");
    }

    progress_bar.set_message("正在查询本地记录...");
    if let Some(cached_name) = cache.get(&appid) {
        progress_bar.set_message("✓ 命中本地记录");
        return Ok(build_game_links(appid, cached_name, "LocalCache"));
    }

    progress_bar.set_message("正在请求 Steam API...");
    match fetch_name_from_steam(appid, client, progress_bar).await {
        Some(name) => {
            // clone() 会复制一份 String，这样 cache 和 build_game_links 各自持有独立数据
            cache.insert(appid, name.clone());
            if let Some(path) = cache_path {
                progress_bar.set_message("查询成功，正在写入缓存...");
                save_cache(path, cache).await;
            } else {
                progress_bar.println("⚠ 无法确定 exe 目录，本次结果未写入本地缓存。");
            }
            Ok(build_game_links(appid, &name, "NetworkNewCache"))
        }
        None => Ok(GameLinks {
            appid,
            steamdb_url: format!("https://steamdb.info/app/{}/", appid),
            hltb_url: None,
            query_method: "Failed".to_string(),
        }),
    }
}

// ============================================================
// 程序入口与运行模式
// ============================================================

fn build_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .expect("Failed to build HTTP client")
}

// #[tokio::main] 把 async fn main 展开成同步 main + 启动 Tokio 运行时。
// flavor = "current_thread" 表示使用轻量级单线程调度，适合小巧的 CLI 工具。
#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = env::args().collect();

    // 1. 无参数：双击进入交互模式
    if args.len() == 1 {
        run_interactive_mode().await;
        return;
    }

    // 2. 版本与帮助信息
    if args.len() == 2 && (args[1] == "--version" || args[1] == "-V") {
        println!("{} (v{})", APP_NAME, APP_VERSION);
        return;
    }
    if args.len() == 2 && (args[1] == "--help" || args[1] == "-h" || args[1] == "help") {
        print_help();
        return;
    }

    // 3. 缓存管理子命令
    if args[1] == "cache" {
        let sub_args: Vec<&str> = args[2..].iter().map(|s| s.as_str()).collect();
        let default_path = get_default_cache_path();
        handle_cache_command(&sub_args, default_path.as_deref(), None).await;
        return;
    }

    // 4. 单次命令行查询
    let cache_path = if args.len() == 2 {
        get_default_cache_path()
    } else if args.len() == 3 {
        Some(PathBuf::from(&args[2]))
    } else {
        eprintln!("参数太多了，输入 '{} --help' 看看怎么用。", APP_NAME);
        return;
    };

    let client = build_http_client();
    // as_deref() 把 Option<PathBuf> 转换成 Option<&Path>，不发生拷贝
    let mut cache = match cache_path.as_deref() {
        Some(path) => load_cache(path).await,
        None => HashMap::new(),
    };

    run_query(&args[1], cache_path.as_deref(), &mut cache, &client).await;
}

/// 执行单次查询
async fn run_query(
    steam_url: &str,
    cache_path: Option<&Path>,
    cache: &mut HashMap<u32, String>,
    client: &reqwest::Client,
) {
    let progress_bar = ProgressBar::new_spinner();
    progress_bar.set_style(
        ProgressStyle::with_template("{spinner} {msg}")
            .unwrap()
            .tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏"),
    );
    progress_bar.enable_steady_tick(Duration::from_millis(80));

    match generate_links(steam_url, cache_path, cache, client, &progress_bar).await {
        Ok(links) => {
            progress_bar.finish_with_message("✓ 处理完成");
            if let Ok(json_str) = serde_json::to_string_pretty(&links) {
                println!("\n{}", json_str);
            }
        }
        Err(e) => {
            progress_bar.finish_with_message("✗ 处理失败");
            eprintln!("\nError: {}", e);
        }
    }
}

/// 双击 exe 进入的交互循环（复用同一个 HTTP 客户端和内存缓存，减少连接与磁盘开销）
async fn run_interactive_mode() {
    println!("================================================");
    println!("  {} (v{})", APP_NAME, APP_VERSION);
    println!("  粘贴 Steam 链接即可查询");
    println!("  输入 help 查看用法");
    println!("  输入 setpath 更改缓存位置");
    println!("  输入 cache <list|remove|clear> 管理记录");
    println!("  输入 ttt 退出程序");
    println!("================================================\n");

    let client = build_http_client();
    let mut current_cache_path = get_default_cache_path();
    let mut cache = match current_cache_path.as_deref() {
        Some(path) => {
            println!("当前缓存文件：{}\n", path.display());
            load_cache(path).await
        }
        None => {
            println!("⚠ 无法确定 exe 所在目录，本次运行不会自动保存缓存。\n");
            HashMap::new()
        }
    };

    loop {
        print!("请输入指令或 URL: ");
        let _ = io::stdout().flush();

        let mut input = String::new();
        if io::stdin().read_line(&mut input).is_err() {
            eprintln!("读取输入失败，退出程序。");
            break;
        }
        let input = input.trim();

        if input.is_empty() {
            continue;
        }

        if input.eq_ignore_ascii_case("ttt") {
            break;
        }

        if input.eq_ignore_ascii_case("help") || input == "?" {
            print_help();
            println!();
            continue;
        }

        if input.eq_ignore_ascii_case("setpath") {
            print!("请输入新的缓存文件完整路径 (例如 D:\\ge-mu-info-list.json): ");
            let _ = io::stdout().flush();
            let mut path_input = String::new();
            if io::stdin().read_line(&mut path_input).is_err() {
                eprintln!("读取路径失败。\n");
                continue;
            }
            let new_path = path_input.trim();

            if !new_path.is_empty() {
                let pb = PathBuf::from(new_path);
                cache = load_cache(&pb).await;
                println!("✓ 缓存路径已更新为：{}\n", pb.display());
                current_cache_path = Some(pb);
            } else {
                println!("路径不能为空，保持原路径不变。\n");
            }
            continue;
        }

        let tokens: Vec<&str> = input.split_whitespace().collect();
        if tokens
            .first()
            .is_some_and(|t| t.eq_ignore_ascii_case("cache"))
        {
            handle_cache_command(
                &tokens[1..],
                current_cache_path.as_deref(),
                Some(&mut cache),
            )
            .await;
            println!();
            continue;
        }

        run_query(input, current_cache_path.as_deref(), &mut cache, &client).await;
        println!("\n-----------------------------\n");
    }
}

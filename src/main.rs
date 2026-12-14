use reqwest::{redirect::Policy, Client};
use std::env;
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PROBE_DEFAULT: &str = "http://connect.rom.miui.com/generate_204";
const INTERVAL_DAY: u64 = 30;
const INTERVAL_NIGHT: u64 = 300;
const NIGHT_START: u32 = 1;
const NIGHT_END: u32 = 6;
const TZ_OFFSET_HOURS: u32 = 8;

// ================= 配置 =================

struct Config {
    probe: String,
    target_ssid: String,
    gw_prefix: String,
    campus_host: String,
    user: String,
    pass: String,
    mobile: String,
    debug: bool,
}

impl Config {
    fn from_env() -> Self {
        let debug = env::var("DEBUG").map(|v| v == "1").unwrap_or(false);

        let mobile_env = env_or("MOBILE", "");
        let mobile = if !mobile_env.is_empty() {
            mobile_env
        } else {
            #[cfg(target_os = "android")]
            { "1".to_string() }
            #[cfg(not(target_os = "android"))]
            { "0".to_string() }
        };

        let cfg = Config {
            probe: env_or("PROBE_URL", PROBE_DEFAULT),
            target_ssid: env_or("TARGET_SSID", ""),
            gw_prefix: env_or("CAMPUS_GATEWAY_PREFIX", ""),
            campus_host: env_required("CAMPUS_AUTH_HOST"),
            user: env_required("CAMPUS_USER"),
            pass: env_required("CAMPUS_PASS"),
            mobile,
            debug,
        };

        #[cfg(target_os = "android")]
        if cfg.target_ssid.is_empty() {
            eprintln!("Android 端必须设置 TARGET_SSID");
            std::process::exit(1);
        }
        #[cfg(not(target_os = "android"))]
        if cfg.target_ssid.is_empty() && cfg.gw_prefix.is_empty() {
            eprintln!("桌面端必须至少设置 TARGET_SSID 或 CAMPUS_GATEWAY_PREFIX 之一");
            std::process::exit(1);
        }

        cfg
    }

    fn log(&self, msg: &str) {
        println!("[{}] {}", timestamp_hms(), msg);
    }

    fn dbg(&self, msg: &str) {
        if self.debug {
            println!("[{}] [DEBUG] {}", timestamp_hms(), msg);
        }
    }
}

fn env_or(key: &str, default: &str) -> String {
    env::var(key).unwrap_or_else(|_| default.to_string())
}

fn env_required(key: &str) -> String {
    env::var(key).unwrap_or_else(|_| {
        eprintln!("缺少环境变量: {key}");
        std::process::exit(1);
    })
}

fn timestamp_hms() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let local = secs + (TZ_OFFSET_HOURS as u64) * 3600;
    format!(
        "{:02}:{:02}:{:02}",
        (local / 3600) % 24,
        (local / 60) % 60,
        local % 60
    )
}

// ================= 平台相关：SSID =================

#[cfg(target_os = "android")]
fn current_ssid() -> Option<String> {
    // cmd wifi status 输出里 SSID 不在行首，形如：
    // WifiInfo: SSID: "ZUA-Student", BSSID: ...
    // 因此用 find 定位后再截到逗号/行尾
    let out = Command::new("cmd").args(["wifi", "status"]).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    for line in s.lines() {
        if let Some(idx) = line.find("SSID:") {
            let rest = &line[idx + 5..];
            let v = rest.split(',').next().unwrap_or(rest);
            let v = v.trim().trim_matches('"').trim();
            if !v.is_empty() && v != "<unknown ssid>" {
                return Some(v.to_string());
            }
        }
    }
    None
}

#[cfg(not(target_os = "android"))]
fn current_ssid() -> Option<String> {
    ssid::get_ssid()
}

// ================= 平台相关：默认网关 =================

#[cfg(target_os = "linux")]
fn default_gateway() -> Option<String> {
    let out = Command::new("sh")
        .arg("-c")
        .arg("ip route show default 2>/dev/null | awk '/default/ {print $3; exit}'")
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

#[cfg(target_os = "windows")]
fn default_gateway() -> Option<String> {
    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "(Get-NetRoute -DestinationPrefix '0.0.0.0/0' | Select-Object -First 1).NextHop",
        ])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

#[cfg(target_os = "macos")]
fn default_gateway() -> Option<String> {
    let out = Command::new("sh")
        .arg("-c")
        .arg("route -n get default 2>/dev/null | awk '/gateway:/ {print $2; exit}'")
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

#[cfg(target_os = "android")]
#[allow(dead_code)]
fn default_gateway() -> Option<String> {
    None
}

// ================= 门禁 =================

#[cfg(target_os = "android")]
fn network_ok(cfg: &Config) -> bool {
    match current_ssid() {
        Some(s) if s == cfg.target_ssid => {
            cfg.dbg(&format!("SSID 匹配: {s}"));
            true
        }
        Some(other) => {
            cfg.dbg(&format!("SSID 不匹配: {other}"));
            false
        }
        None => {
            cfg.dbg("SSID 未知");
            false
        }
    }
}

#[cfg(not(target_os = "android"))]
fn network_ok(cfg: &Config) -> bool {
    if !cfg.gw_prefix.is_empty() {
        if let Some(gw) = default_gateway() {
            cfg.dbg(&format!("默认网关: {gw}"));
            if gw.starts_with(&cfg.gw_prefix) {
                cfg.dbg("网关前缀匹配，放行");
                return true;
            }
        }
    }
    if !cfg.target_ssid.is_empty() {
        match current_ssid() {
            Some(s) if s == cfg.target_ssid => {
                cfg.dbg(&format!("SSID 匹配: {s}"));
                return true;
            }
            Some(other) => cfg.dbg(&format!("SSID 不匹配: {other}")),
            None => cfg.dbg("SSID 未知"),
        }
    }
    false
}

// ================= HTTP =================

fn build_client() -> Client {
    Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(10))
        .user_agent("Mozilla/5.0")
        .build()
        .unwrap()
}

async fn try_auth(client: &Client, cfg: &Config) {
    cfg.dbg(&format!("探测 {}", cfg.probe));
    let resp = match client.get(&cfg.probe).send().await {
        Ok(r) => r,
        Err(e) => {
            cfg.log(&format!("探测失败: {e}"));
            return;
        }
    };
    let code = resp.status().as_u16();
    cfg.dbg(&format!("探测状态码: {code}"));

    match code {
        204 => cfg.log("✅ 在线"),
        302 => {
            let loc = resp
                .headers()
                .get("Location")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            cfg.dbg(&format!("302 Location: {loc}"));
            if !loc.contains(&cfg.campus_host) {
                cfg.log(&format!("⚠️ 302 目标非校园网，拒绝 POST: {loc}"));
                return;
            }
            cfg.log(&format!("⚠️ 需要认证 -> {loc}"));
            login(client, cfg, loc).await;
        }
        other => cfg.log(&format!("探测返回 {other}，忽略本轮")),
    }
}

async fn login(client: &Client, cfg: &Config, auth_url: &str) {
    let form = [
        ("hostIp", "http://127.0.0.1:8082/"),
        ("loginType", ""),
        ("auth_type", "0"),
        ("isBindMac1", "0"),
        ("pageid", "5"),
        ("templatetype", "1"),
        ("listbindmac", "0"),
        ("recordmac", "0"),
        ("isRemind", "0"),
        ("loginTimes", ""),
        ("groupId", ""),
        ("echostr", ""),
        ("isautoauth", "1"),
        ("mobile", cfg.mobile.as_str()),
        ("userId", cfg.user.as_str()),
        ("passwd", cfg.pass.as_str()),
    ];

    let resp = match client.post(auth_url).form(&form).send().await {
        Ok(r) => r,
        Err(e) => {
            cfg.log(&format!("认证请求失败: {e}"));
            return;
        }
    };
    let status = resp.status().as_u16();
    let body = resp.text().await.unwrap_or_default();

    if body.contains("auth_success") {
        cfg.log("✅ 认证成功");
        return;
    }

    cfg.log(&format!("❌ 认证失败 (status={status})"));
    if cfg.debug {
        cfg.dbg(&format!("错误信息: {}", extract_err(&body)));
        let snippet: String = body.chars().take(200).collect();
        cfg.dbg(&format!("响应片段: {snippet:?}"));
    }
}

fn extract_err(body: &str) -> String {
    if let Some(idx) = body.find("id=\"errMessage\"") {
        let rest = &body[idx..];
        if let Some(vidx) = rest.find("value=\"") {
            let after = &rest[vidx + 7..];
            if let Some(end) = after.find('"') {
                return after[..end].to_string();
            }
        }
    }
    "<未找到>".to_string()
}

// ================= 半夜降频 =================

fn is_night() -> bool {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let local = secs + (TZ_OFFSET_HOURS as u64) * 3600;
    let hour = ((local / 3600) % 24) as u32;
    hour >= NIGHT_START && hour < NIGHT_END
}

// ================= main =================

#[tokio::main]
async fn main() {
    let cfg = Config::from_env();
    cfg.log(&format!(
        "启动 target_ssid={:?} gw_prefix={:?} campus_host={} mobile={} debug={}",
        cfg.target_ssid, cfg.gw_prefix, cfg.campus_host, cfg.mobile, cfg.debug
    ));

    let client = build_client();
    loop {
        if network_ok(&cfg) {
            try_auth(&client, &cfg).await;
        } else {
            cfg.dbg("门禁未通过，跳过探测");
        }
        let interval = if is_night() { INTERVAL_NIGHT } else { INTERVAL_DAY };
        cfg.dbg(&format!("下一轮 {interval}s 后"));
        tokio::time::sleep(Duration::from_secs(interval)).await;
    }
}
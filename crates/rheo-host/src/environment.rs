//! Observed answers about the local host.
//!
//! General-purpose questions such as "what is my current operating system?"
//! or "what time is it?" are answered from the same deterministic host facts
//! everywhere: OpenAI chat, CLI `ask`, and MCP `ask`. These are local
//! observations, never library passages or model guesses.

use std::env;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Answer a precise local-environment question from host state.
///
/// Recognition is deliberately narrow: a question about another place or time
/// ("what time is it in Tokyo?", "what is an operating system?") returns `None`
/// so the normal document/tool path keeps ownership.
pub fn answer(question: &str, root: Option<&Path>) -> Option<String> {
    let q = normalize(question);
    let mut lines = Vec::new();

    if asks_os(&q) {
        let os = os_pretty_name();
        let kernel = kernel_release();
        let arch = env::consts::ARCH;
        lines.push(format!("operating system: {os}"));
        lines.push(format!("kernel: {kernel} ({arch})"));
    }
    if asks_kernel(&q) && !asks_os(&q) {
        lines.push(format!(
            "kernel: {} ({})",
            kernel_release(),
            env::consts::ARCH
        ));
    }
    if asks_cwd(&q) {
        let path = root
            .map(Path::to_path_buf)
            .or_else(|| env::current_dir().ok())?;
        let path = path.canonicalize().unwrap_or(path);
        lines.push(format!("current directory: {}", path.display()));
    }
    if asks_hostname(&q) {
        let host = hostname()?;
        lines.push(format!("hostname: {host}"));
    }
    if asks_user(&q) {
        let user = env_nonempty("USER").or_else(|| env_nonempty("LOGNAME"))?;
        lines.push(format!("user: {user}"));
    }
    if asks_home(&q) {
        let home = env_nonempty("HOME")?;
        lines.push(format!("home directory: {home}"));
    }
    if asks_shell(&q) {
        let shell = env_nonempty("SHELL")?;
        lines.push(format!("shell: {shell}"));
    }
    if asks_cpu(&q) {
        let model = cpu_model();
        let cores = std::thread::available_parallelism()
            .map(|count| count.get())
            .unwrap_or(1);
        lines.push(match model {
            Some(model) => format!(
                "cpu: {model} ({}, {cores} logical cores)",
                env::consts::ARCH
            ),
            None => format!("cpu: {} ({cores} logical cores)", env::consts::ARCH),
        });
    }
    if asks_memory(&q) {
        let total = mem_total_kib()?;
        let available = mem_available_kib();
        let gib = |kib: u64| kib as f64 / 1024.0 / 1024.0;
        lines.push(match available {
            Some(available) => format!(
                "memory: {:.1} GiB total ({:.1} GiB available)",
                gib(total),
                gib(available)
            ),
            None => format!("memory: {:.1} GiB total", gib(total)),
        });
    }
    let wants_time = asks_time(&q);
    let wants_date = asks_date(&q);
    if wants_time || wants_date {
        let local = local_now()?;
        match (wants_date, wants_time) {
            (true, true) => {
                lines.push(format!("date: {}", local.date));
                lines.push(format!("time: {}", local.time));
            }
            (true, false) => lines.push(format!("date: {}", local.date)),
            (false, true) => lines.push(format!("time: {}", local.time)),
            (false, false) => {}
        }
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

fn normalize(question: &str) -> String {
    let mut q = question
        .trim()
        .trim_end_matches(['?', '.', '!'])
        .to_ascii_lowercase()
        .replace(['\'', '\u{2019}'], "");
    for prefix in [
        "can you tell me ",
        "could you tell me ",
        "would you tell me ",
        "please tell me ",
        "please ",
        "tell me ",
    ] {
        if let Some(rest) = q.strip_prefix(prefix) {
            q = rest.trim().to_string();
            break;
        }
    }
    q.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn asks_os(q: &str) -> bool {
    let mentions_os = q.contains("operating system")
        || q.split(|ch: char| !ch.is_alphanumeric())
            .any(|word| word == "os");
    mentions_os
        && (q.contains("my ")
            || q.contains(" my")
            || q.contains("current")
            || q.contains("am i")
            || q.contains("this machine")
            || q.contains("this computer")
            || q.contains("your operating system")
            || q.starts_with("what operating system")
            || q.starts_with("which operating system")
            || q.starts_with("what os")
            || q.starts_with("which os"))
}

fn asks_kernel(q: &str) -> bool {
    q.contains("kernel")
        && (q.contains("my ")
            || q.contains("current")
            || q.contains("this machine")
            || q.contains("this computer")
            || q.starts_with("what kernel")
            || q.starts_with("which kernel"))
}

fn asks_cwd(q: &str) -> bool {
    q == "where am i"
        || q.contains("current working directory")
        || q.contains("current directory")
        || q.contains("working directory")
        || q.contains("current folder")
        || q.contains("what directory am i in")
        || q.contains("what folder am i in")
}

fn asks_hostname(q: &str) -> bool {
    q.contains("hostname")
        || q.contains("host name")
        || q.contains("computer name")
        || q.contains("machine name")
}

fn asks_user(q: &str) -> bool {
    q == "who am i"
        || q.contains("whoami")
        || q.contains("my username")
        || q.contains("my user name")
        || q.contains("current user")
        || q.contains("what user am i")
        || q.contains("which user am i")
        || (q.contains("my user")
            && !q.contains("interface")
            && !q.contains("experience")
            && (q.ends_with("user") || q.contains("user id")))
}

fn asks_home(q: &str) -> bool {
    q.contains("home directory") || q.contains("home dir") || q.contains("home folder")
}

fn asks_shell(q: &str) -> bool {
    q.contains("shell")
        && (q.contains("my ")
            || q.contains("my shell")
            || q.contains("current shell")
            || q.contains("am i using")
            || q.contains("default shell"))
}

fn asks_cpu(q: &str) -> bool {
    (q.contains("cpu") || q.contains("processor"))
        && (q.contains("my ")
            || q.contains("this machine")
            || q.contains("this computer")
            || q.contains("do i have")
            || q.contains("current cpu"))
}

fn asks_memory(q: &str) -> bool {
    (q.contains("ram") || q.contains("memory"))
        && (q.contains("how much")
            || q.contains("my ")
            || q.contains("this machine")
            || q.contains("this computer"))
        && !q.contains("in ")
}

fn asks_time(q: &str) -> bool {
    let local = q == "what time is it"
        || q == "what time is it now"
        || q == "what is the time"
        || q == "what is the time now"
        || q == "whats the time"
        || q == "current time"
        || q == "what is the current time"
        || q == "what is my current time"
        || q == "date and time"
        || q == "what is the date and time"
        || q == "what is the time and date";
    local || (q.contains("date and time") && !has_place(q))
}

fn asks_date(q: &str) -> bool {
    let local = q == "what is the date"
        || q == "what is todays date"
        || q == "what day is it"
        || q == "what day is today"
        || q == "current date"
        || q == "what is the current date"
        || q == "what is my current date"
        || q == "what is the date today"
        || q == "whats the date"
        || q == "what is the date and time"
        || q == "what is the time and date";
    local || (q.contains("date and time") && !has_place(q))
}

fn has_place(q: &str) -> bool {
    q.contains(" in ") || q.contains(" at ")
}

fn env_nonempty(name: &str) -> Option<String> {
    env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn os_pretty_name() -> String {
    if let Ok(text) = fs::read_to_string("/etc/os-release") {
        for line in text.lines() {
            if let Some(value) = line.strip_prefix("PRETTY_NAME=") {
                let value = value.trim().trim_matches('"').trim();
                if !value.is_empty() {
                    return value.to_string();
                }
            }
        }
    }
    let os = env::consts::OS;
    let mut chars = os.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
        None => "unknown".to_string(),
    }
}

fn kernel_release() -> String {
    fs::read_to_string("/proc/sys/kernel/osrelease")
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| env::consts::OS.to_string())
}

fn hostname() -> Option<String> {
    fs::read_to_string("/proc/sys/kernel/hostname")
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
        .or_else(|| env_nonempty("HOSTNAME"))
}

fn cpu_model() -> Option<String> {
    let text = fs::read_to_string("/proc/cpuinfo").ok()?;
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if matches!(key.trim(), "model name" | "Hardware" | "Processor") {
            let value = value.trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn mem_total_kib() -> Option<u64> {
    meminfo_field("MemTotal:")
}

fn mem_available_kib() -> Option<u64> {
    meminfo_field("MemAvailable:")
}

fn meminfo_field(field: &str) -> Option<u64> {
    let text = fs::read_to_string("/proc/meminfo").ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix(field) {
            return rest
                .split_whitespace()
                .next()
                .and_then(|value| value.parse::<u64>().ok());
        }
    }
    None
}

struct LocalNow {
    date: String,
    time: String,
}

fn local_now() -> Option<LocalNow> {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    let timestamp = seconds as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let result = unsafe { libc::localtime_r(&timestamp, &mut tm) };
    if result.is_null() {
        return None;
    }
    const WEEKDAYS: [&str; 7] = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ];
    let weekday = WEEKDAYS
        .get(tm.tm_wday.max(0) as usize % 7)
        .copied()
        .unwrap_or("Unknown");
    let date = format!(
        "{:04}-{:02}-{:02} ({weekday})",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday
    );
    let time = format!(
        "{:02}:{:02}:{:02} local time",
        tm.tm_hour, tm.tm_min, tm.tm_sec
    );
    Some(LocalNow { date, time })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_environment_questions_are_observed_not_library_queries() {
        let root = Path::new("/tmp");
        let os = answer("what is my current operating system?", Some(root)).expect("os");
        assert!(os.contains("operating system:"), "{os}");
        assert!(os.contains("kernel:"), "{os}");
        let cwd = answer("what is my current working directory?", Some(root)).expect("cwd");
        assert!(cwd.starts_with("current directory: /"), "{cwd}");
        let host = answer("what is my hostname?", Some(root)).expect("hostname");
        assert!(host.starts_with("hostname: "), "{host}");
        let time = answer("what time is it?", Some(root)).expect("time");
        assert!(
            time.starts_with("time: ") && time.ends_with(" local time"),
            "{time}"
        );
        let date = answer("what is today's date?", Some(root)).expect("date");
        assert!(date.starts_with("date: "), "{date}");
        let short_os = answer("what is my OS?", Some(root)).expect("short os");
        assert!(short_os.contains("operating system:"), "{short_os}");
        let current_os = answer("what is my current OS?", Some(root)).expect("current os");
        assert!(current_os.contains("operating system:"), "{current_os}");
        let kernel = answer("what is my kernel?", Some(root)).expect("kernel");
        assert!(kernel.starts_with("kernel: "), "{kernel}");
        let user = answer("what is my user?", Some(root)).expect("user");
        assert!(user.starts_with("user: "), "{user}");
        let combined =
            answer("what OS am I on and what is my shell?", Some(root)).expect("combined");
        assert!(combined.contains("operating system:"), "{combined}");
        assert!(combined.contains("shell:"), "{combined}");
        assert!(answer("what is an operating system?", Some(root)).is_none());
        assert!(answer("what is a user interface?", Some(root)).is_none());
        assert!(answer("what time is it in Tokyo?", Some(root)).is_none());
        assert!(answer("what is a closure in Rust?", Some(root)).is_none());
    }
}

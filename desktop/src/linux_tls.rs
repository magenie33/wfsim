//! glibc assigns static TLS at exec. The signed engine loads after WebKit,
//! and its initial-exec allocator needs space for the library's whole TLS block.
const KEY: &str = "glibc.rtld.optional_static_tls=";
const RESERVE: usize = 16 * 1024;

fn adjusted(current: &str) -> Option<String> {
    let mut entries = Vec::new();
    let mut last = None;
    for item in current.split(':').filter(|s| !s.is_empty()) {
        if let Some(size) = item.strip_prefix(KEY) {
            last = size.parse::<usize>().ok();
        } else {
            entries.push(item);
        }
    }
    if last.is_some_and(|n| n >= RESERVE) {
        return None;
    }
    let setting = format!("{KEY}{RESERVE}");
    entries.push(&setting);
    Some(entries.join(":"))
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub fn reserve() {
    use std::os::unix::process::CommandExt;
    const RESTARTED: &str = "WFSIM_ENGINE_TLS_READY";
    if std::env::var_os(RESTARTED).is_some() {
        return;
    }
    let current = std::env::var("GLIBC_TUNABLES").unwrap_or_default();
    let Some(tunables) = adjusted(&current) else {
        return;
    };
    // Re-enter the extracted binary once, before opening the data directory,
    // acquiring the instance lock or starting application threads.
    let error = std::process::Command::new("/proc/self/exe")
        .args(std::env::args_os().skip(1))
        .env("GLIBC_TUNABLES", tunables)
        .env(RESTARTED, "1")
        .exec();
    eprintln!("could not reserve native engine TLS: {error}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_other_tunables_and_larger_reserves() {
        let plain = "glibc.malloc.arena_max=2";
        let required = format!("{KEY}{RESERVE}");
        assert_eq!(adjusted(""), Some(required.clone()));
        assert_eq!(
            adjusted(&format!("{KEY}512:{plain}")),
            Some(format!("{plain}:{required}"))
        );
        assert_eq!(adjusted(&required), None);
        assert_eq!(adjusted(&format!("{plain}:{KEY}65536")), None);
    }
}

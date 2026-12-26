//! What this person's ssh config makes of the names in a team's session (TEAM-001, review M5): `db1` may be another host here
//! than on the computer of whoever shared it. `ssh -G` says so without connecting; a second run without any config says what
//! the name means by itself.

use myxterm_l10n::tr;
use myxterm_sessions::{Entry, Kind};
use myxterm_spawn_lock::SpawnAlone as _;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// For all names of one session together.
const LIMIT: Duration = Duration::from_secs(5);
/// Hosts on the way that are asked about.
const MAX_NAMES: usize = 6;
/// `ssh -G` prints far less, and a pipe holds as much without anybody reading.
const MAX_ANSWER: usize = 60 << 10;

/// What the config says about one name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Resolved {
    pub host: String,
    pub port: String,
    pub user: String,
    /// `ProxyJump` or `ProxyCommand`.
    pub through: Option<String>,
}

fn parse(text: &str) -> Option<Resolved> {
    let mut r = Resolved::default();
    for (k, v) in text.lines().filter_map(|l| l.split_once(' ')) {
        match k {
            "hostname" => v.clone_into(&mut r.host),
            "port" => v.clone_into(&mut r.port),
            "user" => v.clone_into(&mut r.user),
            "proxyjump" | "proxycommand" if v != "none" => r.through = Some(v.to_owned()),
            _ => {}
        }
    }
    (!r.host.is_empty() && !r.port.is_empty()).then_some(r)
}

/// `None`: ssh didn't answer. `config`: `-F` with this file.
fn ask(ssh: &str, host: &str, config: Option<&str>, until: Instant) -> Option<Resolved> {
    let mut cmd = Command::new(ssh);
    if let Some(f) = config {
        cmd.args(["-F", f]);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    let mut child = (cmd.args(["-G", "--", host]))
        .env_remove("BW_SESSION")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn_alone()
        .ok()?;
    loop {
        match child.try_wait() {
            Ok(Some(s)) => {
                let out = child.wait_with_output().ok()?.stdout;
                return (s.success() && out.len() <= MAX_ANSWER)
                    .then(|| parse(&String::from_utf8_lossy(&out)))?;
            }
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(15)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

/// The host names a session connects to, in the order of the way, each once.
fn names(e: &Entry) -> Vec<String> {
    let mut out = Vec::new();
    if !matches!(e.kind, Kind::Ssh | Kind::Mosh) {
        return out;
    }
    let hops = e.jump.as_deref().unwrap_or_default().split(',');
    let hops = hops.filter_map(|h| crate::connect::parse_destination(h.trim()).ok());
    for h in hops.map(|(_, h, _)| h).chain([e.host.clone()]) {
        // ssh refuses the others itself; nothing odd is handed to a `Match exec` of the config before the person says yes.
        if crate::connect::valid_host(&h) && !out.contains(&h) {
            out.push(h);
        }
    }
    out.truncate(MAX_NAMES);
    out
}

/// One name of a session that the config sends elsewhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Rewritten {
    pub name: String,
    pub to: Resolved,
    pub host: bool,
    pub port: bool,
}

/// When ssh couldn't be asked: nothing is changed where this person has no config at all, else nobody knows.
pub(crate) fn nothing() -> Option<Vec<Rewritten>> {
    let own = myxterm_paths::home_dir()?.join(".ssh").join("config");
    matches!(own.try_exists(), Ok(false)).then(Vec::new)
}

/// Which names of `e` the ssh config changes. `None`: ssh couldn't be asked. Runs processes: off the interface's thread.
pub(crate) fn rewritten(e: &Entry, config: Option<&str>) -> Option<Vec<Rewritten>> {
    rewritten_by(&crate::platform::ssh_program(), e, config)
}

fn rewritten_by(ssh: &str, e: &Entry, config: Option<&str>) -> Option<Vec<Rewritten>> {
    let until = Instant::now() + LIMIT;
    let mut out = Vec::new();
    for name in names(e) {
        let with = ask(ssh, &name, config, until)?;
        let bare = ask(ssh, &name, Some("none"), until)?;
        let host = !with.host.eq_ignore_ascii_case(&bare.host);
        // A port of the session's own is stronger than the config's.
        let own_port = name == e.host && e.port.is_some();
        let port = with.port != bare.port && !own_port;
        if host || port || with.through != bare.through {
            out.push(Rewritten {
                name,
                to: with,
                host,
                port,
            });
        }
    }
    Some(out)
}

/// "Your ssh config sends db1 to 192.0.2.7." for the question.
pub(crate) fn words(r: &Rewritten) -> String {
    let plain = |s: &str| myxterm_sync::names::plain(s, 200);
    let to = match (r.host, r.port) {
        (_, true) => format!("{}:{}", plain(&r.to.host), plain(&r.to.port)),
        _ => plain(&r.to.host),
    };
    let name = plain(&r.name);
    match &r.to.through {
        Some(t) => tr!(
            safety,
            "Your ssh config changes {name}: it leads to {host}, through {way}.",
            name = name,
            host = to,
            way = plain(t)
        ),
        None => tr!(
            safety,
            "Your ssh config changes {name}: it leads to {host}.",
            name = name,
            host = to
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ssh() -> Option<&'static str> {
        std::path::Path::new("/usr/bin/ssh")
            .exists()
            .then_some("/usr/bin/ssh")
    }

    fn session(host: &str) -> Entry {
        Entry {
            name: "db".into(),
            host: host.into(),
            ..Entry::default()
        }
    }

    /// REG-296: a name that this person's config knows is said before the first connection.
    #[test]
    fn a_name_the_config_knows_is_said() {
        let Some(ssh) = ssh() else { return };
        let dir = std::env::temp_dir().join(format!("myxterm-team-cfg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config");
        let text = "Host db1\n  HostName 192.0.2.7\n  Port 2222\nHost gate\n  ProxyJump other.example\nHost *\n  ForwardAgent yes\n";
        std::fs::write(&file, text).unwrap();
        let f = file.to_str();

        let r = rewritten_by(ssh, &session("db1"), f).unwrap();
        assert_eq!(r.len(), 1);
        assert!(r[0].host && r[0].port);
        assert_eq!(
            words(&r[0]),
            "Your ssh config changes db1: it leads to 192.0.2.7:2222."
        );
        // The session's own port wins over the config's.
        let own = Entry {
            port: Some(22),
            ..session("db1")
        };
        assert!(!rewritten_by(ssh, &own, f).unwrap()[0].port);
        // A jump host is looked at as well.
        let via = Entry {
            jump: Some("ops@gate:2200".into()),
            ..session("db2")
        };
        let r = rewritten_by(ssh, &via, f).unwrap();
        assert_eq!((r.len(), r[0].name.as_str()), (1, "gate"));
        assert!(words(&r[0]).contains("through other.example"), "{r:?}");
        assert_eq!(rewritten_by(ssh, &session("db2"), f), Some(Vec::new()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nothing_odd_is_handed_to_ssh() {
        for h in ["-oProxyCommand=x", "a$(id)", "a b", "", "a;b"] {
            assert_eq!(names(&session(h)), Vec::<String>::new(), "{h}");
        }
        let mut rdp = session("db1");
        rdp.kind = Kind::Rdp;
        assert!(names(&rdp).is_empty());
    }
}

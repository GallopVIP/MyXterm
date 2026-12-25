//! Where a saved session leads: the machine and the way to it. A saved login belongs to both. The same private address
//! behind another gateway or proxy is another machine (GHSA-46cm-f6wh-mw2h).

use myxterm_sessions::{Entry, Kind, ProxyKind, SshOptions};

/// How the first hop is reached. The proxy's own user name and credential are no part of the way.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Via<'a> {
    Direct,
    Command(&'a [String]),
    Server {
        socks: bool,
        host: String,
        port: u16,
    },
}

impl<'a> Via<'a> {
    /// As the engines read the options: the command first.
    pub(crate) fn of(o: &'a SshOptions) -> Via<'a> {
        if !o.proxy_command.is_empty() {
            return Via::Command(&o.proxy_command);
        }
        o.proxy.as_ref().map_or(Via::Direct, |p| Via::Server {
            socks: p.kind == ProxyKind::Socks5,
            host: p.host.to_ascii_lowercase(),
            port: p.port,
        })
    }

    pub(crate) fn of_engine(p: Option<&'a myxterm_ssh::Proxy>) -> Via<'a> {
        match p {
            None => Via::Direct,
            Some(myxterm_ssh::Proxy::Command(c)) => Via::Command(c),
            Some(myxterm_ssh::Proxy::Server(s)) => Via::Server {
                socks: s.kind == myxterm_ssh::ProxyKind::Socks5,
                host: s.host.to_ascii_lowercase(),
                port: s.port,
            },
        }
    }
}

/// The place in one comparable text. No secret and no credential is in it. A desktop that goes through another saved
/// session names that session, not where that one leads.
pub(crate) fn of(e: &Entry) -> String {
    let port = e.port.or(match e.kind {
        Kind::Ssh | Kind::Mosh => Some(22),
        Kind::Rdp => Some(myxterm_sessions::RDP_PORT),
        Kind::Telnet => Some(myxterm_sessions::TELNET_PORT),
        Kind::Vnc | Kind::Local | Kind::Serial | Kind::Web => None,
    });
    format!(
        "{:?}",
        (
            e.kind,
            e.host.trim().to_ascii_lowercase(),
            port,
            e.user.as_deref().map(str::trim),
            e.jump.as_deref().map(str::trim).filter(|j| !j.is_empty()),
            Via::of(&e.ssh),
            &e.desktop.tunnel_via,
        )
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_the_machine_and_the_way_and_nothing_else() {
        let e = Entry {
            name: "db".into(),
            host: "10.0.0.5".into(),
            user: Some("ops".into()),
            ..Entry::default()
        };
        let place = of(&e);
        type Edit = fn(&mut Entry);
        let same: [Edit; 5] = [
            |e| e.name = "renamed".into(),
            |e| e.credential = Some("c-1".into()),
            |e| e.port = Some(22),
            |e| e.environment = Some("PROD".into()),
            |e| e.jump = Some(" ".into()),
        ];
        for (n, edit) in same.iter().enumerate() {
            let mut e = e.clone();
            edit(&mut e);
            assert_eq!(of(&e), place, "same {n}");
        }
        let proxy = |host: &str, credential: Option<&str>| myxterm_sessions::Proxy {
            kind: ProxyKind::Socks5,
            host: host.into(),
            port: 1080,
            username: None,
            credential: credential.map(str::to_owned),
        };
        let moved: [Edit; 7] = [
            |e| e.host = "10.0.0.6".into(),
            |e| e.port = Some(2222),
            |e| e.user = Some("root".into()),
            |e| e.jump = Some("ops@gw-a.lab".into()),
            |e| e.ssh.proxy_command = vec!["nc".into()],
            |e| e.kind = Kind::Rdp,
            |e| e.desktop.tunnel_via = Some("s-1".into()),
        ];
        for (n, edit) in moved.iter().enumerate() {
            let mut e = e.clone();
            edit(&mut e);
            assert_ne!(of(&e), place, "moved {n}");
        }
        let through = |p| {
            let mut e = e.clone();
            e.ssh.proxy = Some(p);
            of(&e)
        };
        assert_ne!(through(proxy("proxy-a", None)), place);
        assert_ne!(
            through(proxy("proxy-a", None)),
            through(proxy("proxy-b", None))
        );
        assert_eq!(
            through(proxy("proxy-a", None)),
            through(proxy("PROXY-A", Some("c-2")))
        );
    }
}

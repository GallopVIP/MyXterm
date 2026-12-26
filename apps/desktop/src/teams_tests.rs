//! Window tests of team folders (TEAM-001), each in a throw-away profile, with the keychain in memory. Anna is the rules
//! themselves: she has the folder, her key and her own state. The sessions are Telnet to TEST-NET addresses, whose streams
//! never open.

use super::super::hosts_ui_tests::{in_profile, open};
use super::super::teams_run::LOOKS;
use super::*;
use gpui::{Modifiers, TestAppContext, VisualTestContext};
use myxterm_team::keys::Private;
use myxterm_team::lines::Invite;
use myxterm_team::list::Chain;
use myxterm_team::publish::{Item, Me};
use myxterm_team::session::Shared;
use myxterm_team::state::State;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Duration;

const CHILD: &str = "workspace::teams_ask::tests::";

fn dir() -> PathBuf {
    let own = std::env::var_os("MYXTERM_TEST_PROFILE").expect("run by in_profile");
    let d = PathBuf::from(own).join("share");
    std::fs::create_dir_all(&d).expect("share");
    d
}

struct Anna {
    state: State,
    key: Private,
    team: String,
    now: u64,
}

impl Anna {
    fn new() -> Anna {
        let key = Private::new().expect("key");
        let me = Me {
            name: "Anna".into(),
            now: 1_000,
            ..Me::default()
        };
        let mut state = State::default();
        let store = teams_disk::open(&dir().to_string_lossy()).expect("folder");
        let team = state
            .found(&store, "Net ops", &me, &key, "")
            .expect("a team");
        Anna {
            state,
            key,
            team,
            now: 1_000,
        }
    }

    fn put(&mut self, id: Option<&str>, name: &str, host: &str) -> String {
        let e = Entry {
            kind: Kind::Telnet,
            ..ssh(name, host)
        };
        self.share(id, &e)
    }

    fn share(&mut self, id: Option<&str>, e: &Entry) -> String {
        self.now += 10;
        let store = teams_disk::open(&dir().to_string_lossy()).expect("folder");
        let body = Shared::of(e, &[], e.is_prod()).expect("fits");
        let item = Item::Session {
            id: id.map(str::to_owned),
            body: Box::new(body),
        };
        let (key, now) = (&self.key, self.now);
        let t = self.state.teams.iter_mut().find(|t| t.id == self.team);
        t.expect("team")
            .publish(&store, &item, key, now)
            .expect("published")
    }

    fn line(&self) -> Invite {
        let t = self.state.team(&self.team).expect("team");
        Invite::of(&Chain::parse(t.chain.as_bytes()).expect("list"))
    }
}

fn ssh(name: &str, host: &str) -> Entry {
    Entry {
        name: name.into(),
        host: host.into(),
        ..Entry::default()
    }
}

fn forward() -> myxterm_sessions::SessionForward {
    myxterm_sessions::SessionForward {
        kind: myxterm_sessions::ForwardKind::Dynamic,
        bind: "127.0.0.1".into(),
        port: 1081,
        to_host: String::new(),
        to_port: 0,
        network: false,
    }
}

/// Joins Anna's team and takes what is there.
fn join(ws: &Entity<Workspace>, anna: &Anna, line: bool, cx: &mut VisualTestContext) {
    let invite = line.then(|| anna.line());
    ws.update(cx, |ws, cx| {
        ws.teams_job(
            cx,
            move |b| {
                let me = Me {
                    folder: dir().to_string_lossy().into_owned(),
                    now: b.now,
                    ..Me::default()
                };
                let store = teams_disk::open(&me.folder).expect("folder");
                b.state.join(&store, invite.as_ref(), &me, &[])
            },
            |_, done, _| drop(done.expect("joined")),
        );
    });
    cx.run_until_parked();
}

fn look(ws: &Entity<Workspace>, cx: &mut VisualTestContext) {
    ws.update(cx, |ws, cx| ws.teams_look(false, cx));
    cx.run_until_parked();
    ws.read_with(cx, |ws, _| assert_eq!(ws.teams.trouble.len(), 0));
}

fn get(ws: &Entity<Workspace>, name: &str, cx: &mut VisualTestContext) -> Entry {
    ws.read_with(cx, |ws, _| {
        let e = ws.saved_entries().iter().find(|e| e.name == name);
        e.unwrap_or_else(|| panic!("no {name}")).clone()
    })
}

fn ask(e: &Entry) -> Option<Ask> {
    e.team.as_ref().map(|m| m.ask)
}

fn press(ws: &Entity<Workspace>, e: &Entry, force_new: bool, cx: &mut VisualTestContext) {
    let e = e.clone();
    ws.update_in(cx, |ws, window, cx| {
        ws.open_entry(&e, force_new, window, cx)
    });
    cx.run_until_parked();
}

fn sheet(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<Entity<Sheet>> {
    ws.read_with(cx, |ws, _| ws.teams.ask.as_ref().map(|o| o.sheet.clone()))
}

fn wait(cx: &mut VisualTestContext) {
    cx.executor()
        .advance_clock(TYPE_AHEAD_GRACE + Duration::from_millis(10));
    cx.run_until_parked();
}

fn click(what: &'static str, cx: &mut VisualTestContext) {
    let at = cx.debug_bounds(what).expect(what).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

/// Where each terminal tab leads.
fn tabs(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<String> {
    ws.read_with(cx, |ws, cx| {
        (ws.tabs.iter())
            .filter_map(|t| match t {
                Tab::Terminal(t) => Some(format!("{:?}", t.pane().view.read(cx).identity())),
                _ => None,
            })
            .collect()
    })
}

/// REG-294: a new session of the team connects only after a person has seen where it leads, and nothing is preselected.
#[test]
fn a_new_session_asks_once() {
    in_profile(&format!("{CHILD}new_child"));
}

#[gpui::test]
#[ignore = "runs in a throw-away profile, started by a_new_session_asks_once"]
fn new_child(cx: &mut TestAppContext) {
    let (ws, cx) = open(cx, 0);
    let mut anna = Anna::new();
    let id = anna.put(None, "core-sw", "192.0.2.10");
    join(&ws, &anna, true, cx);
    look(&ws, cx);
    let e = get(&ws, "core-sw", cx);
    assert_eq!(ask(&e), Some(Ask::New));
    assert_eq!(e.folder, ["Net ops"]);

    press(&ws, &e, false, cx);
    assert!(cx.debug_bounds("team-ask").is_some());
    assert_eq!(tabs(&ws, cx), Vec::<String>::new());
    // The Enter that opened it, or one more: nothing is chosen, so nothing happens.
    cx.simulate_keystrokes("enter space");
    wait(cx);
    cx.simulate_keystrokes("enter");
    assert!(sheet(&ws, cx).is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(sheet(&ws, cx).is_none());
    assert_eq!(ask(&get(&ws, "core-sw", cx)), Some(Ask::New));

    // A click that was on its way when the question came up doesn't count.
    press(&ws, &e, false, cx);
    click("team-ask-connect", cx);
    assert_eq!(tabs(&ws, cx).len(), 0);
    wait(cx);
    // Somebody faster: what is shown isn't what would be opened, so the question comes again.
    anna.put(Some(&id), "core-sw", "192.0.2.11");
    look(&ws, cx);
    click("team-ask-connect", cx);
    assert_eq!(tabs(&ws, cx).len(), 0);
    let s = sheet(&ws, cx).expect("asked again");
    s.read_with(cx, |s, _| {
        assert!(s.failed.is_some());
        assert!(s.facts.iter().any(|f| f.now == "192.0.2.11"));
    });
    wait(cx);
    cx.simulate_keystrokes("tab enter");
    cx.run_until_parked();
    assert_eq!(tabs(&ws, cx).len(), 1);
    let e = get(&ws, "core-sw", cx);
    assert_eq!(ask(&e), Some(Ask::No));
    press(&ws, &e, true, cx);
    assert_eq!(tabs(&ws, cx).len(), 2, "asked once");
}

/// REG-294: a place the team has changed waits, whatever opens the session.
#[test]
fn a_moved_session_asks_every_way_it_is_opened() {
    in_profile(&format!("{CHILD}moved_child"));
}

#[gpui::test]
#[ignore = "runs in a throw-away profile, started by a_moved_session_asks_every_way_it_is_opened"]
fn moved_child(cx: &mut TestAppContext) {
    let (ws, cx) = open(cx, 0);
    let mut anna = Anna::new();
    let id = anna.put(None, "core-sw", "192.0.2.10");
    join(&ws, &anna, true, cx);
    look(&ws, cx);
    let e = get(&ws, "core-sw", cx);
    press(&ws, &e, false, cx);
    wait(cx);
    click("team-ask-connect", cx);
    assert_eq!(tabs(&ws, cx).len(), 1);

    anna.put(Some(&id), "core-sw", "198.51.100.9");
    look(&ws, cx);
    let e = get(&ws, "core-sw", cx);
    assert_eq!(
        (e.host.as_str(), ask(&e)),
        ("192.0.2.10", Some(Ask::Changed))
    );
    // The open tab is shown and stays where it was; a new connection asks.
    press(&ws, &e, false, cx);
    assert!(sheet(&ws, cx).is_none());
    press(&ws, &e, true, cx);
    let s = sheet(&ws, cx).expect("a question");
    s.read_with(cx, |s, _| {
        let host = s.facts.iter().find(|f| f.now == "192.0.2.10").unwrap();
        assert_eq!(host.then.as_deref(), Some("198.51.100.9"));
        assert_eq!(s.buttons, [Press::New, Press::Old, Press::Cancel]);
        assert_eq!(s.at, None);
    });
    wait(cx);
    click("team-ask-old", cx);
    let open_to = tabs(&ws, cx);
    assert_eq!(open_to.len(), 2);
    assert!(
        open_to.iter().all(|t| t.contains("192.0.2.10")),
        "{open_to:?}"
    );
    // The old one is no answer for the next time.
    press(&ws, &e, true, cx);
    assert!(sheet(&ws, cx).is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    // "Open all", a saved workspace and the start: its tab waits, and the bar says why.
    ws.update_in(cx, |ws, window, cx| {
        for i in (0..ws.tabs.len()).rev() {
            if matches!(ws.tabs[i], Tab::Terminal(_)) {
                ws.remove_tab(i);
            }
        }
        ws.open_many(std::slice::from_ref(&e.id), window, cx);
    });
    wait(cx);
    assert_eq!(tabs(&ws, cx).len(), 0);
    ws.update_in(cx, |ws, window, cx| {
        let i = (ws.tabs.iter())
            .position(|t| matches!(t, Tab::Cold(_)))
            .expect("a tab that waits");
        let Tab::Cold(t) = &ws.tabs[i] else {
            unreachable!()
        };
        assert_eq!(ws.cold_exclusion(t), Some(cold::Exclusion::Team));
        assert!(!ws.connect_cold(i, workspaces_view::Why::Queue, window, cx));
        assert!(ws.teams.ask.is_none(), "nothing in the background asks");
        // Its own Connect is a person.
        assert!(!ws.connect_cold(i, workspaces_view::Why::Asked, window, cx));
    });
    cx.run_until_parked();
    wait(cx);
    click("team-ask-new", cx);
    let e = get(&ws, "core-sw", cx);
    assert_eq!((e.host.as_str(), ask(&e)), ("198.51.100.9", Some(Ask::No)));
    let open_to = tabs(&ws, cx);
    assert_eq!(open_to.len(), 1, "the tab that waited connects");
    assert!(open_to[0].contains("198.51.100.9"), "{open_to:?}");
}

/// REG-294: what connects without a tab refuses by itself, also when somebody forgets the question.
#[test]
fn whatever_resolves_a_session_refuses_one_that_asks() {
    let with = |kind, ask| {
        let mut e = ssh("db", "192.0.2.1");
        e.kind = kind;
        e.team = Some(myxterm_sessions::TeamMark {
            team: "t".into(),
            id: "i".into(),
            ask,
        });
        e.web.url = "https://192.0.2.1/".into();
        e
    };
    for ask in [Ask::New, Ask::Changed] {
        assert!(connect::team_settled(&with(Kind::Ssh, ask)).is_err());
    }
    let new = |k| with(k, Ask::New);
    assert!(connect::from_entry(&new(Kind::Ssh)).is_err());
    assert!(connect::mosh_session(&new(Kind::Mosh)).is_err());
    assert!(crate::remote_desktop::target(&new(Kind::Rdp)).is_err());
    assert!(crate::remote_desktop::target(&new(Kind::Vnc)).is_err());
    assert!(crate::web_session::ready(&new(Kind::Web)).is_err());
    assert!(crate::telnet_via::of(&new(Kind::Telnet), &[]).is_err());
    // The session it goes through is one of the team that nobody here has opened.
    let mut via = with(Kind::Telnet, Ask::No);
    assert!(crate::telnet_via::of(&via, &[]).is_ok());
    via.desktop.tunnel_via = Some("jump".into());
    let jump = |ask| {
        let mut j = with(Kind::Ssh, ask);
        j.id = "jump".into();
        [j]
    };
    assert!(crate::telnet_via::of(&via, &jump(Ask::New)).is_err());
    assert!(crate::telnet_via::of(&via, &jump(Ask::No)).is_ok());
    // The editor shows it all the same, and an answered one connects.
    assert!(connect::checked(&new(Kind::Ssh)).is_ok());
    assert!(connect::from_entry(&with(Kind::Ssh, Ask::No)).is_ok());
}

/// REG-296: the ssh config of the person turns nothing on for a host that somebody else chose.
#[test]
fn the_ssh_config_forwards_nothing_to_a_teams_host() {
    let ssh_program = std::path::Path::new("/usr/bin/ssh");
    if !ssh_program.exists() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("myxterm-team-fwd-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("config");
    let text = "Host *\n  ForwardAgent yes\n  ForwardX11 yes\n  RemoteForward 2222 localhost:22\n  LocalForward 8080 localhost:80\n  GSSAPIDelegateCredentials yes\n  Tunnel yes\n";
    std::fs::write(&file, text).unwrap();
    let resolved = |e: &Entry| {
        let args = connect::from_entry(e).unwrap().command().args;
        let out = std::process::Command::new(ssh_program)
            .arg("-G")
            .arg("-F")
            .arg(&file)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    let mut e = ssh("db", "192.0.2.1");
    let own = resolved(&e);
    assert!(own.contains("forwardagent yes") && own.contains("remoteforward 2222"));
    e.team = Some(myxterm_sessions::TeamMark {
        team: "t".into(),
        id: "i".into(),
        ask: Ask::No,
    });
    let out = resolved(&e);
    for line in [
        "forwardagent no",
        "forwardx11 no",
        "clearallforwardings yes",
        "tunnel false",
    ] {
        assert!(out.contains(line), "{line}: {out}");
    }
    assert!(!out.contains("gssapidelegatecredentials yes"), "{out}");
    // What the person switched on in this session stays on.
    e.ssh.agent_forwarding = true;
    assert!(resolved(&e).contains("forwardagent yes"));
    // Review R2 N1: with a forward of the session's own nothing can be cleared, so the connection is refused by name.
    e.ssh.forwards = vec![forward()];
    let target = connect::from_entry(&e).unwrap();
    let ask = |t: &connect::SshTarget| {
        let mut args = vec!["-F".to_owned(), file.to_string_lossy().into_owned()];
        args.extend(t.command().args);
        myxterm_tunnels::config_check::check(ssh_program, &args, &[], &t.allowed().unwrap())
    };
    let said = crate::teams_gate::refused(&ask(&target).unwrap_err());
    assert!(
        said.contains("RemoteForward 2222") || said.contains("LocalForward 8080"),
        "{said}"
    );
    assert!(said.contains("built-in engine"), "{said}");
    // The terminal in a folder and Files carry no forwards, so nothing comes along with them.
    let clear = |args: &[String]| args.iter().any(|a| a == "ClearAllForwardings=yes");
    assert!(!clear(&target.command().args));
    assert!(clear(&target.command_in_dir("/srv").unwrap().args));
    if let Some(files) = target.files_remote() {
        assert!(clear(&files.options));
    }
    std::fs::write(&file, "Host *\n  ForwardX11 yes\n  Tunnel yes\n").unwrap();
    assert_eq!(ask(&target), Ok(()), "switched off by name");
    let _ = std::fs::remove_dir_all(&dir);
}

/// REG-296: mosh starts an ssh of its own, with the same config.
#[test]
fn mosh_forwards_nothing_to_a_teams_host_either() {
    let all = "--ssh=ssh -oForwardAgent=no -oForwardX11=no -oClearAllForwardings=yes -oGSSAPIDelegateCredentials=no -oTunnel=no";
    let mut e = ssh("db", "192.0.2.1");
    e.kind = Kind::Mosh;
    let ssh_of = |e: &Entry| {
        let mosh = std::path::Path::new("/usr/bin/mosh");
        let c = connect::mosh_command(e, mosh, "ssh", None, &[]).unwrap();
        c.args[0].clone()
    };
    assert_eq!(ssh_of(&e), "--ssh=ssh");
    e.team = Some(myxterm_sessions::TeamMark {
        team: "t".into(),
        id: "i".into(),
        ask: Ask::No,
    });
    assert_eq!(ssh_of(&e), all);
    // Forwards that the session kept from when it was an SSH session: mosh has none, so the config's are still cleared.
    e.ssh.forwards = vec![forward()];
    assert!(ssh_of(&e).contains(" -oClearAllForwardings=yes"));
}

/// REG-296: taking a new place switches off what this computer has added, for good and in every store.
#[test]
fn a_new_place_gets_nothing_of_mine() {
    in_profile(&format!("{CHILD}off_child"));
}

#[gpui::test]
#[ignore = "runs in a throw-away profile, started by a_new_place_gets_nothing_of_mine"]
fn off_child(cx: &mut TestAppContext) {
    let (ws, cx) = open(cx, 0);
    let mut anna = Anna::new();
    let id = anna.share(None, &ssh("db", "192.0.2.10"));
    join(&ws, &anna, true, cx);
    look(&ws, cx);
    let team = anna.team.clone();
    let decide = |choice, seen: Option<String>, cx: &mut VisualTestContext| {
        let what = [(team.clone(), id.clone(), choice, seen)];
        ws.update(cx, |ws, cx| ws.teams_decide(&what, cx))
    };
    decide(Choice::Seen, None, cx).unwrap();
    ws.update(cx, |ws, cx| {
        let mut e = ws.saved_entries()[0].clone();
        e.credential = Some("c-1".into());
        e.ssh.agent_forwarding = true;
        e.ssh.remote_command = Some("sudo -i".into());
        ws.store.as_mut().unwrap().update(e).unwrap();
        cx.notify();
    });
    anna.share(Some(&id), &ssh("db", "198.51.100.9"));
    look(&ws, cx);
    let e = get(&ws, "db", cx);
    assert_eq!(e.credential.as_deref(), Some("c-1"), "nothing before a yes");
    // An answer to another version than the one that waits is none.
    assert!(decide(Choice::Take, Some("0".repeat(64)), cx).is_err());
    let hash = ws.read_with(cx, |ws, _| {
        let t = ws.teams.state.team(&team).unwrap();
        t.sessions[&id].waiting.as_ref().unwrap().hash.clone()
    });
    decide(Choice::Take, Some(hash), cx).unwrap();
    let e = get(&ws, "db", cx);
    assert_eq!(e.host, "198.51.100.9");
    assert_eq!((e.credential, e.ssh.agent_forwarding), (None, false));
    assert_eq!(e.ssh.remote_command, None);
    // On the disk as well, and so is the way back.
    let read = myxterm_sessions::Store::load(
        ws.read_with(cx, |ws, _| ws.store.as_ref().unwrap().path().to_owned()),
    );
    assert_eq!(read.unwrap().entries()[0].credential, None);
    let kept = teams_disk::Disk::here().unwrap().state().unwrap().unwrap();
    assert!(kept.team(&team).unwrap().sessions[&id].off.is_some());
    decide(Choice::PutBack, None, cx).unwrap();
    let e = get(&ws, "db", cx);
    assert_eq!(e.credential.as_deref(), Some("c-1"));
    assert_eq!(e.host, "198.51.100.9");
}

/// REG-299: agents get a session of a team only when a person has checked the team, opened the session, and nothing waits.
/// REG-298: at rest nothing is read, and a decision beats a look that runs.
#[test]
fn agents_and_idle() {
    in_profile(&format!("{CHILD}agents_child"));
}

#[gpui::test]
#[ignore = "runs in a throw-away profile, started by agents_and_idle"]
fn agents_child(cx: &mut TestAppContext) {
    let (ws, cx) = open(cx, 0);
    let mut anna = Anna::new();
    let id = anna.share(None, &ssh("db", "192.0.2.10"));
    // Without the invitation: nobody has compared anything.
    join(&ws, &anna, false, cx);
    look(&ws, cx);
    let e = get(&ws, "db", cx);
    ws.read_with(cx, |ws, _| assert!(!ws.team_lets_agents(&e)));
    ws.update(cx, |ws, _| {
        let code = ws.teams.state.teams[0].code();
        assert!(!ws.teams.state.teams[0].check("AAAA-BBBB"));
        assert!(ws.teams.state.teams[0].check(&code));
    });
    ws.read_with(cx, |ws, _| assert!(ws.team_lets_agents(&e)));
    #[cfg(feature = "agents")]
    let live = |e: &Entry| {
        let labels = myxterm_sessions::env_labels::EnvLabels::default();
        let state = myxterm_sessions::LabelState::of(&labels, false);
        crate::agents_profiles::live_profile(e, state, Some("ops")).is_ok()
    };
    #[cfg(feature = "agents")]
    {
        assert!(!live(&e), "new");
        let mut seen = e.clone();
        seen.team.as_mut().unwrap().ask = Ask::Changed;
        assert!(!live(&seen), "moved");
        seen.team.as_mut().unwrap().ask = Ask::No;
        seen.user = Some("ops".into());
        assert!(live(&seen));
    }

    let before = LOOKS.load(Ordering::SeqCst);
    cx.executor().advance_clock(Duration::from_secs(3600));
    cx.run_until_parked();
    assert_eq!(LOOKS.load(Ordering::SeqCst), before, "no polling");

    // Decided while a look runs: the look's answer is thrown away and it looks again.
    ws.update(cx, |ws, cx| {
        ws.teams_look(false, cx);
        let what = [(anna.team.clone(), id.clone(), Choice::Seen, None)];
        ws.teams_decide(&what, cx).unwrap();
    });
    cx.run_until_parked();
    assert_eq!(ask(&get(&ws, "db", cx)), Some(Ask::No));
    assert_eq!(LOOKS.load(Ordering::SeqCst), before + 2);
}

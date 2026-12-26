//! What the team's versions mean for the sessions here: what comes in by itself, what waits for the person and why, and what
//! an answer does. Works on the list of saved sessions and says what is to be written; reads and writes nothing itself.

use crate::session::{Doc, Hop, Shared, Unfit, hops};
use crate::state::{Former, Held, Place, State, Team};
use myxterm_sessions::env_labels::EnvLabels;
use myxterm_sessions::{Ask, Entry, EnvClass, Kind, TeamMark};
use myxterm_sync::item::{Add, adds, class, looser};
use myxterm_sync::names::fold;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// More new sessions than this in one pass wait, except when joining.
pub const MANY_NEW: usize = 200;
/// More removals than this wait, or half of a team's sessions.
pub const MANY_GONE: usize = 20;

pub struct Ctx<'a> {
    pub sessions: &'a [Entry],
    pub labels: &'a EnvLabels,
    /// How many tunnels of the Tunnels page go through a session.
    pub tunnels: &'a BTreeMap<String, usize>,
    pub now: u64,
}

/// A shared field, as the page names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Field {
    Name,
    Folder,
    Kind,
    Host,
    Port,
    Jump,
    Address,
    User,
    Environment,
    TerminalType,
    KeepAlive,
    Timeout,
    Notes,
}

impl Field {
    pub fn is_place(self) -> bool {
        matches!(
            self,
            Field::Kind | Field::Host | Field::Port | Field::Jump | Field::Address
        )
    }
}

/// Why a version waits.
#[derive(Debug, Clone, PartialEq)]
pub enum Reason {
    /// It leads elsewhere.
    Place,
    /// It signs in as somebody else.
    User,
    /// It changes what the person has changed here.
    Mine(Vec<Field>),
    /// The guards for production would be weaker.
    Looser,
    /// It would be a lab session, where AI agents and guards are freer.
    Lab,
    /// A session here has or had this name and leads elsewhere (review M3).
    SameName(Former),
    /// It came with very many others.
    Many,
    /// A removal: the session is PROD here.
    Production,
    /// A removal: what this computer has added.
    InUse(Vec<Add>),
    /// A removal: another session with its name waits.
    Replaced,
}

/// A version that waits, for the page and the question.
#[derive(Debug, Clone, PartialEq)]
pub struct Waiting {
    pub id: String,
    /// The session here; `None`: it is new.
    pub entry: Option<String>,
    pub doc: Doc,
    pub reasons: Vec<Reason>,
    /// Where it leads now, where it would lead.
    pub old: Option<Place>,
    pub new: Option<Place>,
    /// What goes off when the new place is taken.
    pub off: Vec<Add>,
}

/// An answer to one session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// The version that waits.
    Take,
    /// Stays as it is here. For a removal: it becomes the person's own.
    Keep,
    /// A new one doesn't come in.
    LeaveOut,
    /// One that was left out or deleted here comes back.
    Show,
    /// Everything the team shares, as it says it.
    Team,
    /// What went off with the old place goes on again.
    PutBack,
    /// The person has seen where it leads and connects.
    Seen,
}

/// The answer doesn't fit what is there now: it is asked again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stale;

/// What is to be written into the saved sessions, all or nothing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Changes {
    /// How each session was, and how it will be. `None`: new, or gone.
    items: Vec<(Option<Entry>, Option<Entry>)>,
}

impl Changes {
    /// What makes `after` of `before`.
    pub fn between(before: &[Entry], after: &[Entry]) -> Changes {
        let old: HashMap<&str, &Entry> = before.iter().map(|e| (e.id.as_str(), e)).collect();
        let new: HashSet<&str> = after.iter().map(|e| e.id.as_str()).collect();
        let mut items: Vec<_> = (after.iter())
            .filter(|e| old.get(e.id.as_str()) != Some(e))
            .map(|e| {
                (
                    old.get(e.id.as_str()).map(|e| (*e).clone()),
                    Some(e.clone()),
                )
            })
            .collect();
        let gone = before.iter().filter(|e| !new.contains(e.id.as_str()));
        items.extend(gone.map(|e| (Some(e.clone()), None)));
        Changes { items }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Sessions that lead elsewhere afterwards.
    pub fn rerouted(&self) -> Vec<String> {
        (self.items.iter())
            .filter_map(|(a, b)| {
                let (a, b) = (a.as_ref()?, b.as_ref()?);
                (!Place::of(a).is(&Place::of(b))).then(|| b.id.clone())
            })
            .collect()
    }

    pub fn gone(&self) -> Vec<String> {
        (self.items.iter())
            .filter(|(_, b)| b.is_none())
            .filter_map(|(a, _)| Some(a.as_ref()?.id.clone()))
            .collect()
    }

    pub fn added(&self) -> Vec<String> {
        (self.items.iter())
            .filter(|(a, _)| a.is_none())
            .filter_map(|(_, b)| Some(b.as_ref()?.id.clone()))
            .collect()
    }

    /// Writes them into the list. [`Stale`]: a session was edited meanwhile, and nothing has changed.
    pub fn apply(&self, list: &mut Vec<Entry>) -> Result<(), Stale> {
        let at: HashMap<&str, usize> = (list.iter().enumerate())
            .map(|(n, e)| (e.id.as_str(), n))
            .collect();
        for (was, now) in &self.items {
            let id = was.as_ref().or(now.as_ref()).map(|e| e.id.as_str());
            let there = id.and_then(|i| at.get(i)).map(|n| &list[*n]);
            if there != was.as_ref() {
                return Err(Stale);
            }
        }
        for (was, now) in &self.items {
            match (was, now) {
                (Some(_), Some(e)) => {
                    if let Some(slot) = list.iter_mut().find(|x| x.id == e.id) {
                        slot.clone_from(e);
                    }
                }
                (None, Some(e)) => list.push(e.clone()),
                (Some(e), None) => list.retain(|x| x.id != e.id),
                (None, None) => {}
            }
        }
        Ok(())
    }
}

/// The session here with a mark for `id`. When a copy carries the same mark, the first.
pub fn find<'a>(sessions: &'a [Entry], team: &str, id: &str) -> Option<&'a Entry> {
    (sessions.iter()).find(|e| mark(e).is_some_and(|m| m.team == team && m.id == id))
}

fn mark(e: &Entry) -> Option<&TeamMark> {
    e.team.as_ref()
}

fn at(sessions: &[Entry], team: &str, id: &str) -> Option<usize> {
    (sessions.iter()).position(|e| mark(e).is_some_and(|m| m.team == team && m.id == id))
}

/// Everything this computer adds to a session that gives its host power, whatever its scope (review M4), from one session to
/// another. A key file isn't among it: a host that asks for a signature learns nothing it could use elsewhere.
fn powers(from: &Entry, to: &mut Entry) {
    to.credential.clone_from(&from.credential);
    let (a, b) = (&from.ssh, &mut to.ssh);
    if let Some(p) = &mut b.proxy {
        p.credential = a.proxy.as_ref().and_then(|p| p.credential.clone());
    }
    b.proxy_command.clone_from(&a.proxy_command);
    b.agent_forwarding = a.agent_forwarding;
    (b.x11, b.x11_trusted, b.x11_own) = (a.x11, a.x11_trusted, a.x11_own);
    b.remote_command.clone_from(&a.remote_command);
    b.legacy = a.legacy;
    b.forwards.clone_from(&a.forwards);
    b.env.clone_from(&a.env);
    let (a, b) = (&from.desktop, &mut to.desktop);
    if let Some(g) = &mut b.gateway {
        let was = a.gateway.as_ref();
        g.credential = was.and_then(|g| g.credential.clone());
        g.same_user = was.is_some_and(|g| g.same_user);
    }
    (b.cert_tofu, b.blank_password) = (a.cert_tofu, a.blank_password);
    b.play_sound = a.play_sound;
    b.shared_folders.clone_from(&a.shared_folders);
}

/// Switches all of that off.
pub fn strip(e: &mut Entry) {
    powers(&Entry::default(), e);
}

/// What [`strip`] would switch off.
pub fn goes_off(e: &Entry) -> Vec<Add> {
    let mut bare = e.clone();
    strip(&mut bare);
    let stay = adds(&bare);
    let mut out = adds(e);
    out.retain(|a| !stay.contains(a));
    out
}

/// The environment a session gets: the team's, or `prod` when the team has marked it PROD and the word doesn't mean that
/// with the labels of this computer (review S6).
fn guarded(env: Option<String>, production: bool, labels: &EnvLabels) -> Option<String> {
    if production && !class(env.as_deref(), labels).0 {
        return Some("prod".into());
    }
    env
}

/// `jump` of the team, with the person's user names in the hops where the team gives none.
fn jump_here(team: &str, now: Option<&str>, user: Option<&str>) -> String {
    let mine: Vec<Hop<'_>> = now.map(|j| hops(j).collect()).unwrap_or_default();
    crate::session::map_hops(team, |h| {
        let own = || {
            (mine.iter())
                .find(|m| m.at.eq_ignore_ascii_case(h.at))
                .and_then(|m| m.user)
        };
        h.user.or_else(own).or(user).map(str::to_owned)
    })
}

/// `None` in a version of the team means that it says nothing. So a value goes away only when it was the team's.
fn follow<T: Clone + PartialEq>(here: &mut Option<T>, before: Option<&T>, team: Option<&T>) {
    match team {
        Some(t) => *here = Some(t.clone()),
        None if here.as_ref() == before => *here = None,
        None => {}
    }
}

/// How a session here looks as a shared one, for one that has no base yet.
fn as_shared(e: &Entry, root: &str) -> Shared {
    let p = Place::of(e);
    let folder = match e.folder.split_first() {
        Some((r, rest)) if r == root => rest.to_vec(),
        _ => e.folder.clone(),
    };
    Shared {
        name: e.name.clone(),
        folder,
        kind: p.kind,
        host: p.host,
        port: p.port,
        jump: p.jump,
        url: p.url,
        user: e.user.clone(),
        environment: e.environment.clone(),
        production: false,
        term: e.term.clone(),
        keepalive_secs: e.ssh.keepalive_secs,
        connect_timeout_secs: e.ssh.connect_timeout_secs,
        notes: e.notes.clone(),
    }
}

/// Fields the team changes from `a` to `b`.
fn changed(a: &Shared, b: &Shared) -> Vec<Field> {
    let (p, q) = (Place::shared(a), Place::shared(b));
    let mut out = Vec::new();
    let mut add = |on: bool, f: Field| {
        if on {
            out.push(f);
        }
    };
    add(a.name != b.name, Field::Name);
    add(a.folder != b.folder, Field::Folder);
    if !p.is(&q) || !q.is(&p) {
        place_fields(&p, &q, &mut add);
    }
    add(a.user != b.user, Field::User);
    let env = a.environment != b.environment || a.production != b.production;
    add(env, Field::Environment);
    add(a.term != b.term, Field::TerminalType);
    add(a.keepalive_secs != b.keepalive_secs, Field::KeepAlive);
    add(
        a.connect_timeout_secs != b.connect_timeout_secs,
        Field::Timeout,
    );
    add(a.notes != b.notes, Field::Notes);
    out
}

fn place_fields(p: &Place, q: &Place, add: &mut dyn FnMut(bool, Field)) {
    let only = |f: &dyn Fn(&mut Place)| {
        let mut x = q.clone();
        f(&mut x);
        !x.is(q) || !q.is(&x)
    };
    add(p.kind != q.kind, Field::Kind);
    add(only(&|x| x.host.clone_from(&p.host)), Field::Host);
    add(only(&|x| x.port = p.port), Field::Port);
    add(only(&|x| x.jump.clone_from(&p.jump)), Field::Jump);
    add(only(&|x| x.url.clone_from(&p.url)), Field::Address);
}

/// Names of sessions, here and before, and what they lead to.
struct Names {
    by: HashMap<String, Vec<(Option<String>, Former)>>,
    /// Hosts of PROD sessions, with the session.
    prod: HashMap<String, Vec<String>>,
}

impl Names {
    fn new(state: &State, ctx: &Ctx<'_>) -> Names {
        let mut n = Names {
            by: HashMap::new(),
            prod: HashMap::new(),
        };
        for e in ctx.sessions {
            let place = Place::of(e);
            if class(e.environment.as_deref(), ctx.labels).0
                && let Some(h) = host_of(&place)
            {
                n.prod.entry(h).or_default().push(e.id.clone());
            }
            n.add(Some(e.id.clone()), &e.name, place);
        }
        let teams = state.teams.iter().flat_map(|t| &t.former);
        for f in teams.chain(&state.former) {
            n.add(None, &f.name, f.place.clone());
        }
        n
    }

    fn add(&mut self, id: Option<String>, name: &str, place: Place) {
        let f = Former {
            name: name.to_owned(),
            place,
        };
        self.by.entry(fold(name)).or_default().push((id, f));
    }

    /// Another session that has or had this name and leads elsewhere.
    fn taken(&self, name: &str, place: &Place, own: Option<&str>) -> Option<&Former> {
        let all = self.by.get(&fold(name))?;
        (all.iter())
            .find(|(id, f)| (id.is_none() || id.as_deref() != own) && !f.place.is(place))
            .map(|(_, f)| f)
    }

    /// A PROD session here leads to the same host.
    fn is_prod(&self, place: &Place, own: Option<&str>) -> bool {
        let all = host_of(place).and_then(|h| self.prod.get(&h));
        all.is_some_and(|a| a.iter().any(|id| Some(id.as_str()) != own))
    }
}

/// What [`Team::take`] needs to know.
struct Now<'a> {
    names: &'a Names,
    labels: &'a EnvLabels,
    at: u64,
    asked: bool,
}

impl<'a> Now<'a> {
    fn new(names: &'a Names, ctx: &'a Ctx<'_>, asked: bool) -> Now<'a> {
        Now {
            names,
            labels: ctx.labels,
            at: ctx.now,
            asked,
        }
    }
}

fn host_of(p: &Place) -> Option<String> {
    let h = match &p.url {
        Some(u) => myxterm_sessions::web::parse_url(u).ok()?.host,
        None => p.host.to_ascii_lowercase(),
    };
    (!h.is_empty()).then_some(h)
}

impl Team {
    /// Which shared fields of this session are the person's own. Where the team says nothing, nothing differs.
    pub fn differs(&self, e: &Entry, h: &Held, labels: &EnvLabels) -> Vec<Field> {
        let Some(b) = &h.base else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut add = |on: bool, f: Field| {
            if on {
                out.push(f);
            }
        };
        add(e.name != b.name, Field::Name);
        let folder = e.folder.split_first().map(|(r, rest)| (r.as_str(), rest));
        add(folder != Some((&self.root, &b.folder)), Field::Folder);
        let (p, q) = (Place::of(e), Place::shared(b));
        if !p.is(&q) {
            place_fields(&p, &q, &mut add);
        }
        add(b.user.is_some() && e.user != b.user, Field::User);
        let want = guarded(b.environment.clone(), b.production, labels);
        add(want.is_some() && e.environment != want, Field::Environment);
        add(b.term.is_some() && e.term != b.term, Field::TerminalType);
        let (k, t) = (e.ssh.keepalive_secs, e.ssh.connect_timeout_secs);
        add(
            b.keepalive_secs.is_some() && k != b.keepalive_secs,
            Field::KeepAlive,
        );
        add(
            b.connect_timeout_secs.is_some() && t != b.connect_timeout_secs,
            Field::Timeout,
        );
        add(b.notes.is_some() && e.notes != b.notes, Field::Notes);
        out
    }

    /// Writes the team's values into a session. `which`: the fields, all of a place together.
    fn put(
        &self,
        e: &mut Entry,
        before: Option<&Shared>,
        b: &Shared,
        which: &dyn Fn(Field) -> bool,
        prod: bool,
        labels: &EnvLabels,
    ) {
        if which(Field::Name) {
            e.name.clone_from(&b.name);
        }
        if which(Field::Folder) {
            e.folder = [std::slice::from_ref(&self.root), &b.folder].concat();
            e.order = None;
        }
        let user = self.user.as_deref();
        if which(Field::Host) {
            e.kind = b.kind;
            e.port = b.port;
            e.jump = (b.jump.as_deref()).map(|j| jump_here(j, e.jump.as_deref(), user));
            match b.url.as_deref().map(myxterm_sessions::web::parse_url) {
                Some(Ok(u)) => (e.web.url, e.host) = (u.url, u.host),
                _ => {
                    e.web.url.clear();
                    e.host.clone_from(&b.host);
                }
            }
        }
        if which(Field::User) {
            follow(
                &mut e.user,
                before.and_then(|b| b.user.as_ref()),
                b.user.as_ref(),
            );
        }
        if which(Field::Environment) {
            let was = before.and_then(|b| guarded(b.environment.clone(), b.production, labels));
            let env = guarded(b.environment.clone(), b.production, labels);
            follow(&mut e.environment, was.as_ref(), env.as_ref());
        }
        if which(Field::TerminalType) {
            follow(
                &mut e.term,
                before.and_then(|b| b.term.as_ref()),
                b.term.as_ref(),
            );
        }
        if which(Field::KeepAlive) {
            let was = before.and_then(|b| b.keepalive_secs.as_ref());
            follow(&mut e.ssh.keepalive_secs, was, b.keepalive_secs.as_ref());
        }
        if which(Field::Timeout) {
            let was = before.and_then(|b| b.connect_timeout_secs.as_ref());
            let team = b.connect_timeout_secs.as_ref();
            follow(&mut e.ssh.connect_timeout_secs, was, team);
        }
        if which(Field::Notes) {
            follow(
                &mut e.notes,
                before.and_then(|b| b.notes.as_ref()),
                b.notes.as_ref(),
            );
        }
        e.environment = guarded(e.environment.take(), prod || b.production, labels);
    }

    fn new_entry(&self, id: &str, b: &Shared, prod: bool, labels: &EnvLabels) -> Option<Entry> {
        let mut e = Entry {
            id: format!("t-{}", crate::random_hex::<10>().ok()?),
            user: (self.user.clone()).filter(|_| !matches!(b.kind, Kind::Vnc | Kind::Telnet)),
            team: Some(TeamMark {
                team: self.id.clone(),
                id: id.to_owned(),
                ask: Ask::New,
            }),
            ..Entry::default()
        };
        self.put(&mut e, None, b, &|_| true, prod, labels);
        Some(e)
    }

    /// Why the version `d` can't come in by itself.
    fn judge(
        &self,
        h: &Held,
        d: &Doc,
        e: Option<&Entry>,
        names: &Names,
        ctx: &Ctx<'_>,
    ) -> Vec<Reason> {
        let mut out = Vec::new();
        if h.held_back {
            out.push(Reason::Many);
        }
        let Some(b) = &d.body else {
            let Some(e) = e else {
                return Vec::new();
            };
            if class(e.environment.as_deref(), ctx.labels).0 {
                out.push(Reason::Production);
            }
            let mut mine = adds(e);
            let tunnels = ctx.tunnels.get(&e.id).copied().unwrap_or(0);
            if tunnels > 0 {
                mine.push(Add::Tunnels(tunnels));
            }
            mine.retain(Add::is_kept_here);
            if !mine.is_empty() {
                out.push(Reason::InUse(mine));
            }
            let own = self.differs(e, h, ctx.labels);
            if !own.is_empty() {
                out.push(Reason::Mine(own));
            }
            let name = fold(&e.name);
            let replaced = |o: &Held| {
                (o.waiting.as_ref())
                    .is_some_and(|w| w.body.is_some() && !o.here && fold(&w.name) == name)
            };
            if self.sessions.values().any(replaced) {
                out.push(Reason::Replaced);
            }
            return out;
        };
        let place = Place::shared(b);
        let own = e.map(|e| e.id.as_str());
        let prod = b.production || names.is_prod(&place, own);
        let class_of =
            |env: Option<String>| class(guarded(env, prod, ctx.labels).as_deref(), ctx.labels);
        let Some(e) = e else {
            if let Some(f) = names.taken(&b.name, &place, None) {
                out.push(Reason::SameName(f.clone()));
            }
            if b.environment.is_some() && class_of(b.environment.clone()).1 == EnvClass::Lab {
                out.push(Reason::Lab);
            }
            return out;
        };
        let here;
        let before = match &h.base {
            Some(b) => b,
            None => {
                here = as_shared(e, &self.root);
                &here
            }
        };
        let fields = changed(before, b);
        let there = Place::of(e).is(&place);
        let unseen = mark(e).is_some_and(|m| m.ask == Ask::New);
        // Before the first connection the person is shown the place anyway; but nothing of theirs may go along unseen.
        if fields.iter().any(|f| f.is_place()) && !there && !(unseen && goes_off(e).is_empty()) {
            out.push(Reason::Place);
        }
        let user = fields.contains(&Field::User) && b.user.is_some() && e.user != b.user;
        if user && !(unseen && e.user == self.user) {
            out.push(Reason::User);
        }
        let moves = fields.iter().any(|f| f.is_place()) && !there;
        if (moves || fields.contains(&Field::Name))
            && let Some(f) = names.taken(&b.name, &place, own)
        {
            out.push(Reason::SameName(f.clone()));
        }
        let mut own = match &h.base {
            Some(_) => self.differs(e, h, ctx.labels),
            // Nothing is remembered: whatever differs may be the person's.
            None => {
                let said = Held {
                    base: Some(b.clone()),
                    ..Held::default()
                };
                let mut all = self.differs(e, &said, ctx.labels);
                all.retain(|f| !f.is_place());
                all
            }
        };
        own.retain(|f| fields.contains(f) || (moves && f.is_place()));
        if !own.is_empty() {
            out.push(Reason::Mine(own));
        }
        if fields.contains(&Field::Environment) {
            let mut after = e.clone();
            self.put(
                &mut after,
                h.base.as_ref(),
                b,
                &|f| f == Field::Environment,
                prod,
                ctx.labels,
            );
            let was = class(e.environment.as_deref(), ctx.labels);
            let now = class(after.environment.as_deref(), ctx.labels);
            if looser(was, now) {
                out.push(Reason::Looser);
            } else if now.1 == EnvClass::Lab && was.1 != EnvClass::Lab {
                out.push(Reason::Lab);
            }
        }
        out
    }

    /// The version that waited is what the team says now.
    fn settle_one(&mut self, id: &str, d: Doc, now: u64) {
        let h = self.sessions.entry(id.to_owned()).or_default();
        h.gone = d.body.is_none();
        if let Some(b) = d.body {
            h.base = Some(b);
        }
        h.name = d.name;
        (h.rev, h.hash, h.unknown, h.at) = (d.rev, d.hash, d.unknown, now);
        h.by = Some(d.by);
        h.signers.insert(d.by);
        (h.waiting, h.held_back) = (None, false);
    }

    /// Takes `d` into the list of sessions: the fields it changes. `now.asked`: the person said so, and a place is whole.
    fn take(&mut self, id: &str, d: Doc, list: &mut Vec<Entry>, now: &Now<'_>) {
        let (names, labels) = (now.names, now.labels);
        let at = at(list, &self.id, id);
        let h = self.sessions.get(id).cloned().unwrap_or_default();
        match (&d.body, at) {
            (None, Some(n)) => {
                let e = list.remove(n);
                self.remember(&e.name, Place::of(&e));
            }
            (None, None) => {}
            (Some(b), None) => {
                if !h.hidden {
                    let prod = names.is_prod(&Place::shared(b), None);
                    list.extend(self.new_entry(id, b, prod, labels));
                }
            }
            (Some(b), Some(n)) => {
                let was = list[n].clone();
                let here = as_shared(&was, &self.root);
                let before = h.base.as_ref().unwrap_or(&here);
                let fields = changed(before, b);
                let place = Place::shared(b);
                let moved = !Place::of(&was).is(&place)
                    && (now.asked || fields.iter().any(|f| f.is_place()));
                let prod = names.is_prod(&place, Some(&was.id));
                let which = |f: Field| {
                    if f.is_place() {
                        moved
                    } else {
                        fields.contains(&f)
                    }
                };
                let e = &mut list[n];
                self.put(e, h.base.as_ref(), b, &which, prod, labels);
                if moved {
                    strip(e);
                }
                if e.name != was.name || moved {
                    self.remember(&was.name, Place::of(&was));
                }
                let off = (moved && !goes_off(&was).is_empty()).then(|| Box::new(was));
                if let Some(h) = self.sessions.get_mut(id)
                    && moved
                {
                    h.off = off.or(h.off.take());
                }
            }
        }
        self.settle_one(id, d, now.at);
    }
}

impl State {
    /// After [`Team::look`]: takes over what may come in by itself, and marks the sessions that ask before they connect.
    pub fn settle(&mut self, team: &str, ctx: &Ctx<'_>) -> Changes {
        let names = Names::new(self, ctx);
        let Some(t) = self.teams.iter_mut().find(|t| t.id == team) else {
            return Changes::default();
        };
        let mut list = ctx.sessions.to_vec();
        t.notice_here(&mut list);
        let ids: Vec<String> = t.sessions.keys().cloned().collect();
        t.count(&ids, &list);
        // New ones first: a removal looks whether something with its name waits.
        let waits = |t: &Team, id: &str| t.sessions.get(id).and_then(|h| h.waiting.clone());
        for removal in [false, true] {
            for id in &ids {
                let Some(d) = waits(t, id).filter(|d| d.body.is_none() == removal) else {
                    continue;
                };
                let h = &t.sessions[id];
                // Not wanted here: the team's word is noted and nothing comes.
                let e = find(&list, &t.id, id);
                if (h.hidden && e.is_none()) || t.judge(h, &d, e, &names, ctx).is_empty() {
                    t.take(id, d, &mut list, &Now::new(&names, ctx, false));
                }
            }
        }
        t.marks(&mut list, ctx);
        if !t.found.rest {
            t.first = false;
        }
        Changes::between(ctx.sessions, &list)
    }

    /// What waits in a team.
    pub fn waiting(&self, team: &str, ctx: &Ctx<'_>) -> Vec<Waiting> {
        let Some(t) = self.team(team) else {
            return Vec::new();
        };
        let names = Names::new(self, ctx);
        (t.sessions.iter())
            .filter_map(|(id, h)| {
                let d = h.waiting.clone()?;
                let e = find(ctx.sessions, team, id);
                let reasons = t.judge(h, &d, e, &names, ctx);
                let new = d.body.as_ref().map(Place::shared);
                let old = e.map(Place::of);
                let moved = matches!((&old, &new), (Some(o), Some(n)) if !o.is(n));
                Some(Waiting {
                    id: id.clone(),
                    entry: e.map(|e| e.id.clone()),
                    reasons,
                    old,
                    new,
                    off: e.filter(|_| moved).map(goes_off).unwrap_or_default(),
                    doc: d,
                })
            })
            .collect()
    }

    /// Does what the person answered. `seen`: the hash of the version that was shown.
    pub fn decide(
        &mut self,
        team: &str,
        id: &str,
        choice: Choice,
        seen: Option<&str>,
        ctx: &Ctx<'_>,
    ) -> Result<Changes, Stale> {
        let names = Names::new(self, ctx);
        let t = (self.teams.iter_mut().find(|t| t.id == team)).ok_or(Stale)?;
        let h = t.sessions.get(id).ok_or(Stale)?.clone();
        let mut list = ctx.sessions.to_vec();
        let n = at(&list, team, id);
        let shown = |h: &Held| {
            let d = h.waiting.clone().ok_or(Stale)?;
            if seen == Some(d.hash.as_str()) {
                Ok(d)
            } else {
                Err(Stale)
            }
        };
        let quiet = |e: &mut Entry| {
            if let Some(m) = &mut e.team {
                m.ask = Ask::No;
            }
        };
        match choice {
            Choice::Take => {
                let d = shown(&h)?;
                let moved = match (&d.body, n) {
                    (Some(b), Some(n)) => !Place::of(&list[n]).is(&Place::shared(b)),
                    _ => false,
                };
                t.take(id, d, &mut list, &Now::new(&names, ctx, true));
                // The person has just seen where it leads.
                if let Some(n) = n.filter(|_| moved) {
                    quiet(&mut list[n]);
                }
            }
            Choice::Keep => {
                let d = shown(&h)?;
                let n = n.ok_or(Stale)?;
                let unseen = mark(&list[n]).is_some_and(|m| m.ask == Ask::New);
                if d.body.is_none() {
                    // One nobody has opened doesn't become the person's own: its question would be lost.
                    if unseen {
                        list.remove(n);
                    } else {
                        list[n].team = None;
                    }
                }
                t.settle_one(id, d, ctx.now);
            }
            Choice::LeaveOut => {
                let d = shown(&h)?;
                if n.is_some() || d.body.is_none() {
                    return Err(Stale);
                }
                t.settle_one(id, d, ctx.now);
                if let Some(h) = t.sessions.get_mut(id) {
                    h.hidden = true;
                }
            }
            Choice::Show => {
                let b = h
                    .base
                    .as_ref()
                    .filter(|_| n.is_none() && !h.gone)
                    .ok_or(Stale)?;
                let prod = names.is_prod(&Place::shared(b), None);
                list.extend(t.new_entry(id, b, prod, ctx.labels));
                if let Some(h) = t.sessions.get_mut(id) {
                    (h.hidden, h.off) = (false, None);
                }
            }
            Choice::Team => {
                let b = h.base.as_ref().filter(|_| !h.gone).ok_or(Stale)?;
                let was = list[n.ok_or(Stale)?].clone();
                let place = Place::shared(b);
                let moved = !Place::of(&was).is(&place);
                let prod = names.is_prod(&place, Some(&was.id));
                let e = &mut list[n.ok_or(Stale)?];
                t.put(e, None, b, &|f| moved || !f.is_place(), prod, ctx.labels);
                if moved {
                    strip(e);
                }
                if let Some(h) = t.sessions.get_mut(id)
                    && moved
                    && !goes_off(&was).is_empty()
                {
                    h.off = Some(Box::new(was));
                }
            }
            Choice::PutBack => {
                let was = h.off.as_ref().ok_or(Stale)?;
                powers(was, &mut list[n.ok_or(Stale)?]);
                if let Some(h) = t.sessions.get_mut(id) {
                    h.off = None;
                }
            }
            Choice::Seen => {
                let e = &mut list[n.ok_or(Stale)?];
                if mark(e).is_some_and(|m| m.ask != Ask::New) {
                    return Err(Stale);
                }
                quiet(e);
            }
        }
        t.notice_here(&mut list);
        t.marks(&mut list, ctx);
        Ok(Changes::between(ctx.sessions, &list))
    }

    /// A session here was published as `id`: from now on it is the team's.
    pub fn published(&mut self, team: &str, id: &str, entry: &str, ctx: &Ctx<'_>) -> Changes {
        let mut list = ctx.sessions.to_vec();
        if let Some(t) = self.teams.iter_mut().find(|t| t.id == team)
            && let Some(b) = t.sessions.get(id).and_then(|h| h.base.clone())
            && let Some(e) = list.iter_mut().find(|e| e.id == entry && e.team.is_none())
        {
            e.team = Some(TeamMark {
                team: team.to_owned(),
                id: id.to_owned(),
                ask: Ask::No,
            });
            e.folder = [std::slice::from_ref(&t.root), &b.folder].concat();
            t.marks(&mut list, ctx);
        }
        Changes::between(ctx.sessions, &list)
    }

    /// Ends the membership. `keep`: the sessions become the person's own, except those nobody has opened; else they go.
    pub fn leave(&mut self, team: &str, keep: bool, ctx: &Ctx<'_>) -> Changes {
        self.forget(team);
        let mut list = ctx.sessions.to_vec();
        list.retain_mut(|e| {
            let Some(m) = mark(e).filter(|m| m.team == team) else {
                return true;
            };
            let stays = keep && m.ask != Ask::New;
            e.team = None;
            stays
        });
        Changes::between(ctx.sessions, &list)
    }

    /// The team was made again (review S13): sessions of the old one belong to the new one, with everything the person added.
    /// Where the new team says something else, it waits as always.
    pub fn follow_new(&mut self, old: &str, new: &str, ctx: &Ctx<'_>) -> Changes {
        self.forget(old);
        let mut list = ctx.sessions.to_vec();
        for e in &mut list {
            if let Some(m) = e.team.as_mut().filter(|m| m.team == old) {
                new.clone_into(&mut m.team);
            }
        }
        Changes::between(ctx.sessions, &list)
    }
}

impl Team {
    /// Compares what is remembered with what is there: sessions the person deleted or brought back, and one that this
    /// computer has published before its own mark could be written.
    fn notice_here(&mut self, list: &mut [Entry]) {
        let marked: BTreeSet<String> = (list.iter().filter_map(mark))
            .filter(|m| m.team == self.id)
            .map(|m| m.id.clone())
            .collect();
        for (id, h) in &mut self.sessions {
            let there = marked.contains(id);
            if h.here && !there && !h.gone {
                h.hidden = true;
            }
            if there {
                h.hidden = false;
            }
            h.here = there;
            let own = h
                .waiting
                .as_ref()
                .filter(|d| !there && Some(d.by) == self.me && h.rev == 0);
            if let Some(b) = own.and_then(|d| d.body.as_ref()) {
                let place = Place::shared(b);
                let e = (list.iter_mut()).find(|e| {
                    e.team.is_none()
                        && e.folder.first() == Some(&self.root)
                        && e.name == b.name
                        && Place::of(e).is(&place)
                });
                if let Some(e) = e {
                    e.team = Some(TeamMark {
                        team: self.id.clone(),
                        id: id.clone(),
                        ask: Ask::No,
                    });
                    h.here = true;
                }
            }
        }
    }

    /// Holds back what comes in too great a number at once.
    fn count(&mut self, ids: &[String], list: &[Entry]) {
        let (mut new, mut gone, mut here) = (Vec::new(), Vec::new(), 0);
        for id in ids {
            let h = &self.sessions[id];
            here += usize::from(h.here);
            let there = find(list, &self.id, id).is_some();
            match &h.waiting {
                Some(d) if d.body.is_some() && !there && !h.hidden => new.push(id),
                Some(d) if d.body.is_none() && there => gone.push(id),
                _ => {}
            }
        }
        let many_gone = gone.len() > MANY_GONE || (gone.len() >= 5 && gone.len() * 2 > here);
        let many_new = new.len() > MANY_NEW && !self.first;
        for (on, ids) in [(many_new, new), (many_gone, gone)] {
            for id in ids.into_iter().filter(|_| on) {
                if let Some(h) = self.sessions.get_mut(id) {
                    h.held_back = true;
                }
            }
        }
    }

    /// Writes into the sessions what must hold also when `teams.json` is lost: that a changed place is asked about, and PROD.
    fn marks(&mut self, list: &mut [Entry], ctx: &Ctx<'_>) {
        for e in list {
            let Some(m) = e.team.as_ref().filter(|m| m.team == self.id) else {
                continue;
            };
            let Some(h) = self.sessions.get_mut(&m.id) else {
                continue;
            };
            h.here = true;
            let place = Place::of(e);
            let elsewhere = (h.waiting.as_ref())
                .and_then(|d| d.body.as_ref())
                .is_some_and(|b| {
                    let new = Place::shared(b);
                    let said = h.base.as_ref().map(Place::shared);
                    !place.is(&new) && said.is_none_or(|s| s != new)
                });
            let ask = match (m.ask, elsewhere) {
                (Ask::New, _) => Ask::New,
                (_, true) => Ask::Changed,
                (_, false) => Ask::No,
            };
            if h.base.as_ref().is_some_and(|b| b.production) {
                e.environment = guarded(e.environment.take(), true, ctx.labels);
            }
            if let Some(m) = &mut e.team {
                m.ask = ask;
            }
        }
    }
}

/// A session of the person that could go to the team, or a change to one that is there.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    /// The session here.
    pub entry: String,
    /// Its id in the team; `None`: new there.
    pub id: Option<String>,
    pub name: String,
    pub old: Option<Shared>,
    /// Without user names, notes and the query of a web address: those are ticked one by one (review S1).
    pub new: Result<Shared, Unfit>,
    pub fields: Vec<Field>,
}

impl Team {
    /// What the person may publish: sessions in the team's folder that aren't in the team, and those that differ.
    pub fn offers(&self, ctx: &Ctx<'_>) -> Vec<Offer> {
        if self.role().is_none() {
            return Vec::new();
        }
        (ctx.sessions.iter())
            .filter_map(|e| match mark(e) {
                Some(m) if m.team == self.id => {
                    self.change(e, self.sessions.get(&m.id)?, &m.id, ctx)
                }
                Some(_) => None,
                None if e.folder.first() == Some(&self.root) => Some(self.offer(e, ctx)),
                None => None,
            })
            .collect()
    }

    /// `e` as a new session of the team, from wherever it is.
    pub fn offer(&self, e: &Entry, ctx: &Ctx<'_>) -> Offer {
        let folder = match e.folder.split_first() {
            Some((r, rest)) if *r == self.root => rest,
            _ => &e.folder[..],
        };
        let prod = class(e.environment.as_deref(), ctx.labels).0;
        Offer {
            entry: e.id.clone(),
            id: None,
            name: e.name.clone(),
            old: None,
            new: Shared::of(e, folder, prod),
            fields: Vec::new(),
        }
    }

    fn change(&self, e: &Entry, h: &Held, id: &str, ctx: &Ctx<'_>) -> Option<Offer> {
        let old = h.base.as_ref().filter(|_| !h.gone)?;
        let mut fields = self.differs(e, h, ctx.labels);
        let own = |on: bool, f: Field| on.then_some(f);
        // Where the team says nothing, an editor may want to say something.
        fields.extend(own(
            old.environment.is_none() && !old.production && e.environment.is_some(),
            Field::Environment,
        ));
        fields.extend(own(
            old.term.is_none() && e.term.is_some(),
            Field::TerminalType,
        ));
        fields.extend(own(
            old.keepalive_secs.is_none() && e.ssh.keepalive_secs.is_some(),
            Field::KeepAlive,
        ));
        let timeout = e.ssh.connect_timeout_secs;
        fields.extend(own(
            old.connect_timeout_secs.is_none() && timeout.is_some(),
            Field::Timeout,
        ));
        fields.sort_unstable();
        fields.dedup();
        // User names and notes are personal until somebody ticks them.
        let mut said = fields.clone();
        said.retain(|f| !matches!(f, Field::User | Field::Notes));
        if said.is_empty() {
            return None;
        }
        let new = self.offer(e, ctx).new.map(|mine| {
            let mut b = old.clone();
            for f in &said {
                match f {
                    Field::Name => b.name.clone_from(&mine.name),
                    Field::Folder => b.folder.clone_from(&mine.folder),
                    Field::Kind => {
                        (b.kind, b.port) = (mine.kind, mine.port);
                        b.host.clone_from(&mine.host);
                        b.jump.clone_from(&mine.jump);
                        b.url.clone_from(&mine.url);
                    }
                    Field::Host => b.host.clone_from(&mine.host),
                    Field::Port => b.port = mine.port,
                    Field::Jump => b.jump.clone_from(&mine.jump),
                    Field::Address => b.url.clone_from(&mine.url),
                    Field::Environment => {
                        b.environment.clone_from(&mine.environment);
                        b.production = mine.production;
                    }
                    Field::TerminalType => b.term.clone_from(&mine.term),
                    Field::KeepAlive => b.keepalive_secs = mine.keepalive_secs,
                    Field::Timeout => b.connect_timeout_secs = mine.connect_timeout_secs,
                    Field::User | Field::Notes => {}
                }
            }
            b
        });
        Some(Offer {
            entry: e.id.clone(),
            id: Some(id.to_owned()),
            name: e.name.clone(),
            old: Some(old.clone()),
            new,
            fields,
        })
    }
}

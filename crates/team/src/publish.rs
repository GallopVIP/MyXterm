//! Writing into the folder: making and joining a team, the list of people, and versions of sessions. Only ever after the person
//! pressed a button, and only on top of what this computer knows is there (review M7, S3).

use crate::folder::{At, LIST, Storage};
use crate::keys::Private;
use crate::lines::{Invite, NotThis};
use crate::list::{self, BadList, Chain, MAX_OWNERS, MAX_PEOPLE, Person, Role, walk};
use crate::look::{Found, Lists};
use crate::session::{BadDoc, Doc, MAX_FILE, MAX_STEP, Shared, Unfit, file_name};
use crate::state::{Content, File, Held, MAX_SESSIONS, MAX_TEAMS, Standing, State, Team};
use myxterm_sessions::Entry;
use std::collections::BTreeMap;

/// Why something wasn't done. Nothing was written unless it says otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The folder can't be read or written: the system's words.
    Folder(String),
    /// There is no team in the folder.
    NoTeam,
    /// Its list of people can't be used.
    List(BadList),
    /// Not the team of the invitation, or an older list than the invitation's.
    NotThis(NotThis),
    /// This computer is in this team already.
    Already,
    TooManyTeams,
    /// This computer may not sign that.
    NotAllowed,
    /// Somebody else has changed it since; the version that waits comes first.
    Changed,
    /// A newer MyXterm wrote it, with things this one doesn't know.
    Newer,
    /// The team is full.
    Full,
    /// It breaks a rule.
    Unfit(Unfit),
    /// The name of the team, or a person's name or key, can't be used or is taken.
    Name,
    /// The keychain or the random numbers of the system: its words.
    System(String),
}

impl From<std::io::Error> for Refused {
    fn from(e: std::io::Error) -> Refused {
        Refused::Folder(e.to_string())
    }
}

impl From<BadList> for Refused {
    fn from(e: BadList) -> Refused {
        match e {
            BadList::People(_) => Refused::Name,
            BadList::Chain(_) => Refused::NotAllowed,
            BadList::Full => Refused::Full,
            e => Refused::List(e),
        }
    }
}

/// What this person calls things in the new team.
#[derive(Debug, Clone, Default)]
pub struct Me {
    pub name: String,
    /// The user name to sign in with, where the team gives none.
    pub user: Option<String>,
    /// The folder's path on this computer.
    pub folder: String,
    /// Names of the top folders among the sessions here.
    pub tops: Vec<String>,
    pub now: u64,
}

/// The team's folder among the sessions: where its sessions are already, else its name, with a number when that is taken.
fn root(name: &str, id: &str, sessions: &[Entry], tops: &[String]) -> String {
    let ours = (sessions.iter())
        .find(|e| e.team.as_ref().is_some_and(|m| m.team == id))
        .and_then(|e| e.folder.first());
    if let Some(r) = ours {
        return r.clone();
    }
    let clean: String = (name.chars())
        .map(|c| if matches!(c, '/' | '\\') { '-' } else { c })
        .take(56)
        .collect();
    let clean = myxterm_sessions::validate_folder_name(&clean).unwrap_or_else(|_| "Team".into());
    let free = |n: &String| !tops.iter().any(|t| t.to_lowercase() == n.to_lowercase());
    (1..)
        .map(|n| {
            if n == 1 {
                clean.clone()
            } else {
                format!("{clean} {n}")
            }
        })
        .find(free)
        .unwrap_or(clean)
}

/// The folder's list, when there is exactly one and it can be read.
fn read_chain(store: &dyn Storage) -> Result<Chain, Refused> {
    let l = store.list()?;
    let Some(first) = l.lists.first() else {
        return Err(Refused::NoTeam);
    };
    let main = store.read(At::Root, &first.name, list::MAX_FILE)?;
    Chain::parse(&main).map_err(Refused::List)
}

/// What the page shows of a folder before anybody joins.
#[derive(Debug, Clone, PartialEq)]
pub struct Peek {
    pub id: String,
    /// The team's name for itself. Anybody can write any name; the code is what is compared.
    pub name: String,
    pub code: String,
    pub people: Vec<Person>,
}

pub fn peek(store: &dyn Storage) -> Result<Peek, Refused> {
    let c = read_chain(store)?;
    Ok(Peek {
        id: c.id().to_owned(),
        name: c.last().team.clone(),
        code: list::team_code(c.id()),
        people: c.last().people.clone(),
    })
}

impl State {
    fn free(&self, id: &str) -> Result<(), Refused> {
        if self.team(id).is_some() {
            return Err(Refused::Already);
        }
        if self.teams.len() >= MAX_TEAMS {
            return Err(Refused::TooManyTeams);
        }
        Ok(())
    }

    /// Joins the team in the folder. `line`: the invitation; without it the team stays "not checked" (review M2).
    pub fn join(
        &mut self,
        store: &dyn Storage,
        line: Option<&Invite>,
        me: &Me,
        sessions: &[Entry],
    ) -> Result<String, Refused> {
        let c = read_chain(store)?;
        if let Some(i) = line {
            i.fits(&c).map_err(Refused::NotThis)?;
        }
        self.free(c.id())?;
        let mut t = Team {
            id: c.id().to_owned(),
            folder: me.folder.clone(),
            root: root(&c.last().team, c.id(), sessions, &me.tops),
            checked: line.is_some(),
            my_name: me.name.clone(),
            user: me.user.clone(),
            joined: me.now,
            first: true,
            ..Team::default()
        };
        t.hold(&c, c.lists().len() - 1, me.now);
        let id = t.id.clone();
        self.teams.push(t);
        Ok(id)
    }

    /// Makes a team in the folder. A team that is there already is replaced for everybody: the page asks first.
    pub fn found(
        &mut self,
        store: &dyn Storage,
        name: &str,
        me: &Me,
        key: &Private,
        secret: &str,
    ) -> Result<String, Refused> {
        self.free("")?;
        let c = Chain::found(name.trim(), me.name.trim(), key, me.now)?;
        store.write(At::Root, LIST, &c.to_bytes())?;
        let mut t = Team {
            id: c.id().to_owned(),
            folder: me.folder.clone(),
            root: root(name, c.id(), &[], &me.tops),
            checked: true,
            my_name: me.name.trim().to_owned(),
            user: me.user.clone(),
            me: Some(key.key()),
            secret: secret.to_owned(),
            joined: me.now,
            first: true,
            ..Team::default()
        };
        t.hold(&c, 0, me.now);
        let id = t.id.clone();
        self.teams.push(t);
        Ok(id)
    }
}

/// A session or a removal to be published.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// `id`: `None` for one that is new in the team.
    Session {
        id: Option<String>,
        body: Box<Shared>,
    },
    /// The version this computer has taken, once more: the file is gone, damaged, unsigned or by somebody who has left.
    Again(String),
    Remove(String),
}

impl Team {
    pub fn invite(&self) -> Option<String> {
        let c = Chain::parse(self.chain.as_bytes()).ok()?;
        Some(Invite::of(&c).line())
    }

    /// The person has typed the code or pasted an invitation later.
    pub fn check(&mut self, typed: &str) -> bool {
        let line = Invite::parse(typed)
            .is_ok_and(|i| i.id == self.id && self.lists.get(i.rev as usize - 1) == Some(&i.hash));
        self.checked |= line || list::is_code(typed, &self.id);
        self.checked
    }

    /// Writes a list with `people` after the one that holds. Owners only.
    fn change_people(
        &mut self,
        store: &dyn Storage,
        people: Vec<Person>,
        by: &Private,
        now: u64,
    ) -> Result<(), Refused> {
        if self.role() != Some(Role::Owner) || self.me != Some(by.key()) {
            return Err(Refused::NotAllowed);
        }
        let own = Chain::parse(self.chain.as_bytes()).map_err(Refused::List)?;
        // On top of what is there now. A list that is gone or damaged is put back this way, a newer one isn't lost.
        match read_chain(store) {
            Ok(c) if c.hashes() == own.hashes() => {}
            Ok(c) if walk(&own.hashes(), &c, None).stop == list::Stop::Older => {}
            Err(
                Refused::NoTeam
                | Refused::List(BadList::Format | BadList::Chain(_) | BadList::People(_)),
            ) => {}
            Ok(_) => return Err(Refused::Changed),
            Err(e) => return Err(e),
        }
        let c = if people == own.last().people {
            own
        } else {
            own.with(people, by, now)?
        };
        store.write(At::Root, LIST, &c.to_bytes())?;
        self.hold(&c, c.lists().len() - 1, now);
        self.found.lists = Lists::Fine;
        Ok(())
    }

    /// Adds somebody, or gives them another role.
    pub fn add_person(
        &mut self,
        store: &dyn Storage,
        p: Person,
        by: &Private,
        now: u64,
    ) -> Result<(), Refused> {
        let mut people = self.people.clone();
        match people.iter_mut().find(|x| x.key == p.key) {
            Some(x) => *x = p,
            None => people.push(p),
        }
        let owners = people.iter().filter(|p| p.role == Role::Owner).count();
        if people.len() > MAX_PEOPLE || owners > MAX_OWNERS {
            return Err(Refused::Full);
        }
        self.change_people(store, people, by, now)
    }

    /// Takes somebody off the list. The last owner can't be.
    pub fn remove_person(
        &mut self,
        store: &dyn Storage,
        key: &crate::keys::Key,
        by: &Private,
        now: u64,
    ) -> Result<(), Refused> {
        let mut people = self.people.clone();
        people.retain(|p| p.key != *key);
        if !people.iter().any(|p| p.role == Role::Owner) {
            return Err(Refused::NotAllowed);
        }
        self.change_people(store, people, by, now)
    }

    /// Puts the list this computer holds back into the folder.
    pub fn restore_list(
        &mut self,
        store: &dyn Storage,
        by: &Private,
        now: u64,
    ) -> Result<(), Refused> {
        self.change_people(store, self.people.clone(), by, now)
    }

    /// Sessions whose last version was signed by somebody who isn't in the team now: they are to be signed again (review S3).
    /// `true`: everything that was ever taken of it came from people who have left.
    pub fn orphans(&self) -> Vec<(String, bool)> {
        (self.sessions.iter())
            .filter(|(_, h)| h.base.is_some() && !h.gone)
            .filter(|(_, h)| h.by.is_some_and(|k| !self.has(&k)))
            .map(|(id, h)| (id.clone(), !h.signers.iter().any(|k| self.has(k))))
            .collect()
    }

    /// Writes one version. On success the team's list here says so already.
    pub fn publish(
        &mut self,
        store: &dyn Storage,
        item: &Item,
        by: &Private,
        now: u64,
    ) -> Result<String, Refused> {
        if self.role().is_none() || self.me != Some(by.key()) {
            return Err(Refused::NotAllowed);
        }
        let id = match item {
            Item::Session { id: Some(id), .. } | Item::Again(id) | Item::Remove(id) => id.clone(),
            Item::Session { id: None, .. } => crate::random_hex::<8>().map_err(Refused::System)?,
        };
        let held = self.sessions.get(&id).cloned().unwrap_or_default();
        if held.waiting.is_some() {
            return Err(Refused::Changed);
        }
        if held.unknown > 0 {
            return Err(Refused::Newer);
        }
        if held.rev == 0 && self.sessions.len() >= MAX_SESSIONS {
            return Err(Refused::Full);
        }
        let name = file_name(&id).ok_or(Refused::NotAllowed)?;
        let again = matches!(item, Item::Again(_));
        let highest = self.highest_now(store, &id, &held, again)?;
        let body = match item {
            Item::Session { body, .. } => Ok(&**body),
            Item::Again(_) if held.gone => Err(held.name.as_str()),
            Item::Again(_) => Ok(held.base.as_ref().ok_or(Refused::NotAllowed)?),
            Item::Remove(_) => Err(held.name.as_str()),
        };
        let (bytes, d) =
            Doc::write(&self.id, &id, highest + 1, body, by, now).map_err(|e| match e {
                BadDoc::Unfit(u) => Refused::Unfit(u),
                _ => Refused::NotAllowed,
            })?;
        store.write(At::Sessions, &name, &bytes)?;
        let h = self.sessions.entry(id.clone()).or_insert(Held {
            name: d.name.clone(),
            ..Held::default()
        });
        (h.rev, h.at, h.highest, h.standing) = (d.rev, now, d.rev, Standing::Fine);
        h.hash.clone_from(&d.hash);
        h.name.clone_from(&d.name);
        h.by = Some(d.by);
        h.signers.insert(d.by);
        h.gone = d.body.is_none();
        if d.body.is_some() {
            h.base.clone_from(&d.body);
        }
        // Read once more by the next pass: it is young.
        self.files.remove(&name);
        Ok(id)
    }

    /// Reads the files of one session as they are now. The highest number in them, or an error when somebody was faster.
    fn highest_now(
        &self,
        store: &dyn Storage,
        id: &str,
        held: &Held,
        again: bool,
    ) -> Result<u64, Refused> {
        let mut highest = held.highest.max(held.rev);
        let limit = highest + MAX_STEP;
        let own = file_name(id).unwrap_or_default();
        let known = |f: &File| matches!(&f.what, Content::Signed { id: i, .. } if i == id);
        let others = (self.files.iter()).filter(|(n, f)| known(f) && **n != own);
        for name in others.map(|(n, _)| n.as_str()).chain([own.as_str()]) {
            let b = match store.read(At::Sessions, name, MAX_FILE) {
                Ok(b) => b,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(_) if again => continue,
                Err(e) => return Err(e.into()),
            };
            match Doc::parse(&b, &self.id) {
                Ok(d) if d.id == id => {
                    let newer = d.rev > held.rev || (d.rev == held.rev && d.hash != held.hash);
                    if self.has(&d.by) && newer && !again {
                        return Err(Refused::Changed);
                    }
                    if d.unknown > 0 && self.has(&d.by) {
                        return Err(Refused::Newer);
                    }
                    // A number nobody would follow is no reason to go there.
                    if d.rev <= limit {
                        highest = highest.max(d.rev);
                    }
                }
                Err(BadDoc::Newer) => return Err(Refused::Newer),
                // Damaged, unsigned or another team's: only "publish my version again" writes over it.
                Ok(_) | Err(_) if name == own && !again && held.rev > 0 => {
                    return Err(Refused::Changed);
                }
                _ => {}
            }
        }
        Ok(highest)
    }

    /// The local state after a new membership starts anew.
    pub fn reset_found(&mut self) {
        self.found = Found::default();
        self.files = BTreeMap::new();
    }
}

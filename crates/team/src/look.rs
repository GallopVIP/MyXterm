//! Reading the folder: which list of people holds, and which files are the newest versions of the sessions. Decides nothing
//! about the sessions here; that is [`crate::plan`].

use crate::folder::{At, Listing, Object, Storage};
use crate::list::{self, BadList, Chain, Person, Stop, walk};
use crate::session::{BadDoc, Doc, MAX_FILE, MAX_STEP};
use crate::state::{Content, File, MAX_SESSIONS, Standing, Team, Why};
use std::collections::{BTreeMap, HashMap};
use std::io;

/// Most bytes of sessions that a pass reads by itself: somebody who touches every file must not keep this computer and its
/// line busy (review S8).
pub const BUDGET: usize = 4 << 20;
/// A file that is this young when it is read is read once more: many shares count time in steps of two seconds.
const YOUNG_SECS: u64 = 3;

/// How the list of people in the folder stands to the one that holds here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Lists {
    #[default]
    Fine,
    Missing,
    /// None in the folder is a list.
    Damaged,
    Newer,
    /// The folder went back to an older one.
    Older,
    /// The folder is another team's now: its id.
    OtherTeam(String),
    /// Two lists that both go on from the same one.
    Two,
    /// The owners change, or the lists part before the one that holds here: waits for a yes.
    Ask(Box<Offer>),
}

/// A list that waits for the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// What a yes is given to.
    pub hash: String,
    pub people: Vec<Person>,
    /// It doesn't go on from the list that holds here.
    pub split: bool,
}

/// What the last pass found, for the page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    pub lists: Lists,
    /// The lists in the folder when they were read last.
    seen: Vec<Object>,
    /// Files that aren't used, by reason.
    pub bad: BTreeMap<Why, usize>,
    /// There are more files than are looked at, or more sessions than a team may have.
    pub too_many: bool,
    /// Not everything was read; the next pass goes on.
    pub rest: bool,
    /// Bytes of sessions read by the last pass.
    pub read: usize,
}

fn why(e: BadDoc) -> Why {
    match e {
        BadDoc::Format => Why::Damaged,
        BadDoc::Newer => Why::Newer,
        BadDoc::Team => Why::OtherTeam,
        BadDoc::Unsigned => Why::Unsigned,
        BadDoc::Unfit(_) => Why::Refused,
    }
}

impl Team {
    /// Looks at the folder. `yes`: the hash of the list the person has agreed to. `budget`: most bytes to read.
    pub fn look(
        &mut self,
        store: &dyn Storage,
        yes: Option<&str>,
        budget: usize,
        now: u64,
    ) -> io::Result<()> {
        let l = store.list()?;
        self.read_lists(store, &l.lists, yes, now);
        self.read_sessions(store, &l, budget, now);
        Ok(())
    }

    fn read_lists(&mut self, store: &dyn Storage, all: &[Object], yes: Option<&str>, now: u64) {
        if yes.is_none() && !all.is_empty() && self.found.seen == all {
            return;
        }
        let (mut chains, mut bad, mut other) = (Vec::new(), None, None);
        for o in all {
            let read = store.read(At::Root, &o.name, list::MAX_FILE);
            match read
                .map_err(|_| BadList::Format)
                .and_then(|b| Chain::parse(&b))
            {
                Ok(c) if c.id() == self.id => chains.push(c),
                Ok(c) => other = other.or(Some(c.id().to_owned())),
                Err(e) => bad = bad.or(Some(e)),
            }
        }
        self.found.seen = all.to_vec();
        chains.sort_by_key(|c| std::cmp::Reverse(c.lists().len()));
        let Some(longest) = chains.first() else {
            self.found.lists = match (other, bad) {
                (Some(id), _) => Lists::OtherTeam(id),
                (None, Some(BadList::Newer)) => Lists::Newer,
                (None, Some(_)) => Lists::Damaged,
                (None, None) => Lists::Missing,
            };
            return;
        };
        let hashes = longest.hashes();
        let one = (chains[1..].iter()).all(|c| hashes.starts_with(&c.hashes()));
        let agreed = yes.is_some_and(|y| hashes.last().is_some_and(|h| h == y));
        if !one && !agreed {
            self.found.lists = Lists::Two;
            return;
        }
        let w = walk(&self.lists, longest, yes);
        if let Some(to) = w.to {
            self.hold(longest, to, now);
        }
        let offer = |hash: String, split| {
            let people = longest.last().people.clone();
            Lists::Ask(Box::new(Offer {
                hash,
                people,
                split,
            }))
        };
        self.found.lists = match w.stop {
            Stop::No => Lists::Fine,
            Stop::Older => Lists::Older,
            Stop::Owners(h) => offer(h, false),
            Stop::Split(h) => offer(h, true),
            Stop::OtherTeam => Lists::OtherTeam(longest.id().to_owned()),
        };
    }

    fn read_sessions(&mut self, store: &dyn Storage, l: &Listing, budget: usize, now: u64) {
        let (mut read, mut rest) = (0, false);
        let mut docs: HashMap<String, Doc> = HashMap::new();
        if !l.cut {
            let there: std::collections::BTreeSet<&str> =
                l.sessions.iter().map(|o| o.name.as_str()).collect();
            self.files.retain(|n, _| there.contains(n.as_str()));
        }
        // Goes on where the last pass had to stop, so that files at the front can't keep the others from being read.
        let from = l.sessions.partition_point(|o| o.name < self.next);
        self.next.clear();
        for o in l.sessions[from..].iter().chain(&l.sessions[..from]) {
            let known = (self.files.get(&o.name)).is_some_and(|f| {
                let settled = f.sure || now.saturating_sub(f.read) < YOUNG_SECS;
                (f.size, f.stamp) == (o.size, o.stamp) && settled
            });
            if known {
                continue;
            }
            let size = usize::try_from(o.size).unwrap_or(usize::MAX);
            if size <= MAX_FILE && read + size > budget {
                if !rest {
                    self.next.clone_from(&o.name);
                }
                rest = true;
                continue;
            }
            let what = if size > MAX_FILE {
                Content::Bad(Why::Damaged)
            } else {
                read += size;
                match self.read_one(store, &o.name) {
                    Ok(d) => {
                        let c = Content::Signed {
                            id: d.id.clone(),
                            rev: d.rev,
                            hash: d.hash.clone(),
                            by: d.by,
                        };
                        docs.insert(o.name.clone(), d);
                        c
                    }
                    Err(w) => Content::Bad(w),
                }
            };
            let again = (self.files.get(&o.name))
                .is_some_and(|f| (f.size, f.stamp) == (o.size, o.stamp) && !f.sure);
            let f = File {
                size: o.size,
                stamp: o.stamp,
                read: now,
                sure: again || o.stamp / 1_000_000_000 + YOUNG_SECS < now,
                what,
            };
            self.files.insert(o.name.clone(), f);
        }
        self.found.bad.clear();
        for f in self.files.values() {
            if let Content::Bad(w) = f.what {
                *self.found.bad.entry(w).or_default() += 1;
            }
        }
        (self.found.read, self.found.rest, self.found.too_many) = (read, rest, l.cut);
        self.newest(store, &docs, now);
    }

    fn read_one(&self, store: &dyn Storage, name: &str) -> Result<Doc, Why> {
        let b = (store.read(At::Sessions, name, MAX_FILE)).map_err(|_| Why::Damaged)?;
        Doc::parse(&b, &self.id).map_err(why)
    }

    /// Finds the newest version of every session among the files.
    fn newest(&mut self, store: &dyn Storage, docs: &HashMap<String, Doc>, now: u64) {
        struct One<'a> {
            file: &'a str,
            rev: u64,
            hash: &'a str,
            known: bool,
        }
        // Somebody who was taken off the list signs nothing any more: what waited from them is dropped.
        let keys: Vec<_> = self.people.iter().map(|p| p.key).collect();
        for h in self.sessions.values_mut() {
            if h.waiting.as_ref().is_some_and(|d| !keys.contains(&d.by)) {
                (h.waiting, h.held_back) = (None, false);
            }
        }
        self.sessions
            .retain(|_, h| h.rev > 0 || h.waiting.is_some());
        let files = std::mem::take(&mut self.files);
        let mut by_id: BTreeMap<&str, Vec<One<'_>>> = BTreeMap::new();
        for (name, f) in &files {
            if let Content::Signed { id, rev, hash, by } = &f.what {
                by_id.entry(id).or_default().push(One {
                    file: name,
                    rev: *rev,
                    hash,
                    known: keys.contains(by),
                });
            }
        }
        let bad_at = |id: &str| match files.get(&format!("{id}.toml")).map(|f| &f.what) {
            Some(Content::Bad(w)) => Standing::Bad(*w),
            _ => Standing::Missing,
        };
        for (id, h) in &mut self.sessions {
            if !by_id.contains_key(id.as_str()) {
                h.standing = bad_at(id);
            }
        }
        for (id, all) in by_id {
            let held = self.sessions.get(id);
            let (top, hash) = held.map_or((0, ""), |h| h.top());
            let fits = |o: &&One<'_>| o.known && o.rev <= top + MAX_STEP;
            let Some(best) = all.iter().filter(fits).max_by_key(|o| o.rev) else {
                if let Some(h) = self.sessions.get_mut(id) {
                    h.standing = match bad_at(id) {
                        Standing::Missing => Standing::Stranger,
                        s => s,
                    };
                }
                continue;
            };
            let two = |rev: u64, hash: &str| {
                (all.iter()).any(|o| o.known && o.rev == rev && o.hash != hash)
            };
            let standing = if best.rev < top {
                Standing::Older
            } else if two(best.rev, best.hash) || (best.rev == top && best.hash != hash) {
                Standing::Two
            } else {
                Standing::Fine
            };
            if held.is_none() && self.sessions.len() >= MAX_SESSIONS {
                self.found.too_many = true;
                continue;
            }
            let doc = (standing == Standing::Fine && best.rev > top)
                .then(|| match docs.get(best.file) {
                    Some(d) => Some(d.clone()),
                    // Read earlier, when its signer wasn't in the team yet, or another version was the newest.
                    None => {
                        let b = store.read(At::Sessions, best.file, MAX_FILE).ok()?;
                        Doc::parse(&b, &self.id)
                            .ok()
                            .filter(|d| d.hash == best.hash)
                    }
                })
                .flatten();
            if held.is_none() && doc.is_none() {
                continue;
            }
            let h = self.sessions.entry(id.to_owned()).or_default();
            h.standing = standing;
            h.highest = h.highest.max(best.rev);
            if let Some(d) = doc {
                if h.name.is_empty() {
                    h.name.clone_from(&d.name);
                }
                h.waiting = Some(d);
                self.moved = now;
            }
        }
        self.files = files;
    }
}

#![allow(dead_code)]

use myxterm_sessions::Entry;
use myxterm_team::keys::Private;
use myxterm_team::list::{Chain, Person, Role};
use myxterm_team::session::Shared;

pub fn key(n: u8) -> Private {
    Private::from_bytes(&[n; 32]).expect("32 bytes")
}

pub fn person(name: &str, n: u8, role: Role) -> Person {
    Person {
        name: name.into(),
        key: key(n).key(),
        role,
    }
}

pub fn owner(name: &str, n: u8) -> Person {
    person(name, n, Role::Owner)
}

pub fn editor(name: &str, n: u8) -> Person {
    person(name, n, Role::Editor)
}

/// Anna (1) made the team, Ben (2) edits.
pub fn team() -> Chain {
    let c = Chain::found("Net ops", "Anna", &key(1), 100).expect("a team");
    c.with(vec![owner("Anna", 1), editor("Ben", 2)], &key(1), 200)
        .expect("a second list")
}

pub fn shared(name: &str, host: &str) -> Shared {
    Shared {
        name: name.into(),
        host: host.into(),
        ..Shared::default()
    }
}

pub fn entry(id: &str, name: &str, host: &str) -> Entry {
    Entry {
        id: id.into(),
        name: name.into(),
        host: host.into(),
        ..Entry::default()
    }
}

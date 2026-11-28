//! A small service, written as such code usually is.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

/// What can go wrong.
#[derive(Debug)]
pub enum Error {
    NotFound(String),
    Invalid { field: &'static str, reason: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(key) => write!(f, "{key} not found"),
            Self::Invalid { field, reason } => write!(f, "{field}: {reason}"),
        }
    }
}

impl std::error::Error for Error {}

/// A user record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct User {
    pub id: u64,
    pub name: String,
    pub roles: Vec<String>,
}

/// Users by id, shared between threads.
#[derive(Default, Clone)]
pub struct Store {
    users: Arc<Mutex<HashMap<u64, User>>>,
}

impl Store {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&self, user: User) -> Result<(), Error> {
        if user.name.trim().is_empty() {
            return Err(Error::Invalid { field: "name", reason: "empty".to_owned() });
        }
        let mut users = self.users.lock().expect("lock poisoned");
        users.insert(user.id, user);
        Ok(())
    }

    pub fn get(&self, id: u64) -> Result<User, Error> {
        let users = self.users.lock().expect("lock poisoned");
        users.get(&id).cloned().ok_or_else(|| Error::NotFound(id.to_string()))
    }

    pub fn with_role<'a>(&self, role: &'a str) -> impl Iterator<Item = User> + 'a {
        let users = self.users.lock().expect("lock poisoned");
        let mut found: Vec<User> = users.values().filter(|u| u.roles.iter().any(|r| r == role)).cloned().collect();
        found.sort_by_key(|u| u.id);
        found.into_iter()
    }

    pub fn rename(&self, id: u64, name: &str) -> Result<User, Error> {
        let mut users = self.users.lock().expect("lock poisoned");
        let Some(user) = users.get_mut(&id) else {
            return Err(Error::NotFound(id.to_string()));
        };
        user.name = name.to_owned();
        Ok(user.clone())
    }
}

pub async fn serve(store: Store, ids: &[u64]) -> Result<usize, Error> {
    let mut count = 0;
    for &id in ids {
        match store.get(id) {
            Ok(user) if user.roles.is_empty() => continue,
            Ok(user) => {
                count += user.roles.len();
            }
            Err(Error::NotFound(_)) => {}
            Err(other) => return Err(other),
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inserts_and_reads() {
        let store = Store::new();
        let user = User { id: 1, name: "ann".into(), roles: vec!["admin".into()] };
        store.insert(user.clone()).unwrap();
        assert_eq!(store.get(1).unwrap(), user);
        assert!(matches!(store.get(2), Err(Error::NotFound(_))));
    }
}

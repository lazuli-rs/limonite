use std::collections::BTreeMap;
use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum Error {
    #[error("no such item: {0}")]
    Unknown(String),
    #[error("only {have} of {name} left, wanted {want}")]
    Short { name: String, have: u32, want: u32 },
}

#[derive(Default)]
pub struct Inventory {
    items: BTreeMap<String, u32>,
}

impl Inventory {
    pub fn add(&mut self, name: &str, n: u32) {
        *self.items.entry(name.to_string()).or_default() += n;
    }

    pub fn take(&mut self, name: &str, n: u32) -> Result<u32, Error> {
        let have = self.items.get_mut(name).ok_or_else(|| Error::Unknown(name.to_string()))?;
        if *have < n {
            return Err(Error::Short { name: name.to_string(), have: *have, want: n });
        }
        *have -= n;
        Ok(*have)
    }

    pub fn report(&self) -> String {
        self.items.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(", ")
    }
}

use super::Error;
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Identity {
    pub name: Option<String>,
    pub email: Option<String>,
}

impl Identity {
    pub fn new(name: String, email: String) -> Result<Self, Error> {
        if !valid(&name, 256, true) || !valid(&email, 320, false) || !email.contains('@') {
            return Err(Error::InvalidIdentity);
        }
        Ok(Self {
            name: Some(name),
            email: Some(email),
        })
    }
}

pub fn complete(identity: &Identity) -> bool {
    identity
        .name
        .as_deref()
        .is_some_and(|name| valid(name, 256, true) && !name.trim().is_empty())
        && identity.email.as_deref().is_some_and(|email| {
            valid(email, 320, false) && email.contains('@') && !email.trim().is_empty()
        })
}

fn valid(value: &str, maximum: usize, allow_spaces: bool) -> bool {
    !value.is_empty()
        && value.len() <= maximum
        && !value
            .chars()
            .any(|character| character.is_control() || (!allow_spaces && character.is_whitespace()))
}

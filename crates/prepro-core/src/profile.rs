//! "You": who is using this computer, shown top left of Production Home.
//!
//! You are a crew member like anyone else (People → Crew); this computer
//! remembers which one in its own settings (`.device/`, never synced). One
//! person can hold several jobs, such as a producer who also directs: each
//! job is its own crew line under the same name, the way crew lists print
//! them. Whoever makes a production starts as its producer.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::device;
use crate::error::{Error, Result};
use crate::people::{CrewMember, CrewPatch};
use crate::workspace::Workspace;

/// This computer's person in the production.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// Their main crew line.
    pub id: Uuid,
    pub name: String,
    /// Every job they hold, main one first ("Producer", "Director").
    pub roles: Vec<String>,
}

/// What a person can change about themselves.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfilePatch {
    pub name: Option<String>,
    /// Also directs (adds or removes a Director line under their name).
    pub director: Option<bool>,
}

fn lines<'a>(crew: &'a [CrewMember], name: &str) -> Vec<&'a CrewMember> {
    crew.iter()
        .filter(|c| !name.trim().is_empty() && c.name.trim().eq_ignore_ascii_case(name.trim()))
        .collect()
}

impl Workspace {
    /// You, if this computer knows who you are yet. `known_as` is the name
    /// a sync server knows you by, used until this computer has its own.
    pub fn me(&self) -> Option<Profile> {
        self.me_or(None)
    }

    pub fn me_or(&self, known_as: Option<&str>) -> Option<Profile> {
        let crew = self.crew();
        let mine = device::load(self.project().root())
            .ok()
            .and_then(|s| s.me)
            .and_then(|id| crew.iter().find(|c| c.id == id));
        let main = match (mine, known_as.filter(|n| !n.trim().is_empty())) {
            (Some(m), _) => m,
            (None, Some(n)) => match lines(&crew, n).first() {
                Some(m) => m,
                None => {
                    return Some(Profile {
                        id: Uuid::nil(),
                        name: n.trim().to_owned(),
                        roles: Vec::new(),
                    });
                }
            },
            (None, None) => return None,
        };
        let id = main.id;
        let mut roles = vec![main.role.clone()];
        for c in lines(&crew, &main.name) {
            if c.id != id && !c.role.trim().is_empty() && !roles.contains(&c.role) {
                roles.push(c.role.clone());
            }
        }
        roles.retain(|r| !r.trim().is_empty());
        Some(Profile {
            id,
            name: main.name.clone(),
            roles,
        })
    }

    /// Sets your name (and whether you also direct). The first time, it
    /// makes your crew line: the producer, since you made the production.
    pub fn set_me(&mut self, patch: &ProfilePatch) -> Result<Profile> {
        let root = self.project().root().to_path_buf();
        let mut settings = device::load(&root)?;
        let name = patch.name.as_deref().map(str::trim);
        if name == Some("") {
            return Err(Error::Invalid("type your name".into()));
        }
        let main = settings
            .me
            .and_then(|id| self.crew().into_iter().find(|c| c.id == id));
        let main = match main {
            Some(m) => m,
            None => {
                let Some(name) = name else {
                    return Err(Error::Invalid("type your name".into()));
                };
                // Already on the crew list under this name? That's you.
                let crew = self.crew();
                let found = lines(&crew, name).first().map(|c| (*c).clone());
                let m = match found {
                    Some(m) => m,
                    None => {
                        let before: Vec<Uuid> = crew.iter().map(|c| c.id).collect();
                        let after = self.add_crew(&CrewPatch {
                            name: Some(name.to_owned()),
                            role: Some("Producer".into()),
                            department: Some("Production".into()),
                            ..Default::default()
                        })?;
                        after
                            .into_iter()
                            .find(|c| !before.contains(&c.id))
                            .expect("just added")
                    }
                };
                settings.me = Some(m.id);
                device::save(&root, &settings)?;
                m
            }
        };
        let old = main.name.clone();
        if let Some(name) = name
            && name != old
        {
            self.rename_person(&old, name)?;
            for c in lines(&self.crew(), &old)
                .into_iter()
                .map(|c| c.id)
                .collect::<Vec<_>>()
            {
                self.update_crew(
                    c,
                    &CrewPatch {
                        name: Some(name.to_owned()),
                        ..Default::default()
                    },
                )?;
            }
        }
        let name = name.unwrap_or(&old).to_owned();
        if let Some(director) = patch.director {
            let crew = self.crew();
            let existing: Vec<Uuid> = lines(&crew, &name)
                .into_iter()
                .filter(|c| c.role.trim().eq_ignore_ascii_case("Director") && c.id != main.id)
                .map(|c| c.id)
                .collect();
            if director && existing.is_empty() && !main.role.eq_ignore_ascii_case("Director") {
                self.add_crew(&CrewPatch {
                    name: Some(name.clone()),
                    role: Some("Director".into()),
                    department: Some("Direction".into()),
                    phone: Some(main.phone.clone()),
                    email: Some(main.email.clone()),
                })?;
            } else if !director {
                for id in existing {
                    self.remove_crew(id)?;
                }
            }
        }
        self.me()
            .ok_or_else(|| Error::Invalid("your crew line was removed".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_maker_is_the_producer_and_can_also_direct() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "X").unwrap();
        assert!(ws.me().is_none());
        assert!(
            ws.set_me(&ProfilePatch::default()).is_err(),
            "needs a name first"
        );
        let me = ws
            .set_me(&ProfilePatch {
                name: Some(" Jo Park ".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(
            (me.name.as_str(), me.roles.clone()),
            ("Jo Park", vec!["Producer".to_owned()])
        );
        let me = ws
            .set_me(&ProfilePatch {
                director: Some(true),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(me.roles, ["Producer", "Director"]);
        assert_eq!(ws.crew().len(), 2, "one crew line per job");
        let me = ws
            .set_me(&ProfilePatch {
                name: Some("Jo Park-Lee".into()),
                ..Default::default()
            })
            .unwrap();
        assert!(
            ws.crew().iter().all(|c| c.name == "Jo Park-Lee"),
            "a new name moves every line"
        );
        assert_eq!(me.roles.len(), 2);
        let me = ws
            .set_me(&ProfilePatch {
                director: Some(false),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(me.roles, ["Producer"]);
        assert_eq!(ws.crew().len(), 1);
        // Kept on this computer only, and found again after reopening.
        let root = ws.project().root().to_path_buf();
        drop(ws);
        let ws = Workspace::open(&root).unwrap();
        assert_eq!(ws.me().unwrap().name, "Jo Park-Lee");
    }

    #[test]
    fn someone_already_on_the_crew_list_is_matched() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "X").unwrap();
        ws.add_crew(&CrewPatch {
            name: Some("Ana Ruiz".into()),
            role: Some("Gaffer".into()),
            ..Default::default()
        })
        .unwrap();
        let me = ws
            .set_me(&ProfilePatch {
                name: Some("ana ruiz".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(me.roles, ["Gaffer"]);
        assert_eq!(ws.crew().len(), 1);
    }
}

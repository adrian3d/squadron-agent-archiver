use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The options of Settings › Extensions; the defaults mirror `extension.json`.
#[derive(Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Options {
    pub minutes: u32,
    pub auto: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            minutes: 15,
            auto: true,
        }
    }
}

impl Options {
    pub fn parse(json: &str) -> Self {
        serde_json::from_str(json).unwrap_or_default()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Settings {
    /// Chosen before the choice went by Jira project: still the choice of a project not set yet.
    pub statuses: Vec<String>,
    pub projects: BTreeMap<String, Vec<String>>,
}

impl Settings {
    pub fn chosen(&self, project: &str) -> &[String] {
        self.projects.get(project).unwrap_or(&self.statuses)
    }

    /// The agent's own statuses, when it has some, win over those of its Jira project.
    pub fn archives(&self, tag: &Tag, status: &str) -> bool {
        tag.statuses
            .as_deref()
            .unwrap_or_else(|| self.chosen(jira_project(&tag.key)))
            .iter()
            .any(|s| s.eq_ignore_ascii_case(status.trim()))
    }

    /// The Jira projects with a rule or a followed agent.
    pub fn known_projects(&self, tags: &Tags) -> Vec<String> {
        let mut list: BTreeSet<String> = self.projects.keys().cloned().collect();
        list.extend(tags.values().map(|t| jira_project(&t.key).to_string()));
        list.into_iter().collect()
    }
}

pub fn project_key(text: &str) -> Option<String> {
    let key = text.trim().to_ascii_uppercase();
    is_key(&format!("{key}-1")).then_some(key)
}

const DETAIL: usize = 60;

/// The line of the Overview: Squadron refuses a `detail` longer than 60 characters.
pub fn waiting(sites: usize, refused: &[String], held: usize) -> (u32, Option<String>) {
    let mut parts = vec![];
    if sites == 0 {
        parts.push("Aucun site Jira : ajoutez-en un".to_string());
    }
    match refused {
        [] => {}
        [site] => parts.push(format!("Jira refuse le jeton de {site}")),
        many => parts.push(format!("Jira refuse le jeton de {} sites", many.len())),
    }
    match held {
        0 => {}
        1 => parts.push("1 agent attend d’être archivé".into()),
        n => parts.push(format!("{n} agents attendent d’être archivés")),
    }
    let count = u32::from(sites == 0) + refused.len() as u32 + held as u32;
    let detail = parts.join(" · ");
    let detail = if detail.chars().count() > DETAIL {
        detail.chars().take(DETAIL - 1).chain(['…']).collect()
    } else {
        detail
    };
    (count, (count > 0).then_some(detail))
}

pub fn jira_project(key: &str) -> &str {
    key.rsplit_once('-').map_or(key, |(project, _)| project)
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Tag {
    pub key: String,
    pub auto: bool,
    pub agent: String,
    pub project: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub status: Option<String>,
    /// Jira's status category: `new`, `indeterminate` or `done`.
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub waiting: bool,
    #[serde(default)]
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statuses: Option<Vec<String>>,
}

impl Tag {
    /// The chip of the agent's row: an unknown ticket stops the turn of the chips on itself.
    pub fn chip(&self) -> Value {
        let title = match &self.status {
            Some(status) => format!("{status} · {}", self.title),
            None => "Introuvable sur Jira, ou votre compte ne le voit pas".into(),
        };
        let mut chip = json!({ "key": self.key, "title": title });
        let tone = match (&self.status, self.category.as_str()) {
            (None, _) => Some("err"),
            (_, "done") => Some("ok"),
            (_, "indeterminate") => Some("info"),
            _ => None,
        };
        if let Some(tone) = tone {
            chip["tone"] = tone.into();
        }
        if !self.url.is_empty() {
            chip["url"] = self.url.clone().into();
        }
        chip
    }
}

pub type Tags = BTreeMap<String, Tag>;

/// The key that starts `text`, followed by nothing or by a title: the Jira extension names the agents it launches `RING-123 Title`.
pub fn ticket_key(text: &str) -> Option<String> {
    let key: String = text
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect::<String>()
        .to_ascii_uppercase();
    is_key(&key).then_some(key)
}

fn is_word(c: &char) -> bool {
    c.is_ascii_alphanumeric() || *c == '_'
}

/// Every key written anywhere in `text`, in order: `UTF-8` looks like a key too, so Jira decides which one is a ticket.
pub fn ticket_keys(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut keys = vec![];
    for start in 0..chars.len() {
        let inside_a_word = start > 0 && is_word(&chars[start - 1]);
        if inside_a_word {
            continue;
        }
        if let Some(key) = key_at(&chars[start..]).filter(|k| !keys.contains(k)) {
            keys.push(key);
        }
    }
    keys
}

fn key_at(chars: &[char]) -> Option<String> {
    let project: String = chars.iter().take_while(|c| is_word(c)).collect();
    let rest = &chars[project.len()..];
    if rest.first() != Some(&'-') {
        return None;
    }
    let number: String = rest[1..]
        .iter()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if rest.get(1 + number.len()).is_some_and(is_word) {
        return None;
    }
    let key = format!("{project}-{number}").to_ascii_uppercase();
    is_key(&key).then_some(key)
}

fn is_key(key: &str) -> bool {
    let Some((project, number)) = key.rsplit_once('-') else {
        return false;
    };
    let mut letters = project.chars();
    let project_ok = letters.next().is_some_and(|c| c.is_ascii_uppercase())
        && project.len() >= 2
        && letters.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    let number_ok = !number.is_empty()
        && !number.starts_with('0')
        && number.chars().all(|c| c.is_ascii_digit());
    project_ok && number_ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_ticket_keys() {
        assert_eq!(ticket_key("RING-123").as_deref(), Some("RING-123"));
        assert_eq!(ticket_key("  ring-7 ").as_deref(), Some("RING-7"));
        assert_eq!(ticket_key("AB_2-10").as_deref(), Some("AB_2-10"));
        assert_eq!(
            ticket_key("RING-12 Fix the login").as_deref(),
            Some("RING-12")
        );
        assert_eq!(ticket_key("ring-12: fix").as_deref(), Some("RING-12"));
        for no in [
            "RING",
            "RING-",
            "R-1",
            "1RING-2",
            "RING-012",
            "RING-12fix",
            "Fix RING-12",
            "RING-1-2",
            "",
        ] {
            assert_eq!(ticket_key(no), None, "{no}");
        }
    }

    #[test]
    fn finds_ticket_keys_anywhere_in_a_name() {
        let found = |name: &str| ticket_keys(name);
        assert_eq!(found("RING-12 Fix the login"), ["RING-12"]);
        assert_eq!(found("Fix the login (ring-12)"), ["RING-12"]);
        assert_eq!(found("feat/RING-12-login"), ["RING-12"]);
        assert_eq!(found("UTF-8 fix for RING-12"), ["UTF-8", "RING-12"]);
        assert_eq!(found("RING-12 then RING-12 again"), ["RING-12"]);
        assert_eq!(found("DEL-4, RING-12"), ["DEL-4", "RING-12"]);
        for none in [
            "Fix the login",
            "RING-12fix",
            "XRING-012",
            "1RING-2",
            "R-1",
            "e-mail",
        ] {
            assert!(found(none).is_empty(), "{none}");
        }
    }

    fn tag(key: &str, statuses: Option<&[&str]>) -> Tag {
        Tag {
            key: key.into(),
            auto: true,
            agent: String::new(),
            project: String::new(),
            title: String::new(),
            status: None,
            category: String::new(),
            waiting: false,
            url: String::new(),
            statuses: statuses.map(|s| s.iter().map(|s| s.to_string()).collect()),
        }
    }

    #[test]
    fn archives_on_the_statuses_chosen_for_the_ticket_project() {
        let settings = Settings {
            statuses: vec!["Terminé".into()],
            projects: BTreeMap::from([("RING".into(), vec!["Livré".into(), "Done".into()])]),
        };
        assert!(settings.archives(&tag("RING-1", None), "Done"));
        assert!(settings.archives(&tag("RING-1", None), " done "));
        assert!(!settings.archives(&tag("RING-1", None), "Terminé"));
        assert!(settings.archives(&tag("DEL-4", None), "Terminé"));
        assert!(!settings.archives(&tag("DEL-4", None), "Done"));
        assert!(!Settings::default().archives(&tag("RING-1", None), "Done"));
    }

    #[test]
    fn shows_the_ticket_state_on_the_chip() {
        let tag = Tag {
            key: "RING-1".into(),
            auto: true,
            agent: "RING-1 Login".into(),
            project: "p".into(),
            title: "Login".into(),
            status: Some("En cours".into()),
            category: "indeterminate".into(),
            waiting: false,
            url: "https://example.atlassian.net/browse/RING-1".into(),
            statuses: None,
        };
        assert_eq!(
            tag.chip(),
            json!({ "key": "RING-1", "title": "En cours · Login", "tone": "info", "url": "https://example.atlassian.net/browse/RING-1" })
        );
        let todo = Tag {
            category: "new".into(),
            url: String::new(),
            ..tag.clone()
        };
        assert_eq!(
            todo.chip(),
            json!({ "key": "RING-1", "title": "En cours · Login" })
        );
        let lost = Tag {
            status: None,
            ..tag
        };
        assert_eq!(lost.chip()["tone"], "err");
    }

    #[test]
    fn archives_an_agent_on_its_own_statuses() {
        let settings = Settings {
            projects: BTreeMap::from([("RING".into(), vec!["Done".into()])]),
            ..Settings::default()
        };
        let own = tag("RING-1", Some(&["Livré"]));
        assert!(settings.archives(&own, "livré"));
        assert!(!settings.archives(&own, "Done"));
        assert!(!settings.archives(&tag("RING-1", Some(&[])), "Done"));
    }

    #[test]
    fn keeps_the_settings_saved_before_the_choice_by_project() {
        let saved = r#"{"statuses":["Done"],"minutes":5,"auto":false}"#;
        let settings: Settings = serde_json::from_str(saved).unwrap();
        assert!(settings.archives(&tag("RING-1", None), "Done"));
    }

    #[test]
    fn lists_the_projects_with_a_rule_or_an_agent() {
        let settings = Settings {
            projects: BTreeMap::from([("DEL".into(), vec![]), ("RING".into(), vec![])]),
            ..Settings::default()
        };
        let tags = Tags::from([
            ("a".into(), tag("RING-1", None)),
            ("b".into(), tag("ABC-2", None)),
        ]);
        assert_eq!(settings.known_projects(&tags), ["ABC", "DEL", "RING"]);
    }

    #[test]
    fn recognizes_project_keys() {
        assert_eq!(project_key(" ring ").as_deref(), Some("RING"));
        assert_eq!(project_key("AB_2").as_deref(), Some("AB_2"));
        for no in ["", "R", "1RING", "RING-1", "RI NG"] {
            assert_eq!(project_key(no), None, "{no}");
        }
    }

    #[test]
    fn tells_the_overview_what_waits() {
        assert_eq!(waiting(1, &[], 0), (0, None));
        assert_eq!(
            waiting(0, &[], 0),
            (1, Some("Aucun site Jira : ajoutez-en un".into()))
        );
        assert_eq!(
            waiting(2, &["acme.atlassian.net".into()], 1),
            (
                2,
                Some("Jira refuse le jeton de acme.atlassian.net · 1 agent attend d’être archivé".chars().take(59).chain(['…']).collect())
            )
        );
        assert_eq!(
            waiting(2, &[], 3),
            (3, Some("3 agents attendent d’être archivés".into()))
        );
        let (_, detail) = waiting(3, &["a".repeat(80), "b".into()], 12);
        assert_eq!(detail.unwrap(), "Jira refuse le jeton de 2 sites · 12 agents attendent d’êtr…");
    }

    #[test]
    fn reads_the_options_of_squadron() {
        assert_eq!(
            Options::parse(r#"{"minutes":5,"auto":false}"#),
            Options {
                minutes: 5,
                auto: false
            }
        );
        assert_eq!(Options::parse("{}"), Options::default());
        assert_eq!(Options::parse("not json"), Options::default());
    }
}

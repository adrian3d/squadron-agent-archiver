mod jira;
mod rules;

use rules::{Options, Settings, Tag, Tags, jira_project, project_key, ticket_key, ticket_keys};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use squadron_extension_api::{Account, Agent, Extension, host, squadron_extension};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

const PANEL: &str = "main";
const PAGE: &str = "page";
const FIRST_CHECK: u32 = 30;
const HISTORY: usize = 20;
const PROJECT_STATUSES: &str = "project-statuses";

thread_local! {
    /// The agent beside the open panel, so that a live change refreshes it.
    static PANEL_AGENT: RefCell<Option<Option<Agent>>> = const { RefCell::new(None) };
    static PAGE_OPEN: Cell<bool> = const { Cell::new(false) };
    /// Set by a click on a notification: the page may still be loading, so every view carries it until the page acts.
    static PAGE_FOCUS: Cell<Option<u64>> = const { Cell::new(None) };
}

#[derive(Serialize, Deserialize, Clone)]
struct Archived {
    id: Option<String>,
    agent: String,
    key: String,
    status: String,
    at: u64,
    #[serde(default)]
    url: String,
}

#[derive(Serialize, Deserialize, Default)]
struct Last {
    at: u64,
    error: Option<String>,
}

fn load<T: DeserializeOwned + Default>(key: &str) -> T {
    host::state_get(key)
        .and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default()
}

fn save<T: Serialize>(key: &str, value: &T) {
    host::state_set(key, serde_json::to_string(value).ok().as_deref());
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn options() -> Options {
    Options::parse(&host::options())
}

fn arm() {
    host::set_timer(options().minutes.max(1) * 60);
}

fn announce(title: &str, body: &str) {
    let focus = json!({ "focus": "history" }).to_string();
    if host::notify_page(title, body, PAGE, Some(&focus)).is_err() {
        host::notify(title, body);
    }
}

fn chip(id: &str, tag: Option<&Tag>) {
    let chips = tag.map_or_else(|| json!([]), |tag| json!([tag.chip()]));
    host::set_agent_chips(id, &chips.to_string());
}

fn tag_of(agent: &Agent, key: &str, auto: bool) -> Result<Option<Tag>, String> {
    Ok(jira::issue(key)?.map(|issue| Tag {
        key: key.into(),
        auto,
        agent: agent.name.clone(),
        project: agent.project.clone(),
        title: issue.title,
        status: Some(issue.status),
        category: issue.category,
        waiting: false,
        url: issue.url,
        statuses: None,
    }))
}

fn tag(agent: &Agent, ticket: &str) -> Result<Tag, String> {
    let key = ticket_key(ticket)
        .ok_or_else(|| format!("{ticket} n’est pas une clé Jira, comme RING-123."))?;
    let tag = tag_of(agent, &key, false)?
        .ok_or_else(|| format!("{key} n’existe pas sur Jira, ou votre compte ne le voit pas."))?;
    let mut tags: Tags = load("tags");
    tags.insert(agent.id.clone(), tag.clone());
    save("tags", &tags);
    chip(&agent.id, Some(&tag));
    let mut skipped: BTreeMap<String, String> = load("skipped");
    if skipped.remove(&agent.id).is_some() {
        save("skipped", &skipped);
    }
    Ok(tag)
}

fn untag(id: &str) {
    let mut tags: Tags = load("tags");
    let Some(tag) = tags.remove(id) else { return };
    save("tags", &tags);
    chip(id, None);
    let mut skipped: BTreeMap<String, String> = load("skipped");
    skipped.insert(id.into(), tag.agent);
    save("skipped", &skipped);
}

fn auto_tag(
    agent: &Agent,
    tags: &mut Tags,
    skipped: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    if tags.contains_key(&agent.id) || skipped.get(&agent.id) == Some(&agent.name) {
        return Ok(());
    }
    match ticket_keys(&agent.name)
        .into_iter()
        .find_map(|key| tag_of(agent, &key, true).transpose())
        .transpose()?
    {
        Some(tag) => {
            chip(&agent.id, Some(&tag));
            tags.insert(agent.id.clone(), tag);
        }
        None => {
            skipped.insert(agent.id.clone(), agent.name.clone());
        }
    }
    Ok(())
}

#[derive(Deserialize)]
struct Activity {
    id: String,
    name: String,
    #[serde(default)]
    archived: bool,
}

/// Returns whether the tags or the skipped agents changed.
fn follow(activity: &Activity) -> Result<bool, String> {
    let mut tags: Tags = load("tags");
    let mut skipped: BTreeMap<String, String> = load("skipped");
    if activity.archived {
        let tagged = tags.remove(&activity.id).is_some();
        let ignored = skipped.remove(&activity.id).is_some();
        if tagged {
            save("tags", &tags);
        }
        if ignored {
            save("skipped", &skipped);
        }
        return Ok(tagged || ignored);
    }
    if activity.name.is_empty() {
        return Ok(false);
    }
    if let Some(tag) = tags.get_mut(&activity.id) {
        if tag.agent == activity.name {
            return Ok(false);
        }
        tag.agent = activity.name.clone();
        save("tags", &tags);
        return Ok(true);
    }
    if skipped.get(&activity.id) == Some(&activity.name) || !options().auto {
        return Ok(false);
    }
    // The event's agent has an opaque project id; the tag keeps the agent as `agents()` gives it.
    let Some(agent) = host::agents()?
        .into_iter()
        .map(|s| s.agent)
        .find(|a| a.id == activity.id)
    else {
        return Ok(false);
    };
    auto_tag(&agent, &mut tags, &mut skipped)?;
    save("tags", &tags);
    save("skipped", &skipped);
    Ok(true)
}

fn check() -> Result<usize, String> {
    let settings: Settings = load("settings");
    let result = sweep(&settings);
    save(
        "last",
        &Last {
            at: now(),
            error: result.as_ref().err().cloned(),
        },
    );
    result
}

fn sweep(settings: &Settings) -> Result<usize, String> {
    let agents: Vec<Agent> = host::agents()?.into_iter().map(|s| s.agent).collect();
    let open = |id: &String| agents.iter().any(|a| &a.id == id);
    let mut tags: Tags = load("tags");
    let mut skipped: BTreeMap<String, String> = load("skipped");
    tags.retain(|id, _| open(id));
    skipped.retain(|id, _| open(id));
    let auto = options().auto;
    let outcome = agents
        .iter()
        .filter(|_| auto)
        .try_for_each(|agent| auto_tag(agent, &mut tags, &mut skipped))
        .and_then(|()| refresh(settings, &agents, &mut tags));
    save("tags", &tags);
    save("skipped", &skipped);
    outcome
}

fn refresh(settings: &Settings, agents: &[Agent], tags: &mut Tags) -> Result<usize, String> {
    let mut history: Vec<Archived> = load("history");
    let mut archived = vec![];
    let mut failure = None;
    let issues = if tags.is_empty() {
        vec![]
    } else {
        jira::issues(&tags.values().map(|t| t.key.clone()).collect::<Vec<_>>())?
    };
    for ((id, tag), issue) in tags.iter_mut().zip(issues) {
        if let Some(agent) = agents.iter().find(|a| &a.id == id) {
            tag.agent = agent.name.clone();
        }
        let issue = match issue {
            Ok(issue) => issue,
            Err(e) => {
                failure = Some(e);
                continue;
            }
        };
        tag.status = issue.as_ref().map(|i| i.status.clone());
        if let Some(issue) = issue {
            tag.title = issue.title;
            tag.category = issue.category;
            tag.url = issue.url;
        }
        chip(id, Some(tag));
        let Some(status) = tag.status.clone().filter(|s| settings.archives(tag, s)) else {
            tag.waiting = false;
            continue;
        };
        tag.waiting = host::archive_agent(id).is_err();
        if tag.waiting {
            continue;
        }
        announce(
            "Agent archivé",
            &format!("{} : {} est {status}.", tag.agent, tag.key),
        );
        history.insert(
            0,
            Archived {
                id: Some(id.clone()),
                agent: tag.agent.clone(),
                key: tag.key.clone(),
                status,
                at: now(),
                url: tag.url.clone(),
            },
        );
        archived.push(id.clone());
    }
    for id in &archived {
        tags.remove(id);
    }
    history.truncate(HISTORY);
    save("history", &history);
    failure.map_or(Ok(archived.len()), Err)
}

fn project_of(agent: Option<&Agent>) -> Option<String> {
    let tags: Tags = load("tags");
    let tag = tags.get(&agent?.id)?;
    Some(jira_project(&tag.key).to_string())
}

fn sites() -> Vec<Value> {
    let refused = jira::refused();
    host::accounts()
        .iter()
        .map(|a| json!({ "id": a.id, "site": jira::site(a), "refused": refused.contains(&a.id) }))
        .collect()
}

fn view(agent: Option<&Agent>, notice: Option<String>) -> Value {
    let tags: Tags = load("tags");
    let skipped: BTreeMap<String, String> = load("skipped");
    let settings: Settings = load("settings");
    let project = project_of(agent);
    let statuses: BTreeMap<String, Vec<jira::Status>> = load(PROJECT_STATUSES);
    let loaded = project.as_ref().and_then(|p| statuses.get(p));
    json!({
        "sites": sites(),
        "project": project,
        "statuses": loaded,
        "rule": project.as_deref().map(|p| settings.chosen(p)),
        "own": agent.and_then(|a| tags.get(&a.id)).and_then(|t| t.statuses.as_ref()),
        "agent": agent.map(|a| json!({
            "id": a.id,
            "name": a.name,
            "tag": tags.get(&a.id),
            "untagged": skipped.contains_key(&a.id),
        })),
        "notice": notice,
    })
}

fn page_view(notice: Option<String>) -> Value {
    let tags: Tags = load("tags");
    let settings: Settings = load("settings");
    let projects: Vec<Value> = settings
        .known_projects(&tags)
        .into_iter()
        .map(|key| {
            let agents: Vec<Value> = tags
                .iter()
                .filter(|(_, t)| jira_project(&t.key) == key)
                .map(|(id, t)| json!({ "id": id, "tag": t }))
                .collect();
            json!({
                "key": key,
                "rule": settings.chosen(&key),
                "own": settings.projects.contains_key(&key),
                "agents": agents,
            })
        })
        .collect();
    json!({
        "sites": sites(),
        "projects": projects,
        "statuses": load::<BTreeMap<String, Vec<jira::Status>>>(PROJECT_STATUSES),
        "history": load::<Vec<Archived>>("history"),
        "last": load::<Last>("last"),
        "notice": notice,
        "focus": PAGE_FOCUS.get(),
    })
}

fn show(agent: Option<&Agent>, notice: Option<String>) {
    host::panel_post(PANEL, &view(agent, notice).to_string());
}

fn show_page(notice: Option<String>) {
    host::panel_post(PAGE, &page_view(notice).to_string());
}

fn signal_waiting() {
    let tags: Tags = load("tags");
    let accounts = host::accounts();
    let refused = jira::refused();
    let sites: Vec<String> = accounts
        .iter()
        .filter(|a| refused.contains(&a.id))
        .map(jira::site)
        .collect();
    let held = tags.values().filter(|t| t.waiting).count();
    let (count, detail) = rules::waiting(accounts.len(), &sites, held);
    if let Err(e) = host::set_waiting(PAGE, count, detail.as_deref(), None) {
        host::log(&e);
    }
}

fn update_views() {
    PANEL_AGENT.with_borrow(|open| {
        if let Some(agent) = open {
            show(agent.as_ref(), None);
        }
    });
    if PAGE_OPEN.get() {
        show_page(None);
    }
    signal_waiting();
}

/// The page names the Jira project; the panel of an agent means the project of its ticket.
fn project_for(message: &Value, agent: Option<&Agent>) -> Option<Result<String, String>> {
    match message["project"].as_str() {
        Some(p) => Some(
            project_key(p).ok_or_else(|| format!("{p} n’est pas une clé de projet Jira, comme RING.")),
        ),
        None => project_of(agent).map(Ok),
    }
}

fn on_message(message: &Value, agent: Option<&Agent>) -> Option<String> {
    let failed = |e: String| Some(format!("⚠ {e}"));
    match message["type"].as_str()? {
        "rule" => {
            let chosen: Option<Vec<String>> =
                serde_json::from_value(message["statuses"].clone()).ok();
            match message["scope"].as_str()? {
                // `null` statuses remove the project's rule, or bring the agent back to it.
                "project" => {
                    let project = match project_for(message, agent)? {
                        Ok(project) => project,
                        Err(e) => return failed(e),
                    };
                    let mut settings: Settings = load("settings");
                    match chosen {
                        Some(list) => settings.projects.insert(project, list),
                        None => settings.projects.remove(&project),
                    };
                    save("settings", &settings);
                }
                "agent" => {
                    let mut tags: Tags = load("tags");
                    let tag = tags.get_mut(&agent?.id)?;
                    tag.statuses = chosen;
                    save("tags", &tags);
                }
                _ => return None,
            }
            check().err().and_then(failed)
        }
        "statuses" => {
            let project = match project_for(message, agent)? {
                Ok(project) => project,
                Err(e) => return failed(e),
            };
            match jira::statuses(&project) {
                Ok(list) => {
                    let mut statuses: BTreeMap<String, Vec<jira::Status>> = load(PROJECT_STATUSES);
                    statuses.insert(project, list);
                    save(PROJECT_STATUSES, &statuses);
                    None
                }
                Err(e) => failed(e),
            }
        }
        "tag" => match tag(agent?, message["ticket"].as_str().unwrap_or_default()) {
            Ok(_) => None,
            Err(e) => failed(e),
        },
        "untag" => {
            let id = message["agent"]
                .as_str()
                .map(String::from)
                .or_else(|| agent.map(|a| a.id.clone()))?;
            untag(&id);
            None
        }
        "show" => host::show_agent(message["agent"].as_str()?)
            .err()
            .and_then(failed),
        "account" => host::open_account(message["account"].as_str(), "{}")
            .err()
            .and_then(failed),
        "check" => match check() {
            Ok(0) => Some("Aucun agent à archiver.".into()),
            Ok(n) => Some(format!("{n} agent(s) archivé(s).")),
            Err(e) => failed(e),
        },
        _ => None,
    }
}

struct JiraArchive;

impl Extension for JiraArchive {
    fn on_event(name: String, agent: Option<Agent>, data: String) {
        match name.as_str() {
            "started" => {
                host::set_timer(FIRST_CHECK);
                signal_waiting();
            }
            "timer" => {
                if let Err(e) = check() {
                    host::log(&e);
                }
                arm();
                update_views();
            }
            "options.changed" => {
                arm();
                if let Err(e) = check() {
                    host::log(&e);
                }
                update_views();
            }
            "agent.status" | "agent.started" | "agent.archived" => {
                let Ok(activity) = serde_json::from_str::<Activity>(&data) else {
                    return;
                };
                match follow(&activity) {
                    Ok(true) => update_views(),
                    Ok(false) => {}
                    Err(e) => host::log(&e),
                }
            }
            "accounts.changed" => {
                jira::forget_refusals();
                if let Err(e) = check() {
                    host::log(&e);
                }
                update_views();
            }
            "panel.message" => {
                let data: Value = serde_json::from_str(&data).unwrap_or_default();
                let message = &data["message"];
                if data["panel"] == PAGE {
                    if message["type"] != "ready" {
                        PAGE_FOCUS.set(None);
                    }
                    PAGE_OPEN.set(true);
                    let notice = on_message(message, None);
                    show_page(notice);
                    PANEL_AGENT.with_borrow(|open| {
                        if let Some(agent) = open {
                            show(agent.as_ref(), None);
                        }
                    });
                } else {
                    let notice = on_message(message, agent.as_ref());
                    show(agent.as_ref(), notice);
                    PANEL_AGENT.set(Some(agent));
                    if PAGE_OPEN.get() {
                        show_page(None);
                    }
                }
                signal_waiting();
            }
            "notification.clicked" => {
                PAGE_OPEN.set(true);
                PAGE_FOCUS.set(Some(now()));
                show_page(None);
            }
            "panel.closed" => {
                let data: Value = serde_json::from_str(&data).unwrap_or_default();
                if data["panel"] == PAGE {
                    PAGE_OPEN.set(false);
                    PAGE_FOCUS.set(None);
                } else {
                    PANEL_AGENT.set(None);
                }
            }
            _ => {}
        }
    }

    fn run(action: String, _agent: Option<Agent>) -> Result<(), String> {
        match action.as_str() {
            "check" => {
                let archived = check();
                update_views();
                announce(
                    "Tickets vérifiés",
                    &format!("{} agent(s) archivé(s).", archived?),
                );
                Ok(())
            }
            _ => Err(format!("Action inconnue : {action}.")),
        }
    }

    fn check_account(account: Account) -> Result<String, String> {
        jira::check(&account)
    }

    fn call_tool(name: String, input: String, agent: Option<Agent>) -> Result<String, String> {
        if name != "tag" {
            return Err(format!("Unknown tool {name}."));
        }
        let agent = agent.ok_or("Only an agent can be tagged.")?;
        let input: Value = serde_json::from_str(&input).map_err(|e| e.to_string())?;
        let tag = tag(&agent, input["ticket"].as_str().unwrap_or_default())?;
        Ok(format!(
            "{} is now tagged with {} \"{}\" ({}). Squadron archives it when the ticket reaches an archiving status.",
            agent.name,
            tag.key,
            tag.title,
            tag.status.unwrap_or_default()
        ))
    }
}

squadron_extension!(JiraArchive);

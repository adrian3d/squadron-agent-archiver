use serde::{Deserialize, Serialize};
use serde_json::Value;
use squadron_extension_api::{Account, Request, Response, host};
use std::collections::BTreeMap;

const REFUSED: &str = "refused";
const NO_ACCOUNT: &str = "Ajoutez un site Jira dans Réglages › Extensions › Archivage Jira.";

#[derive(Serialize, Deserialize, Clone)]
pub struct Status {
    pub name: String,
    /// Jira's status category: `new`, `indeterminate` or `done`, empty when Jira did not tell.
    pub category: String,
}

pub struct Issue {
    pub title: String,
    pub status: String,
    pub category: String,
    pub url: String,
}

pub fn site(account: &Account) -> String {
    account
        .fields
        .iter()
        .find(|(k, _)| k == "site")
        .map(|(_, v)| v.clone())
        .unwrap_or_default()
}

fn request(account: &Account, path: &str) -> Request {
    Request {
        method: "GET".into(),
        url: format!("https://{}{path}", site(account)),
        headers: vec![
            (
                "Authorization".into(),
                format!("Basic {{{{base64:{0}.email:{0}.token}}}}", account.id),
            ),
            ("Accept".into(), "application/json".into()),
        ],
        body: None,
    }
}

fn get(account: &Account, path: &str) -> Result<Option<Value>, String> {
    read(account, host::fetch(&request(account, path)))
}

fn read(account: &Account, answer: Result<Response, String>) -> Result<Option<Value>, String> {
    let site = site(account);
    let answer = answer?;
    match answer.status {
        200 => {
            mark(&account.id, false);
            serde_json::from_str(&answer.body)
                .map(Some)
                .map_err(|e| format!("Réponse de {site} illisible : {e}"))
        }
        404 => Ok(None),
        401 | 403 => {
            mark(&account.id, true);
            Err(format!(
                "{site} refuse l’e-mail ou le jeton : vérifiez-les dans Réglages › Extensions › Archivage Jira."
            ))
        }
        status => Err(format!("{site} a répondu {status}.")),
    }
}

/// The accounts whose e-mail or token Jira refused, so that the panel offers to fix them.
pub fn refused() -> Vec<String> {
    host::state_get(REFUSED)
        .and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default()
}

fn mark(account: &str, refused_now: bool) {
    let mut list = refused();
    if list.iter().any(|a| a == account) == refused_now {
        return;
    }
    if refused_now {
        list.push(account.into());
    } else {
        list.retain(|a| a != account);
    }
    host::state_set(REFUSED, serde_json::to_string(&list).ok().as_deref());
}

pub fn forget_refusals() {
    host::state_set(REFUSED, None);
}

fn accounts() -> Result<Vec<Account>, String> {
    let list = host::accounts();
    if list.is_empty() {
        return Err(NO_ACCOUNT.into());
    }
    Ok(list)
}

fn parse(json: &Value, account: &Account, key: &str) -> Issue {
    let text = |pointer: &str| {
        json.pointer(pointer)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    Issue {
        title: text("/fields/summary"),
        status: text("/fields/status/name"),
        category: text("/fields/status/statusCategory/key"),
        url: format!("https://{}/browse/{key}", site(account)),
    }
}

pub fn issue(key: &str) -> Result<Option<Issue>, String> {
    issues(&[key.to_string()])?.remove(0)
}

/// `None` also when the ticket exists but no account can see it: Jira answers 404 for both.
/// A site that fails does not hide a ticket another site has; its error only shows when no site has it.
pub fn issues(keys: &[String]) -> Result<Vec<Result<Option<Issue>, String>>, String> {
    let mut found: Vec<Option<Issue>> = keys.iter().map(|_| None).collect();
    let mut failures: Vec<Option<String>> = vec![None; keys.len()];
    for account in accounts()? {
        let pending: Vec<usize> = (0..keys.len()).filter(|&i| found[i].is_none()).collect();
        if pending.is_empty() {
            break;
        }
        let requests: Vec<Request> = pending
            .iter()
            .map(|&i| {
                request(
                    &account,
                    &format!("/rest/api/3/issue/{}?fields=status,summary", keys[i]),
                )
            })
            .collect();
        for (i, answer) in pending.into_iter().zip(host::fetch_many(&requests)) {
            match read(&account, answer) {
                Ok(Some(json)) => found[i] = Some(parse(&json, &account, &keys[i])),
                Ok(None) => {}
                Err(e) => failures[i] = Some(e),
            }
        }
    }
    Ok(found
        .into_iter()
        .zip(failures)
        .map(|(issue, failure)| match (issue, failure) {
            (Some(issue), _) => Ok(Some(issue)),
            (None, Some(e)) => Err(e),
            (None, None) => Ok(None),
        })
        .collect())
}

/// The statuses of every issue type of the Jira project, from the first site that has it.
pub fn statuses(project: &str) -> Result<Vec<Status>, String> {
    let mut failure = None;
    for account in accounts()? {
        let json = match get(&account, &format!("/rest/api/3/project/{project}/statuses")) {
            Ok(Some(json)) => json,
            Ok(None) => continue,
            Err(e) => {
                failure = Some(e);
                continue;
            }
        };
        let mut list: Vec<(String, Status)> = vec![];
        let issue_types = json.as_array().into_iter().flatten();
        let all = issue_types.flat_map(|t| t["statuses"].as_array().into_iter().flatten());
        for status in all {
            let Some(name) = status["name"].as_str() else {
                continue;
            };
            if list.iter().any(|(_, s)| s.name.eq_ignore_ascii_case(name)) {
                continue;
            }
            let category = status
                .pointer("/statusCategory/key")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let id = status["id"].as_str().unwrap_or_default().to_string();
            list.push((
                id,
                Status {
                    name: name.into(),
                    category: category.into(),
                },
            ));
        }
        if list.iter().any(|(_, s)| s.category.is_empty()) {
            let categories = categories(&account);
            for (id, status) in list.iter_mut().filter(|(_, s)| s.category.is_empty()) {
                status.category = categories.get(id).cloned().unwrap_or_default();
            }
        }
        return Ok(list.into_iter().map(|(_, s)| s).collect());
    }
    Err(failure.unwrap_or_else(|| format!("Aucun site Jira ne connaît le projet {project}.")))
}

/// The statuses of a project do not always give their category; the list of every status does.
fn categories(account: &Account) -> BTreeMap<String, String> {
    let Ok(Some(json)) = get(account, "/rest/api/3/status") else {
        return BTreeMap::new();
    };
    let all = json.as_array().into_iter().flatten();
    all.filter_map(|s| {
        let id = s["id"].as_str()?;
        let category = s.pointer("/statusCategory/key")?.as_str()?;
        Some((id.to_string(), category.to_string()))
    })
    .collect()
}

pub fn check(account: &Account) -> Result<String, String> {
    let me = get(account, "/rest/api/3/myself")?
        .ok_or_else(|| format!("{} ne répond pas comme un site Jira.", site(account)))?;
    let name = me["displayName"].as_str().unwrap_or_default();
    Ok(format!("Connecté en tant que {name}"))
}

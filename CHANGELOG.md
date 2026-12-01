## 0.4.0 · 2026-12-01

- Tagging agents on their own and the check interval move to the extension's page in Settings › Extensions. A value you had changed in the panel goes back to its default: on, every 15 minutes.

## 0.3.0 · 2026-12-01

- First published version: tags agents with Jira tickets, on their own when an agent's name holds a ticket key, from the agent menu, or with the `jira-archive_tag` tool.
- Archives an agent once its ticket reaches one of the statuses you choose.
- Each Jira project has its own archiving rule, with its statuses grouped by category: to do, in progress, done. An agent can have an exception to its project's rule.
- A chip on the agent's row shows its ticket: a click opens it in Jira, a colored dot marks a ticket done, in progress or not found.
- The panel offers to add a Jira site when there is none, and to fix one whose e-mail or token Jira refuses.

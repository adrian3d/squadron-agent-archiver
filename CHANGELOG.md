## 0.5.0 · 2026-12-02

- A page in the Extensions menu of the header, Jira archiving, sets the rule of every Jira project, even before an agent is tagged with one, and shows the followed agents by project and the latest archived ones.
- The Overview shows what waits for you: a Jira site to add or whose token Jira refuses, agents whose ticket is done but that Squadron cannot archive yet.
- A click on the notification of an archived agent opens the page at the history. Notifications no longer repeat "Jira" after the extension's name.
- Ticket keys in the panel and on the page open the ticket in your browser.
- Ctrl+Alt+J opens the Jira ticket panel of the agent on screen.
- Needs Squadron 0.74.0. The agent's panel keeps its ticket, its project's rule and its exception.

## 0.4.0 · 2026-12-01

- Tagging agents on their own and the check interval move to the extension's page in Settings › Extensions. A value you had changed in the panel goes back to its default: on, every 15 minutes.

## 0.3.0 · 2026-12-01

- First published version: tags agents with Jira tickets, on their own when an agent's name holds a ticket key, from the agent menu, or with the `jira-archive_tag` tool.
- Archives an agent once its ticket reaches one of the statuses you choose.
- Each Jira project has its own archiving rule, with its statuses grouped by category: to do, in progress, done. An agent can have an exception to its project's rule.
- A chip on the agent's row shows its ticket: a click opens it in Jira, a colored dot marks a ticket done, in progress or not found.
- The panel offers to add a Jira site when there is none, and to fix one whose e-mail or token Jira refuses.

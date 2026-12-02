## 0.5.0 · 2026-12-02

- Une page du menu Extensions de l’en-tête, Archivage Jira, règle chaque projet Jira, même avant qu’un agent y soit associé, et montre les agents suivis par projet et les derniers archivés.
- L’Overview montre ce qui vous attend : un site Jira à ajouter ou dont Jira refuse le jeton, des agents dont le ticket est terminé mais que Squadron ne peut pas encore archiver.
- Un clic sur la notification d’un agent archivé ouvre la page à l’historique. Les notifications ne répètent plus « Jira » après le nom de l’extension.
- Les clés de ticket du panneau et de la page ouvrent le ticket dans le navigateur.
- Ctrl+Alt+J ouvre le panneau Ticket Jira de l’agent à l’écran.
- Demande Squadron 0.74.0. Le panneau de l’agent garde son ticket, la règle de son projet et son exception.

## 0.4.0 · 2026-12-01

- L'association d'office et l'intervalle de vérification passent sur la page de l'extension, dans Réglages › Extensions. Une valeur changée dans le panneau revient à sa valeur par défaut : activée, toutes les 15 minutes.

## 0.3.0 · 2026-12-01

- Première version publiée : associe les agents à des tickets Jira, tout seul quand le nom d'un agent contient la clé d'un ticket, depuis le menu de l'agent, ou avec l'outil `jira-archive_tag`.
- Archive un agent dès que son ticket atteint un des statuts choisis.
- Chaque projet Jira a sa règle d'archivage, avec ses statuts rangés par catégorie : à faire, en cours, terminé. Un agent peut avoir une exception à la règle de son projet.
- Une puce sur la ligne de l'agent montre son ticket : un clic l'ouvre dans Jira, un point de couleur marque un ticket terminé, en cours ou introuvable.
- Le panneau propose d'ajouter un site Jira quand il n'y en a aucun, et de corriger celui dont Jira refuse l'e-mail ou le jeton.

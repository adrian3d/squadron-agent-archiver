# Archivage Jira — extension Squadron

Associe chaque agent Squadron à un ticket Jira et archive l'agent quand son ticket atteint un des statuts choisis.

- **Association d'office** : un agent dont le nom contient la clé d'un ticket, n'importe où (`RING-123 Titre` comme les nomme *Lancer un agent* de l'extension Jira, `Corriger le login (RING-123)`, `feat/RING-123-login`, casse indifférente), est associé à ce ticket s'il existe sur un des sites Jira. Si le nom contient plusieurs clés, la première que Jira connaît l'emporte. Un agent renommé avec une clé est associé dans la seconde, sans attendre la vérification suivante.
- **Association à la main** : *Associer un ticket Jira* dans le menu ⋯ de l'agent (`Ctrl+Alt+J`), bouton *Ticket Jira* dans sa barre, ou outil `jira-archive_tag` qu'un agent appelle sur demande.
- **Suivi** : le panneau *Ticket Jira* montre en tête le ticket de l'agent, avec la couleur de son statut (à faire, en cours, terminé, introuvable) ; un clic sur sa clé l'ouvre dans le navigateur. *Désassocier* retire l'association ; l'association d'office ne reprend plus cet agent, sauf s'il est renommé.
- **Page Archivage Jira** (menu Extensions de l'en-tête) : la règle de chaque projet Jira, avec ses agents suivis, et les derniers archivés. *Ajouter une règle* règle un projet avant qu'un agent y soit associé. Un clic sur le nom d'un agent, suivi ou déjà archivé, l'affiche dans Squadron.
- **Puce Jira** : la ligne de l'agent, dans la liste des agents, montre la clé du ticket ; un clic l'ouvre dans Jira, le survol donne son statut et son titre. Un point de couleur marque un ticket terminé, en cours ou introuvable. La puce reste sur l'agent archivé.
- **Archivage** : à chaque vérification (au lancement, puis toutes les *n* minutes, ou par *Squadron › Vérifier les tickets Jira*), un agent dont le ticket est dans un statut coché est archivé. Squadron refuse tant que l'agent travaille, attend une réponse, est épinglé, distant ou affiché ; l'extension réessaie à la vérification suivante. Chaque archivage envoie une notification ; un clic dessus ouvre la page à l'historique.
- **Overview** : une ligne signale ce qui vous attend, un site Jira à ajouter ou dont Jira refuse le jeton, des agents dont le ticket a atteint un statut d'archivage mais que Squadron n'a pas encore pu archiver. *Ouvrir* ouvre la page.
- **Quand archiver** (page, ou panneau *Ticket Jira* pour le projet de l'agent) : chaque projet Jira a sa règle, les statuts qui archivent ses agents, rangés par catégorie (à faire, en cours, terminé). Un agent suit la règle de son projet, sauf si on lui *définit une exception* : ses propres statuts, jusqu'à *Revenir à la règle du projet*. Aucun statut n'est choisi par défaut : rien n'est archivé tant qu'on n'en a pas choisi.
- **Réglages** (Squadron › Réglages › Extensions › Archivage Jira) : association d’office et intervalle de vérification.

## Prérequis

Squadron 0.74.0 ou plus récent : API d'extension 1.24 (page de l'en-tête, ligne de l'Overview, notification qui ouvre la page, liens vers Jira dans les pages, raccourci clavier).

## Installer

Dans Squadron › Réglages › Extensions, onglet *Toutes les extensions*, ajouter une extension depuis un dépôt : `adrian3d/squadron-jira-ticket-archiver`. Squadron installe la dernière version publiée et propose les suivantes.

Accepter les permissions (lecture, activité, affichage et archivage des agents), puis ajouter un site Jira dans les détails de l'extension : son adresse (`entreprise.atlassian.net`), votre e-mail et un [jeton d'API](https://id.atlassian.com/manage-profile/security/api-tokens). Le même jeton que celui de l'extension Jira convient. *Tester la connexion* vérifie le tout avant l'enregistrement. Le panneau propose aussi d'ajouter un site quand il n'y en a aucun, et de corriger celui dont Jira refuse l'e-mail ou le jeton.

Prendre *Créer un jeton d'API*, pas *avec des portées* : un jeton à portées ne marche que par `api.atlassian.com`, et l'extension appelle votre site. Squadron garde le jeton dans le trousseau système ; l'extension ne le lit jamais.

Avec plusieurs sites, un ticket est cherché sur chacun, et le premier qui le connaît donne son statut.

## Développer

```sh
rustup target add wasm32-wasip2
cargo build --release --target wasm32-wasip2
```

Puis Squadron › Réglages › Extensions › *Ajouter une extension* › *Un dossier sur cet ordinateur*, et choisir ce dossier.

## Publier une version

1. Monter `version` dans `extension.json` et `Cargo.toml`.
2. Ajouter sa section `## <version> · <AAAA-MM-JJ>` en tête de `CHANGELOG.md` (anglais) et de `CHANGELOG.fr.md`.
3. Commiter, puis pousser le tag `v<version>` : le workflow *Release* construit l'extension et la publie comme release GitHub, que Squadron lit.

## Licence

MIT

---
title: "Private-repo trajects"
description: "How a traject in the editor is linked to its own (private) GitHub repository instead of the central corpus repository, and which token writes to it."
---

A *traject* (a working context in the editor, with its own members and branch) can be linked to **its own GitHub repository** instead of the central `MinBZK/regelrecht-corpus`. This suits organizations and teams that want to keep their regulations in a private repository while keeping the editor and its commit attribution.

What you need to do depends on your role: participant, traject owner, or operator of the RegelRecht deployment. It also depends on which of two write modes the deployment runs in.

## The two write modes

The editor writes to a traject repository with one of two kinds of token.

- **Service token.** A fine-grained GitHub Personal Access Token (PAT) per repository, configured by the operator as an environment variable (or as an entry in the `corpus-auth.yaml` file that `CORPUS_AUTH_FILE` points to). Every participant writes through that one token. This is the default.
- **Personal GitHub account.** Each user links their own GitHub account in the editor (Settings, under "Koppelingen", button "Koppelen") and writes with that. This needs a GitHub OAuth App on the deployment and is switched on for the whole environment, either with `GITHUB_USER_TOKEN_REQUIRED=true` or with the switch "Met eigen GitHub-account schrijven" in the editor settings (the feature flag `github.user_oauth`, off by default).

A configured service token always wins. The personal token is only used for a repository that has no service token. In personal mode a traject on a repository without a service token therefore needs no operator at all: a user who has push rights on the repository and has linked their account can create the traject and save to it. Without a linked account, or with an expired link, a save returns HTTP 428 and the editor sends the user through the linking flow. A linked account without push rights on the repository is a different case, covered [below](#a-member-without-rights-on-the-repository).

Neither token is stored in the database. The service token lives only in the editor's runtime environment. The personal token is sealed (encrypted and authenticated with `GITHUB_TOKEN_ENC_KEY`) into an HttpOnly cookie that lasts for the browser session and is bound to the editor account, so the browser holds it but page scripts cannot read it.

## Who does what

With a service token:

| Role | Action |
|---|---|
| Repository owner (or admin) | Creates a GitHub PAT with write access to the target repository |
| Operator | Configures the PAT as an environment variable on the editor deployment (once per repository) |
| Traject owner | Creates the traject in the editor with the repository fields filled in |
| Participants | Log in through SSO; saves are attributed to their own name |

In personal mode the first two rows fall away for repositories without a service token, and every participant links their own GitHub account instead.

## Step 1: Prepare the GitHub repository

The target repository must meet two conditions before it can be linked:

1. **The base branch exists**, or the repository has no commits at all. When the traject is created, the editor creates its own branch (`traject/<slug>-<id>`) from that base on GitHub. A repository without commits is set up when the traject is created, as described [below](#an-empty-repository). A repository that has commits but not the chosen base branch is refused.
2. **The token has push rights** on the repository: the PAT account for a service token, or the user's own account in personal mode.

The repository can be public or private. Creating a traject always requires a token with push rights, also for a public repository. Afterwards, without a service token and outside personal mode, reads of a public repository go out unauthenticated, with GitHub's lower rate limits. Writes always need a token.

## Step 2: Create a GitHub PAT (service-token mode)

Generate a **fine-grained PAT** at [github.com/settings/personal-access-tokens/new](https://github.com/settings/personal-access-tokens/new):

- **Resource owner**: the owner of the target repository (a personal account or an organization)
- **Repository access**: "Only select repositories", and pick exactly the target repository. Do not choose "All repositories"; it keeps the damage of a leak small.
- **Repository permissions**:
  - `Contents`: **Read and write**, for commits and for creating the traject branch
  - `Metadata`: **Read** (required and selected automatically)
- **Expiration**: choose a period that fits your security policy. When the PAT expires, the editor refuses reads and writes and the operator has to replace the environment variable.

The editor commits directly to the traject branch through the GitHub Contents API and opens no pull request, so the `Pull requests` permission is not needed.

Store the PAT value somewhere safe right away; GitHub shows it only once.

Classic PATs work too, but they grant far too much (every repository the account can reach). Fine-grained is strongly recommended.

## Step 3: The operator configures the environment variable

Give your operator three things:

1. The `owner/repo` of the target repository (for example `acme/regelrecht-lokaal`)
2. The PAT value
3. A short description of its purpose, for the audit trail

The operator sets the PAT as an environment variable on the editor deployment, named:

```
CORPUS_AUTH_<OWNER>_<REPO>_TOKEN
```

where `<OWNER>_<REPO>` is a **deterministic slug** of the coordinates: lowercased, every run of non-alphanumeric characters becomes a single `-` (leading and trailing dashes are dropped), and the result is uppercased with dashes turned into underscores. Examples:

| owner/repo | Environment variable |
|---|---|
| `MinBZK/regelrecht-corpus` (the central repository) | `CORPUS_AUTH_MINBZK_CENTRAL_TOKEN` |
| `acme/regels` | `CORPUS_AUTH_ACME_REGELS_TOKEN` |
| `acme/regelrecht-private-test` | `CORPUS_AUTH_ACME_REGELRECHT_PRIVATE_TEST_TOKEN` |

The central writable repository (`MinBZK/regelrecht-corpus`) does **not** use the derived slug but the fixed auth ref `minbzk-central`, so its variable is `CORPUS_AUTH_MINBZK_CENTRAL_TOKEN`, not `CORPUS_AUTH_MINBZK_REGELRECHT_CORPUS_TOKEN`. A user repository whose name would slug to `minbzk-central` is refused. Writable sources resolve their token strictly, without falling back to the shared `CORPUS_GIT_TOKEN`: a deployment that only sets `CORPUS_GIT_TOKEN` cannot push to the central repository. When no token is found, the editor log names the variable it looked for.

How to set an environment variable depends on the platform (ZAD, Kubernetes, docker-compose). After the change the editor pod has to restart to pick up the new variable. **One variable per repository**: when several trajects point at the same repository, one configuration covers them all.

If you create the traject before the variable exists, and the deployment is not in personal mode, the error message shows the exact variable name the editor expects. Pass that name to your operator verbatim.

## Step 4: Create the traject

In the editor:

1. Choose **"Nieuw traject…"** in the traject menu.
2. Fill in **Naam** (name) and, optionally, **Beschrijving** (description).
3. Choose a **Corpus**. Nothing is chosen in advance, and the form refuses to create a traject without a choice. The list shows the repositories your linked GitHub account can push to, the likely corpora first, and the central corpus `MinBZK/regelrecht-corpus` as the last option. You can also type `owner/repo`, or paste the repository's GitHub address. The central corpus needs no linked account. Without a linked account the list is empty and the form offers the button **"GitHub-account koppelen"**; the name and description you typed are kept across that detour.
4. Optionally, turn on **Geavanceerd** to choose the **Basisbranch** from the repository's branches (empty means the repository's default branch) and the **Map met regelwerken**, the subpath, which starts as `regulation/nl`. Empty means the repository root. The subpath applies to rulework versions and scenarios. Notes do not follow it: RFC-018 keeps them at the repository root, in `annotations/{law_id}/annotations.yaml` outside the subpath, and that is where the editor reads and saves them.
5. Click **"Maak traject aan"**.

When the central corpus or a public repository is chosen, the form warns that what you edit in the traject is visible to everyone.

### The check before creating

As soon as a repository is chosen, the form checks it, without changing anything on GitHub. It shows how many regelwerken and versions it found under the subpath on the base branch, and which versions cannot be executed, with the reason the engine gives. The editor does open such a version, and says it cannot be executed. They do not stop the traject from being created. The check loads each version on its own, so a problem that only shows together with another regelwerk is not found here. When nothing is found under the subpath but there are regelwerken elsewhere in the repository, the form offers that path.

The check downloads the repository as one archive, so it costs a handful of GitHub requests however many versions there are. It skips that download when the files in the repository add up to more than 64 MiB, stops reading an archive past 24 MiB, and loads at most 500 versions within 15 seconds. When it did not get through all of them, the form says how many it checked. When it could not check at all, for example because GitHub did not answer, it says so and offers to try again; that says nothing about the repository, and you can still create the traject.

What stops the creation: no push rights, a repository or base branch that does not exist, and, in personal mode, no linked account. The server runs every check again when you click **"Maak traject aan"**, so a stale result in the form cannot create a traject the server would refuse.

### An empty repository

A repository without any commits can be used. The form says it is still empty and that creating the traject sets it up. Only then, never during the check, does the editor write two files to the default branch: a `README.md`, and a `.gitkeep` in the subpath folder. It always writes them with your own linked GitHub account, also when the repository has a service token, so setting up an empty repository needs a linked account in every write mode. It never overwrites an existing file, and it skips the setup when the repository has gained commits in the meantime. The base branch has to be the default branch for this; the check already says so when another branch is chosen.

Older editor versions saved notes under the subpath instead, in `{subpath}/annotations/{law_id}/annotations.yaml`. When a traject repository has no notes file at the root for a law but does have one at that old location, the editor shows the old file. The next save of a note on that law appends to it and writes the result to the repository root. The old file stays where it is; remove it by hand once the root file exists.

Before anything is stored, the editor runs a **preflight check** against the GitHub API:

- Does the repository exist, and can the token see it?
- Does the token have push rights?
- Does the base branch exist?

It then creates the traject branch on GitHub. If any of these steps fails you get a specific error (see [error messages](#error-messages-and-what-they-mean) below), no row is written to the database, and you can retry straight after fixing the cause. If the database write fails after the branch was created, the branch stays behind on GitHub; the editor logs it but does not remove it.

## Importing an existing traject

A traject can also open a branch that already exists in the repository, for example one an earlier traject left behind or one someone works on in their own clone. Choose **Bestaand traject importeren** at the top of the form. The form then asks for the **Corpus**, then the **Branch**, and only then for the name and description. Until you type a name yourself, the form makes one from the branch: it drops `traject/` and the `-<8 hex>` ending of a branch the editor created, and turns dashes into spaces. The branch list puts earlier traject branches first, and you can also type a branch name. The central corpus cannot be imported. Under **Geavanceerd** only the **Map met regelwerken** remains: an imported branch has no base branch to choose.

Choosing a branch runs the same check on that branch. On **Importeer traject** the server checks that your own linked GitHub account has push rights, also when the repository has a service token, and that the branch exists, and stores the branch as it is: it creates no branch and sets up no empty repository, because an empty repository has no branch to import. The repository's default branch serves as the base branch, so *In dit traject* lists the rulework that differs from it.

Saves go straight to the branch. Someone who also works on it in a clone has to pull before pushing again. The editor writes a rulework back as a whole file on save, so comments starting with `#` in that file are lost.

A branch belongs to one traject. Importing a branch that another traject already writes to is refused, and so is moving a traject to a repository where another traject already writes to a branch of the same name.

## Changing the subpath later

If the regulation moves to a different place in the repository over time, for example because working folders were added next to the corpus, the traject owner changes the subpath under **Instellingen → Algemeen → Subpath**. Leaving it empty means the repository root.

The subpath is the root of everything the editor reads and writes on this repository: laws, scenarios, annotations (`annotations/<law>/annotations.yaml`) and documents (`documents/<traject-ref>/`). After a change the editor looks for them under the new path. Existing annotations and documents do not move along by themselves; you move them yourself on the traject branch. Whatever lies outside the subpath is left alone by the editor; it just no longer counts as regulation.

Only the traject owner can do this, and only on an own repository: trajects that write to the central corpus keep the fixed path `regulation/nl`.

## Changing the repository later

When the repository moves, for example to another GitHub organization, the traject can follow it under **Instellingen → Algemeen → Repo**: enter the new owner and repository name, separated by a slash, and choose **Repo wijzigen**. Only someone with the `editor-admin` role can do this; being the traject owner is not enough, because the repository decides where the platform's tokens are used. An `editor-admin` who is not a member of the traject cannot open its settings, but can make the same change through `PUT /api/trajects/{id}/repo`.

Before anything is stored, the editor runs the same checks as when creating a traject, against the new repository: there must be a token, it must have push rights, and the base branch must exist. The service token is looked up under the name derived from the new coordinates, so configure `CORPUS_AUTH_<NEW_OWNER>_<NEW_REPO>_TOKEN` first. Without one, personal mode checks the GitHub account of the person making the change, and every member who saves later needs push rights on the new repository too. The traject branch is created on the new repository when it is missing there; after a GitHub transfer it already exists. Branch, base branch and subpath stay as they are.

Trajects on the central corpus keep their repository.

## How commit attribution works

Every save in a traject produces a commit on the traject branch. Who it is attributed to depends on the token:

- **Service token**: author and committer are both set to your name and email from the SSO session (Keycloak). GitHub still records the token's account as the pusher.
- **Personal token**: the editor sets no author or committer, so GitHub attributes the commit to your linked GitHub account.

For the display on GitHub: if the email from your SSO session is a verified address on your GitHub account, GitHub shows your avatar and name on the commit and links to your profile. If it is not, GitHub shows the email as plain text, without a profile link, but still with the correct name.

The editor refuses saves when Keycloak's `email_verified` claim is not `true`. This prevents a user with an unverified email claim from committing under that name. If you get a 403 for this, log in again (which refreshes the claim) or ask your administrator to check your account settings.

## A member without rights on the repository

In personal mode a traject has two lists that nothing keeps in step: its members in the editor, and the accounts with rights on the repository at GitHub. Inviting someone to the traject gives them no rights on GitHub. The editor cannot see whether an invited account has them, because only GitHub knows and it answers that question only to the account's own token. No GitHub login is stored per member.

Such a member can still open and edit every rulework that comes from the central corpus. The save is where it goes wrong, and GitHub does not say why: for a private repository an account has no rights on, every call answers 404, the same answer as for a file that does not exist. An account that may read the repository but not push gets that 404 on the write.

The editor therefore asks GitHub when the member opens the traject, with the member's own token, whether the account may push to the repository. If it may not, a warning above the page names the GitHub account and the repository, and says that saving will fail. Nothing is shown when the check could not be completed, for example because GitHub did not answer: that says nothing about the member's rights. The check runs again when the member links another GitHub account, and when the member returns to the browser tab while the warning is showing. A warning that is showing stays until a check answers that the account has access; a check that fails does not remove it.

The remedy is on GitHub. Someone with admin rights on the repository adds the named account as a collaborator with write access, or adds it to a team that has it. The traject owner in the editor can do this only when they are also an admin of the repository.

A save by a member without those rights returns HTTP 403 with a message that names the account and the repository:

> Je GitHub-account `<login>` heeft geen schrijftoegang tot `<owner/repo>`. Vraag de eigenaar van het traject of een beheerder van de repository om dat account schrijftoegang te geven. Tot die tijd kun je in dit traject niet opslaan. Is de toegang net gegeven, probeer het dan over een minuut opnieuw.

After the account has been added, saving works within a minute, and the last sentence of the message says so. That is how long the editor remembers that a repository was invisible to a token, so that a member without rights does not cost two GitHub calls for every file they open. The warning can disappear before that minute is over, because its check asks GitHub directly.

A repository with a service token has none of this: every member writes through that token. If GitHub hides the repository from the service token itself, the 403 says so and sends the member to the operator. The same holds when a repository is read without any token and GitHub hides it. A refused read gets the same 403, worded for reading (*geen toegang*) instead of saving.

## Error messages and what they mean

When creating a traject fails, the editor shows a specific message. The messages are in Dutch; the most important ones:

| Status | Message | What to do |
|---|---|---|
| 503 | "deze repo is nog niet door je beheerder geconfigureerd (verwacht env var X)" | No service token and not in personal mode. Ask the operator to configure the variable named in the message |
| 428 | "Koppel je GitHub-account …" or "Je GitHub-koppeling is verlopen …" | Personal mode: link (or relink) your GitHub account |
| 502 | "het token van je beheerder wordt door GitHub geweigerd" | The token is expired or invalid; ask the operator to replace it |
| 403 | "het geconfigureerde token heeft geen schrijftoegang tot deze repo" | The PAT lacks `Contents: write`, or its account is not a collaborator on the repository |
| 404 | "repo X bestaat niet of het token kan 'm niet zien" | A typo in owner or repo, or the fine-grained PAT is not linked to this repository |
| 404 | "branch 'X' bestaat niet op owner/repo" | The repository has commits but not this base branch; choose an existing branch |
| 400 | "repo_owner / repo_name mogen alleen letters, cijfers, en de tekens '-', '_' en '.' bevatten" | Owner or repository name contains invalid characters (the subpath has a similar rule, and may not contain `..`) |
| 400 | "base_branch bevat tekens die niet zijn toegestaan in een git branch-naam" | The base branch is not a valid git branch name |
| 400 | "kies een corpus: …" | Neither the central corpus nor a repository was chosen |
| 400 | "kies het centrale corpus óf een eigen repo, niet allebei" | The request named both the central corpus and a repository |
| 400 | "repo_owner en repo_name moeten allebei worden meegegeven" | Only the owner or only the repository name was given |
| 403 | "Deze repository is nog leeg. Koppel je GitHub-account …" | The repository has no commits and you have no linked account; link it and try again |
| 502 | "kon de traject-branch 'X' niet aanmaken op owner/repo …" | The traject branch could not be created; nothing was stored |
| 403 | "Koppel je GitHub-account om een bestaand traject te importeren. …" or "Je GitHub-account mag niet schrijven in deze repository. …" | An import without a linked GitHub account, or with one that has no push rights; a service token does not replace them |
| 404 | "Deze repository is nog leeg. Er is dus geen branch om te importeren." | An import from a repository without commits; there is nothing to import |
| 409 | "Op deze branch werkt al een ander traject. …" | Another traject already writes to this branch; choose another branch |
| 400 | "een geïmporteerde branch heeft geen basisbranch: …" or "een bestaande branch importeren kan alleen uit een eigen repo …" | An import was combined with a base branch or with the central corpus |
| 502 | "onverwacht antwoord van GitHub bij repo-validatie" | A temporary GitHub problem; try again |
| 503 | "kon GitHub niet bereiken om de repo te valideren" | GitHub could not be reached; try again |

Saves can fail while editing as well. Most messages are the same; for a 403 about a verified email address (*geverifieerd e-mailadres*), logging in again usually fixes it. A 403 that says your GitHub account has no write access (*geen schrijftoegang*) to the repository is described under [A member without rights on the repository](#a-member-without-rights-on-the-repository).

## Limitations

- **A service token is per repository, not per user.** All participants in a traject commit through the same token, under their own name. GitHub's push events always show the token's account as the pusher, which is not enough for a strict per-user audit; use the editor API's audit logs or the commit history of the traject branch for that. Personal mode does not have this limitation.
- **Replacing an expired service token is operator work.** The editor refuses reads and writes once GitHub rejects the PAT, and the operator has to replace it. Plan for this. An expired personal link is fixed by the user relinking.
- **Service-token mode is not self-service.** Every new repository needs an operator to configure a variable. Personal mode removes that step, at the cost of every user needing their own GitHub account with push rights.
- **No tokens in the database.** A deliberate design choice: a bug, breach or insider with database access cannot exfiltrate tokens.

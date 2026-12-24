---
title: "Editor"
description: "The Vue 3 law editor: the corpus browser, trajects with their werkdocumenten and tasks, the split-pane editor, and the harvester dashboard."
---

The editor is a Vue 3 single-page app in `frontend/`. It browses the corpus, holds the traject workspace (laws, werkdocumenten, tasks, members), edits laws in a split-pane editor with scenarios running on the engine as WASM, and hosts the harvester dashboard.

## Overview

- **Framework**: Vue 3 (Composition API), Vue Router
- **Language**: TypeScript, on the setup [Frontend Code](/guide/frontend-code) describes; `npm run typecheck` runs `vue-tsc`
- **Build tool**: Vite 8
- **Design system**: [@nldd/design-system](https://www.npmjs.com/package/@nldd/design-system) web components
- **Backend**: [editor-api](./editor-api), which also serves the built app
- **Location**: `frontend/`

## Routes and pages

`src/router.ts` is the map. `App.vue` is only a `<router-view>`; the real structure is one persistent shell, `AppShell.vue`, with the Home and Editor sections as its children, plus a handful of top-level pages that carry their own title bar instead of the app chrome.

### The shell

`AppShell.vue` holds the chrome that survives a switch between sections: the Home/Editor tab bar, the search field (a button below the `lg` breakpoint), the "+" menu, the traject menu and the account menu. Switching tabs swaps only the nested `<router-view>`, so the chrome is not rebuilt. In the editor the shell also renders the document tab bar of open articles and scenario files, and a "PR #N" link to the pull request that the last save in the traject wrote to.

- **"+" menu**: inside a traject it offers *Regelwerk toevoegen*, *Werkdocument toevoegen* (new or upload) and *Leden uitnodigen*. Logged out, the same button opens a prompt to log in or request an account.
- **Traject menu** (`TrajectMenu.vue`, `MobileTrajectSheet.vue` on small screens): switch traject or go to the traject chooser.
- **Account menu**: log in or out, *Account aanvragen*, the color scheme (*Weergave*), *Instellingen*, *Harvester* for users with a harvester role, *Over RegelRecht* and *Help*.

**Search** (`SearchPopover.vue`) goes through the sources in order: the traject's own repository, the example rulework, then the central corpus. It shows the matches of the first source that has any, and a line under the search field names that source. Every other source with matches gets a row (*Ook 3 resultaten in …*) that switches the list to that source; the backend caps a search at 60 matches, ordered by source, so the count of the last source can be short and is then shown with a plus. The matches are ranked by the backend, and when the cap cut the list short the heading says so (*De beste 60 van 1.646 resultaten*). Only when no source matches does it search wetten.overheid.nl, after login; each match there is a link to the official text, and opening it does not fetch the law into the library. A match whose current version has a machine version carries a *Machine* tag, as an article does in the article list. With an empty field and no login, the popover suggests five laws picked at random from `public/favorites.json`, which the build reads in (`vite.config.ts`); they are links in an `nldd-link-group` under the search field, not rows of the result list.

The editor tab requires a login. Every route marked `requiresAuth` waits for `/auth/status` before it mounts; a user without a session goes to `/uitgelogd`, which keeps the intended destination in `return_url` for the log-in button.

### Home

Every Home route renders `LibraryView.vue`, which uses a navigation split view: a primary sidebar, a secondary sidebar and a main pane. What the panes show depends on the route.

| Route | What it shows |
|-------|---------------|
| `/` | The public corpus (*Corpus juris*). The sidebar lists *Favorieten* and *Recent bekeken*. A rulework there names its source, which sets the example ruleworks apart; inside a traject the lists leave it out. Without a login, favorites are kept in this browser (`useLocalFavorites`); the section says so, warns that clearing the browser data loses them, and links to *Account aanvragen*. At the first load after login they move to the account and leave the browser; one that fails to save stays for the next try. In a traject favorites need a login. |
| `/corpus-juris/{lawId}/{article?}` | A law from the public corpus: articles in the secondary sidebar, the article in main. Above the articles sit two entries, also on the traject route below: *Algemeen* (`article` = `algemeen`), the law's details with links to its published text (its `url` when that is a web address, else its BWB id) and its folder on GitHub, and *YAML* (`article` = `yaml`), the whole file. A law whose current version is enriched gets *Tekst*, *Machine* and *YAML* tabs under a banner that says the machine version is an example and not established; any other law shows its text only, with a note when another version does have a machine version. |
| `/trajecten/{ref}` | The traject landing. The sidebar adds *Instellingen*, *Werkdocumenten* and *Taken*, and the section *In dit traject*: the ruleworks on the traject's shared list together with those its branch changed, the first twenty with a button for the rest. With nothing on either, the section says *Nog geen regelwerken in dit traject.* From twenty-one laws on the section has a search field that looks through all of them by name and id. *Recent bekeken* leaves out the laws listed under *In dit traject*; they stay in the stored history. The section's menu has *Toon ook regelwerken uit dit traject*, which lists them there too; the choice is kept in this browser and holds for every traject. When everything viewed is in the traject the section stays, with a line saying so, so the menu remains reachable. A rulework opened while it is not in the section has *Toevoegen aan traject* in its toolbar, as the sheet behind *+* has for its results. It puts the rulework on the list, and first copies it to the traject's repository when it comes from a source the traject only reads along with, such as the central corpus. When BWB says the rulework no longer applies, or gives no answer, the editor first asks whether to add it all the same; fetching from wetten.overheid.nl in the sheet asks the same. *Ophalen naar traject* puts the text in the traject's repository and opens it, without a language model. The page has to stay open until then: the fetch is finished by the editor asking for it, so after a reload the law has to be fetched again. The sheet may be closed. *Verrijken* in the toolbar opens the sheet that asks what to enrich and with which model. Requesting an enrichment puts the rulework on the list as well. A rulework on the list without changes has *Haal uit dit traject*, which takes it off the list and leaves its files alone. A copy that is still equal to the rulework in the central corpus has the action too, and there it also deletes the copy from the traject's repository. The same goes for a fetched text without a model that nobody edited; after that the library returns to the traject landing. While an enrichment is running, or a proposal waits for a review, the action is refused with that reason. One with edits has no such action, because its changes keep it in the section. A rulework that no longer applies says *Regeling vervallen per* with BWB's date when it is open; an end still to come reads *Vervalt per*. The row has a badge with an exclamation mark that shows the same date in a tooltip, for an end still to come only when it is at most a year away. The rows in view are checked when they have no remembered answer, three at a time; opening a rulework checks it again. This browser remembers the answers per traject for a week. A rulework replaced by someone else, or elsewhere, under the same `$id` keeps its old answer until it is opened or the week is over. |
| `/trajecten/{ref}/corpus/{lawId}/{article?}` | A law as the traject has it, read through `/api/trajects/{ref}/corpus/...`. Below *Algemeen* and *YAML* sits a third entry, *Verwerkingen* (`article` = `verwerkingen`), the law's runs in the traject. Above the articles, a *Scenario's* heading lists the rulework's feature files; each opens in its own editor tab. |
| `/trajecten/{ref}/werkdocumenten/{docPath?}` | The traject's werkdocumenten: the document list in the secondary sidebar, the Markdown editor in main. |
| `/trajecten/{ref}/instellingen/{details\|leden}` | Traject settings: *Algemeen* (name, description, status, your role, the traject's language model for enrichment, which only the owner changes; delete or leave) and *Leden* (members, roles, pending invites). |
| `/trajecten/{ref}/structuur-controle` | The *Algemeen* settings pane with the structure report open as a sheet over it. |
| `/trajecten/{ref}/taken/{categorie?}/{lawId?}` | The user's tasks in the traject, by category. |

A traject ref has the form `{slug}-{8 hex}`. The router pins that pattern in every traject route, and law `$id`s use underscores, so a law id can never be read as a traject ref.

**Werkdocumenten** are Markdown documents stored in the traject's own repository, under `documents/{ref}/`. A new one opens empty in the editor. An upload is converted to Markdown by a pipeline job; before it starts, a confirmation step asks whether a language model may be used for the conversion. Conversions still running show above the document list, and a failed one becomes a task.

**Taken** lists open tasks under *Prioriteit*, *Wachten op* and *Alle taken*, then *Werkdocumenten* and one entry per law that tasks refer to. A category without tasks is not shown. Tasks come from pipeline jobs started for the traject: an enrichment or a document conversion ends in a review task, and a job that fails leaves a failure task. *Alle taken* is one list, oldest first by the hour, with the law or *Werkdocumenten* under each row and the running jobs below the tasks. A running job says whether it waits in the queue or for a new attempt, and which step an enrichment is in; within an hour it goes by the name of the law and then by article number, so the tasks of one enrichment stay together. The other categories group tasks under a heading per law, with *Werkdocumenten* first and a group that holds a failed task above the rest, and sort a law's tasks by article number. Clicking a task opens its details in a sheet: what it concerns, when it arrived, and what the run behind it came to (the model, how many articles became executable, how the review of its other proposals stands). A review offers *Beoordelen*, a link to the article in the editor or the werkdocument, and *Verwerpen*, which asks first; a failure shows its error message with *Probeer opnieuw* and *Markeer als gedaan*. A review whose run also changed entries outside its request says so, names them, and offers to enrich the task's article and those entries together, in one request with the model of that run (see [Kept proposals](/components/pipeline#kept-proposals)). The other actions of a row sit in a separate menu next to it. For a running enrichment that is *Stop verrijking*, which asks first; for a running conversion *Annuleer conversie*. A run asked to stop reads *Wordt gestopt* until its worker ends it, within 30 seconds.

**Verwerkingen**, an entry of a law inside a traject, lists the runs about that law, by any member: its enrichments, and for a law fetched from wetten.overheid.nl also the fetch. What is still going sits above what is done, each with its outcome, when it ran and who started it, in a column as wide as *Algemeen*. The list shows the step of a running enrichment, as Taken does. A run opens its details in a sheet, as a task does: how long it took, the language model, how many articles became executable, how the review of its proposals went, and the full error of a failed run, in a table laid out like the one on *Algemeen*. An enrichment or conversion that is still going has *Stop verrijking* or *Stop conversie*, which asks first; a stopped run reads *Gestopt*. An enrichment links to its open proposals under *Taken* when they are yours to review; review tasks go to whoever requested the run, so for someone else's the details say whose they are. The list refreshes every 10 seconds while something runs and every minute otherwise. Conversions of werkdocumenten belong to no law and have no such page; a failed one shows up as a task.

**Structuurcontrole** (`TrajectIntegrityPane.vue`) reports what is wrong with how the traject corpus is laid out, with a remedy per finding. The case that prompted it: the law index reads a law id from the directory name, while the editor switches to the `$id` in the YAML after loading, and when those differ everything after it fails with "not found". The report loads on opening and on *Opnieuw controleren*, not periodically.

**Geen schrijftoegang** (`TrajectRepoAccessBanner.vue`) is a warning under the bars of every traject page, for a member whose linked GitHub account may not push to the traject's repository. It names the account and the repository, and stays until a check answers that the account has access; a check that fails or cannot tell leaves it in place. The check behind it is `GET /api/trajects/{ref}/repo-access`; see [A member without rights on the repository](/operations/private-repo-trajects#a-member-without-rights-on-the-repository).

**Members** have one of two roles, *Beheerder* (owner) or *Bijdrager* (contributor). An owner changes roles and removes members; the last owner cannot be demoted. Invites go through `InviteMembersSheet.vue`, reachable from the members pane and the "+" menu.

**Long article lists.** A law with more than 200 articles shows only the rows of its article list that are in view, plus a margin (`useVirtualRows`); padding above and below stands in for the rest. The largest laws in the corpus have over six thousand articles, and an `nldd-list` that renders every row then takes minutes before it responds ([design-system#408](https://github.com/NederlandseDigitaleDienst/design-system/issues/408)). Each row carries `aria-setsize` and `aria-posinset`, so a screen reader still reports its place in the whole list. The arrow keys continue past the rendered rows, and focus on a row that scrolls out of the window moves to the first row in view. Home and End, and the wrap from the last row to the first, stay within the rendered rows, and the browser's find-in-page only finds rendered articles; the list's own search field finds them all. The design system has no such list yet ([design-system#409](https://github.com/NederlandseDigitaleDienst/design-system/issues/409)); once it does, this goes.

### Editor

`/trajecten/{ref}/editor/{lawId?}/{article?}` renders `EditorView.vue`, and so does `/trajecten/{ref}/editor/{lawId}/scenarios/{file}`, a scenario file in its own tab (see [Scenario tabs](#scenario-tabs)). There is no editor outside a traject: `/editor`, the old `/editor/{lawId}` links and `/editor.html` all redirect to the traject chooser, carrying the law along so it opens after the choice.

The editor is a side-by-side split view with one pane per view. Each pane has a menu to switch its view and to move it left or right. The pane layout is kept in `localStorage`. A new layout has every pane except *Scenario's*, whose status sits in the *Machine* toolbar. A layout saved before that change loses the *Scenario's* pane once; a pane added back afterwards stays.

| View | Content |
|------|---------|
| *Tekst* | The article text, editable for users with write access, with a formatting toolbar (bold, italic, list type). Selecting text starts a note. |
| *Machine* | The `machine_readable` section as a structured view. `EditSheet.vue` and `ActionSheet.vue` edit definitions, inputs, outputs and actions. Behind `panel.regelrijm` the article's actions come first, each as Dutch text ([RFC-054](/rfcs/rfc-054)) with the article text that linking notes tie to it; a name leads to the rule that computes it, *Actie openen* opens `ActionSheet.vue`. Its toolbar shows the status of the rulework's scenarios as an icon and a count: the failed ones in red, all of them in green when all passed, and otherwise passed out of all ("18/21"). Clicking it opens a sheet with the same list as the *Scenario's* pane; choosing a scenario opens it in its tab. `src/scenario/useLawScenarios.ts` runs them, once for the editor; the sheet and the pane read the same runs. |
| *Scenario's* | `ScenarioStatusPane.vue`: the rulework's Gherkin scenarios, read only, with the status of a run in the browser against the rulework as it is being edited, unsaved edits included. The scenarios that failed, expect nothing or have not run are listed one by one; the passed ones sit behind one row that opens up. Clicking a scenario opens its file in a scenario tab. |
| *YAML* | The raw YAML in a code editor. A parse error shows under it; what happens when the engine refuses the YAML is under [Errors](#errors). |
| *Notities* | All notes on the article, and the drafts that have not been saved yet. |

A law without a `machine_readable` section shows an empty state in *Machine* and *YAML*, with the option to request enrichment or start writing by hand. *Verrijken* opens a sheet (`EnrichSheet.vue`) that asks what to enrich, the open article or the whole regelwerk, and with which language model. For an open article that has a model it also asks what should happen: write the model again, or only check the one that is there against the text. The menu of a pane that already has a model opens the same sheet under *Opnieuw verrijken*. Under the reach the sheet lists the articles in other laws of the traject that read the chosen article or regelwerk, from the editor API's consumers lookup; it lists five and counts the rest, says so when the lookup was not complete, and shows nothing when the lookup has no answer. *Standaard* is the traject's language model when its owner chose one under *Instellingen*, and the help text below the choice names it; otherwise it is the model of the environment. The sheet sends the request and reports a refusal in place, in the editor API's words, such as an enrichment of the same article or of the whole regelwerk that is already running. Enrichments of different articles run side by side: while one runs, the panes of the other articles keep *Verrijken*. The empty pane only reports a proposal ready for the open article or for the whole regelwerk; a proposal for another article is in the task list. The library opens the same sheet from its *Machine* and *YAML* panes inside a traject. *Probeer opnieuw* on a failed enrichment in the task list asks for the same thing again: the failure task carries the provider, the articles and the recipe of the request that failed.

The rulework on screen and the unsaved edits to it live in `src/composables/useOpenLaw.ts`, which also loads and saves it. The panes edit the article in three forms: its text, its `machine_readable` as a structure, and the same section as YAML. The module keeps those in step and resets them from the saved article whenever the article, rulework or traject changes. The action sheet edits a copy of the action, which joins the article only when the sheet saves.

Only the selected article's edits are kept, so leaving it loses them. The editor asks first: switching to another article, rulework or traject, closing the article's tab, browser back and forward, and leaving the editor all open a dialog with *Blijf hier* and *Wijzigingen weggooien*. Moving to a scenario tab of the same rulework is not leaving: the article and its edits stay open behind it. Reloading or closing the browser tab gets the browser's own prompt instead. A review proposal that nobody has edited is not counted, because the editor places it again when the reviewer returns.

#### Errors

An error message is a short Dutch sentence. The text the failure itself produced, such as an engine finding or a response body, sits behind *Technische details*, which opens a sheet with that text and a copy button (`ErrorDetailsSheet.vue`, one instance in the shell). `src/lib/userError.ts` makes the split: a describer per kind of failure returns the sentence and the technical text. This covers the engine refusing a rulework, a failed save and a failed scenario run. Other messages in the editor still print the failure's own text.

Errors that are not tied to one place on screen go to the `errors` store, each source under a key of its own, and the shell shows them as one notification (`ErrorNotification.vue`). Its title names the rulework, because a notification is not next to what it is about; the article, when the engine names one, is in the sentence under it. One error shows as itself. Several show as a count, with the list in the details sheet, so a run of failures does not stack up. A dismissed error stays away until its source reports a new one. Dismissing repairs nothing, so the top bar keeps a button with the number of errors that still hold (`ErrorIndicator.vue`) for as long as a source has one reported. It opens the details sheet, and takes the focus back when the sheet closes. The component renders nothing and raises the notification from code (`src/lib/raiseNotification.ts`): a notification moves itself to a shared area of the page, and an element that Vue rendered and then lost track of does not come back after a dismiss.

When the engine refuses the rulework (a parse or type-check error), the panes stay: the frontend reads the rulework with its own parser, and the panes are where the author repairs it. The refusal shows as the notification, and scenarios fail with the reason until the engine accepts the rulework again.

The engine gives its problems with a rulework one by one as well, each with the article and the place it is about: an output, an input, a definition or an action (`src/lib/engineDiagnostics.ts`). The engine states facts only; the Dutch sentences are written in the editor, one per rule of the type check and a general one for a refusal without a rule. The details sheet lists these findings per article, and a finding opens its article. In the article, the Machine pane marks the row the finding is about with an icon and that sentence, or with a banner above the rule when RegelRijm is on, and the article's tab adds *bevat een fout* to its supporting text. A finding in a rulework that depends on the open one names that rulework. A refusal that is about the rulework as a whole or its preamble has no place, and YAML that cannot be read has a line number instead. The YAML pane marks nothing.

A finding that does not refuse the rulework is a warning: an output that ends in a division with no rounding, or a ratio above 10. The engine returns these with each load that succeeds (`loadLawWithDiagnostics`), and the editor marks the row with a warning icon and a sentence that starts with *Waarschuwing:*, or with a warning banner when RegelRijm is on. A warning raises no notification and does not change the tab. A row that has both an error and a warning has the icon of an error and says the two apart: the error's sentence after *Fout:* and the warning's after *Waarschuwing:*, and in RegelRijm an error banner and a warning banner.

A scenario run that fails shows the sentence above the trace up to the failure, in the result and as one line in the form. When the run stops at an article with a [marking](/concepts/markings) nobody accepted, the message names that article and says what to do: review the marking and accept it, or change the article. The details sheet shows the marking in its parts (what it is about, why it does not fit, what it would take) with a row that opens the article.

#### Scenario tabs

A scenario file opens in a tab of its own, from the *Scenario's* pane or from the rulework on Home. The tab shows `ScenarioScreen.vue`: the file's scenarios on the left with their status, the form of the selected scenario, and its result next to it. The result is the execution trace. *Graaf* opens the cross-law graph with the trace laid over it (`LawGraphView.vue`) in a sheet over the full width, because the graph does not fit in the result pane. When the window is too narrow for the result pane, *Bekijk resultaat* opens it as a sheet. `?scenario=<naam>` in the URL names the scenario shown. When several scenarios in a file share a name, the tab warns: such a link opens the first of them, and keeping names apart is up to the author.

A scenario tab belongs to its rulework, so opening one opens that rulework, and the scenarios run against it with its unsaved edits. The engine holds every saved version of the open rulework, with the edited one in place of its saved copy, so a scenario runs on the version in force on its calculation date. When the engine refuses the edited version, the rulework leaves the engine and its scenarios fail with the reason, rather than run on a saved version. A scenario runs the rulework its `When` step names, which can be another one than the file's folder; the screen says so.

The file and its unsaved edits live in `src/scenario/openScenario.ts`, one per file, kept by the `openScenarios` store so the edits survive a switch to another tab. Next to an article the editor runs the same copy: it runs the tab's unsaved edits and says it does. A run and a save read a scenario's values through one conversion (`src/scenario/inputs.ts`): the run applies the edits the way a save writes them, so the editor runs what the saved file will say.

A save keeps the comments in the file, except a `# language:` line, which Gherkin reads as a directive. A comment between a scenario's steps moves up to below its title. After the last step the indentation decides: a comment indented deeper than the title belongs to that scenario, any other to the next one.

A scenario may hold several `When I evaluate` steps. The editor runs each of them, judges the expectations of all of them, and keeps every step in front of its own expectations on a save. The trace it shows is the one of the first step.

A tab with unsaved edits, article or scenario file, has a dot in its corner, and its supporting text adds *niet opgeslagen*, so a screen reader says it as well. Closing a scenario tab with unsaved edits, switching traject, and reloading ask first; switching tabs does not, because nothing is lost.

#### The tree view (experimental)

With `panel.scenario_tree` on, a scenario tab gets a switch between *Formulier* and *Boom*. The tree (`src/scenario/tree/`) shows the provisions behind the decision, with the scenario's values at the provision that asks for them. The provision itself stands next to it, as RegelRijm or as the legal text. Both views edit the same open file, so saving and discarding work the same from either.

The tree is built from the ruleworks and not from the trace (`provisions.ts`): it holds every provision that can contribute, along `source` references and the `implements` of open terms. The run is laid over it. A value says *Niet nodig in dit scenario* when the trace does not show it read and trying other values changed nothing; a value that no provision in the tree asks for is listed apart as *Geen bepaling vraagt dit*. Hooks and overrides are not in the tree. A value that only they use, or whose use the tree cannot place, is listed as *Wel gebruikt, niet in de boom*.

For each value the editor tries other values, one at a time, and shows whether the decision changes (`sensitivity.ts`). It tries the opposite of a boolean, zero and double a number, and what other scenarios state. This is a trial and no proof, so the tried values are listed with the result.

Next to the tree stands who takes part (`parties.ts`): who decides, whom the decision is about, and anyone else the scenario has data for, each with the values the law asks about them. All of it is read from the rulework and the scenario, and none of it is stored. The deciding body is the rulework's `competent_authority`. A row's key tells the parties apart. A role comes from the provision that hands on the key, such as `bsn: $bsn_toeslagpartner`, and the trace shows whose key it was. If only a scenario column such as `partner_bsn` names the role, the panel says so. Without a role, the party goes by the `description` of the parameter that holds its key, or else by the key itself.

What people add is written into the feature file as comment lines under the scenario's title, which the engine and the scenario runners skip:

```gherkin
Scenario: Verzekerde met partner
  # cruciaal [bsn 999993660] box3.spaargeld: net onder de grens
  # voorstel [wet_op_de_zorgtoeslag#3] ontbreekt: de peildatum van het vermogen; vindplaats: onbekend
```

`cruciaal` records a person's own judgement next to the engine's, and `voorstel` notes that a parameter is missing (`ontbreekt`), should be different (`anders`) or is not needed (`overbodig`). None of them changes a run.

### Top-level pages

| Route | Page |
|-------|------|
| `/trajecten` | `TrajectChooserView.vue`: pick a traject or create one. `?sectie=` and `?law=`/`?article=` carry the intended destination. |
| `/editor/nieuw-traject` | `TrajectCreateView.vue`: the form for a new traject. |
| `/account-aanvragen` | `AccountRequestView.vue`: a public page on who can get an account and how. |
| `/uitgelogd` | `SessionExpiredView.vue`: the public landing after a session ends. |
| `/harvesting/...` | The harvester dashboard; see [Corpusinwinning](#corpusinwinning-harvester-dashboard) below. |

Older paths (`/library/...`, `/corpus-juris`, `/werkdocumenten/{ref}/...`) redirect to their current equivalents.

### Instellingen

The settings sheet (`SettingsSheet.vue`, from the account menu) has two sections, and the menu item disappears when neither applies:

- **Koppelingen**: link or unlink a personal GitHub account, shown when the deployment has a GitHub OAuth app and writes require a personal token.
- **Beheer**, for the `editor-admin` role: the feature-flag switches below, and the switch that makes writes require a personal GitHub account. These settings apply to every user of the deployment.

## Feature flags

Flags are deployment-wide, stored in the `feature_flags` table and served by `GET /api/feature-flags`. `PUT /api/feature-flags/{key}` is behind the `editor-admin` role. The frontend keeps its own defaults in the feature-flag store, `src/stores/featureFlags.ts`, so it can render before the API answers.

The list in `packages/editor-api/src/feature_flags.rs` is also the allow-list: the backend rejects a PUT for a key it does not know with 400, and the frontend then reverts the switch. The two lists therefore have to name the same keys.

| Key | Default | Effect |
|-----|---------|--------|
| `panel.article_text` | on | Offers the *Tekst* pane in the editor. |
| `panel.machine_readable` | on | Offers the *Machine* pane. |
| `panel.scenario_form` | on | Offers the *Scenario's* pane, the scenario status in the *Machine* toolbar, the scenario files on Home and the scenario tabs. Off, a scenario URL opens its rulework. |
| `panel.yaml_editor` | on | Offers the *YAML* pane. |
| `panel.notes` | on | Offers the *Notities* pane. |
| `panel.regelrijm` | off | Reads the actions in *Machine* as RegelRijm text (experimental). |
| `panel.scenario_tree` | off | Adds the tree view to a scenario tab (experimental). |
| `github.user_oauth` | off | Traject writes require the acting user's own GitHub token, and the settings sheet offers linking a GitHub account. The `GITHUB_USER_TOKEN_REQUIRED` environment variable can force this on regardless of the flag. |

Turning a `panel.*` flag off removes that pane from the editor; turning it back on adds it again. Two flags add no pane: `panel.regelrijm` changes how *Machine* reads its actions, and `panel.scenario_tree` adds a view to the scenario tab. Other users see the change on their next page load.

When the backend has no database, the PUT returns 503 and the frontend keeps the change in `localStorage`. In a development setup without OIDC a failed write is also kept locally, so the panes stay switchable.

## Data loading

Law content comes from the editor-api, and every read of a rulework or the law list goes through one module, `src/corpus`. `useCorpus()` returns the reader that `src/main.ts` installs. It reads from the traject the route names, or from the public corpus outside a traject, so no caller picks between `/api/corpus/...` and `/api/trajects/{ref}/corpus/...` itself. It caches rulework bodies, their versions and the full law list per traject, so content from one traject never shows up in another; searches, outputs and implementors are read fresh each time. Implementors are looked up only inside a traject; outside one the reader returns none, without a request. Opening a rulework to edit it asks for a fresh copy, because the save needs the current ETag.

Just after the backend starts, its public corpus may still be loading; it then answers with the code `corpus_loading` (see [Editor API](/components/editor-api#error-codes)). The reader waits. It checks every two seconds, with one check for all waiting reads, and sends the reads again when the corpus is in. A check without an answer after ten seconds counts as still loading. Meanwhile `useCorpus().loading` is true, and the library and the search say that the ruleworks are loading. A read that has waited for about a minute fails as usual. Any other error is passed on at once, and inside a traject `loading` is always false.

`useOpenLaw.ts` is the one caller that names its traject (`forTraject`). During a navigation to another traject it loads the new rulework before the route has changed, so the route cannot tell it which traject to read.

Writes stay outside the reader, and so do scenarios, notes, documents and favorites, which have their own modules. `src/composables/corpusUrls.ts` builds their URLs. `useOpenLaw.ts` saves a rulework with a `PUT` and hands the saved body to the reader, so the next read needs no request. It sends the saved text with only the edited parts of the article replaced (`src/lib/yamlPatch.ts`): comments starting with `#`, line breaks and key order stay as they were, except inside a part that is removed or written anew. A comment on the line above a removed part stays. A file it cannot change that way, such as one where a value refers to another with a YAML alias, is written out as a whole, which drops the comments. Accepting an enrichment writes the whole file as well. A save in a traject is written back to the traject's repository; the response carries the pull request it went to, which is where the "PR #N" link comes from.

Tests read the corpus from memory. `src/test-utils/corpusSetup.ts` installs an empty in-memory corpus before every test, and `installTestCorpus` fills one per traject with ruleworks, outputs, implementors and failures. A test does not fake corpus URLs.

Scenarios run on the engine compiled to WASM, loaded by `useEngine.ts` from the WASM package that `just wasm-build` writes into the app's public directory.

The `scripts/copy-laws.js` step still runs before `dev` and `build`. It copies local corpus files and the note vocabulary into a `data` folder in the app's public directory; the app reads only the ambiguity vocabulary from there at runtime.

## Design system

The UI is built from `@nldd/design-system` web components (element prefix `nldd-`). `src/main.ts` imports `src/nldd-components.js`, a generated list with one entry point per component the app renders, plus the design system's styles. `script/check-nldd-imports.mjs` keeps that list in step with the tags in the source, so a newly used component fails the build rather than silently missing. A representative slice:

| Category | Components used |
|----------|----------------|
| **Layout** | `nldd-shell`, `nldd-bar-split-view`, `nldd-navigation-split-view`, `nldd-side-by-side-split-view`, `nldd-page`, `nldd-toolbar`, `nldd-container` |
| **Navigation** | `nldd-top-title-bar`, `nldd-tab-bar`, `nldd-document-tab-bar`, `nldd-menu` |
| **Inputs** | `nldd-search-field`, `nldd-text-field`, `nldd-multi-line-text-field`, `nldd-dropdown`, `nldd-combo-box`, `nldd-segmented-control`, `nldd-switch` |
| **Lists & cells** | `nldd-list`, `nldd-list-item`, `nldd-text-cell`, `nldd-icon-cell`, `nldd-collection` |
| **Actions & overlays** | `nldd-button`, `nldd-icon-button`, `nldd-button-group`, `nldd-inline-dialog`, `nldd-modal-dialog`, `nldd-sheet` |
| **Content** | `nldd-rich-text`, `nldd-code-viewer`, `nldd-code-editor`, `nldd-title`, `nldd-tag` |

App-level CSS is small. `frontend/css/main.css` holds a few resets and the `--color-primary` token (`#154273`). `src/styles/design-system-gaps.css` holds what the design system does not offer yet, one commented rule per gap; today that is the dot on a document tab with unsaved edits. Its rules attach to an element's tag and a data attribute, never to its shadow DOM, and `e2e/scenario-tab.spec.js` checks that the dot is still drawn. Check this file after a design-system upgrade, and drop a rule once the design system covers it. Two feature stylesheets sit next to their code: `src/harvester/harvester.css` for the dashboard and `src/components/graph/graph-styles.css` for the law graph.

## Vue components

Besides the views in `src/` (`AppShell.vue`, `LibraryView.vue`, `EditorView.vue` and the top-level pages), `src/components/` holds 40 components. The ones that carry most of the behavior:

| Component | Purpose |
|-----------|---------|
| `ArticleText.vue` / `ArticleTextEditor.vue` | Render and edit article text |
| `MachineReadable.vue` / `MachineEmptyState.vue` | Machine-readable view, and the empty state with enrichment |
| `EnrichSheet.vue` | The sheet that asks what to enrich and with which model, and sends the request |
| `EditSheet.vue` / `ActionSheet.vue` / `OperationSettings.vue` | Editing definitions, actions and operations |
| `ScenarioScreen.vue` / `ScenarioForm.vue` / `ScenarioResult.vue` | A scenario tab: the scenario list, the form of one scenario, and its result |
| `ScenarioStatusPane.vue` | The read-only *Scenario's* pane, also shown in the sheet behind the scenario status in the *Machine* toolbar |
| `ExecutionTraceView.vue` / `LawGraphView.vue` (+ `graph/`) | Execution trace and cross-law graph |
| `NoteCreator.vue` / `NoteCard.vue` | Stand-off notes (RFC-018) |
| `RegelRijmPane.vue` / `RegelRijmText.vue` (in `src/regelrijm/`) | The RegelRijm readings at the top of *Machine* and the token text they show (RFC-054) |
| `DocumentList.vue` / `DocumentEditor.vue` | Werkdocumenten |
| `TasksCategoriesPane.vue` / `TasksListPane.vue` | Taken |
| `StopRunDialog.vue` | The question before a run is stopped, shared by *Taken* and the run details under *Verwerkingen* |
| `TrajectDetailsPane.vue` / `TrajectMembersPane.vue` / `TrajectIntegrityPane.vue` | Traject settings and the structure report |
| `SearchPopover.vue` / `AddLawSheet.vue` | Finding a law, and adding one to a traject: copied from the central corpus, harvested by BWB id, or converted from an uploaded PDF or DOCX |

## State

Where state lives depends on who shares it.

- State the whole app shares lives in a Pinia setup store under `src/stores/`. So far these are the feature flags (`featureFlags.ts`), the user's trajecten with the active one (`trajects.ts`), what the views publish to the shell (`appChrome.ts`), the verdicts on an enrichment under review, which have to outlive moving from article to article (`enrichVerdicts.ts`), the open scenario files, whose unsaved edits outlive a tab switch (`openScenarios.ts`), and the errors the editor is reporting, with the ones whose technical details are on screen (`errors.ts`). `main.ts` installs Pinia and starts loading the flags and the traject list; a store does nothing on import.
- State of one open document lives in a composable each caller creates, such as `useOpenLaw` for the rulework open in the editor and `useProposalReview` for deciding on a generated proposal for it. Every open document has its own, so it is not a store. An open scenario file is kept differently, because the scenario tab and the scenario status next to an article both read it, and its edits outlive either of them, so `createOpenScenario` makes the document and the `openScenarios` store keeps one per file.
- Rulework content goes through the corpus reader (see [Data loading](#data-loading)).

Other shared state still sits in module-level singletons under `src/composables/`, such as `useTasks.ts` and `useAddActions.ts`. Each moves to a store when someone changes it; there is no separate conversion.

Tests follow Pinia's testing guide. Every test starts with a fresh Pinia. A component test that needs stubbed store actions or a given starting state mounts with `testingPinia()` from `src/test-utils/testingPinia.ts` (a `createTestingPinia` with `vi.fn` spies) instead of mocking the store's module.

## Corpusinwinning (harvester dashboard)

The harvester dashboard is a section of this app, in `frontend/src/harvester/`. It reaches the standalone [Admin](./admin) API through the editor-api proxy at `/api/harvest-admin/*`, which forwards the session cookie so the admin service applies its own role checks. `packages/admin/` serves no frontend of its own.

The route `/harvesting` requires one of `harvester-reader`, `harvester-writer`, `harvester-admin` or `regelrecht-admin`; a logged-in user without one goes back to `/`. The entry point is *Harvester* in the account menu. The dashboard has its own title bar with a back button that returns to where the user came from, and a button for a new harvest job.

| Tab | Route | Content |
|-----|-------|---------|
| *Overzicht* | `/harvesting/overview` | Totals, a status breakdown and daily chart per job type, and recent failures |
| *Wetten* | `/harvesting/law-entries` | Per law its status and coverage, with actions to harvest, enrich, or reset a law whose retries are exhausted |
| *Taken* | `/harvesting/jobs` | The job queue, grouped per law or as a flat list (`?view=flat`), with a detail sheet per job |
| *Markeringen* | `/harvesting/markings` | Markings that enrichment left in the corpus: places where a construct could not be expressed. Grouped into clusters by the change that would resolve them (a format change or an operation); selecting a cluster filters the list. |
| *Untranslatables* | `/harvesting/untranslatables` | The predecessor of markings, for laws still on schema v0.5.x |

Write actions on this dashboard are enforced by the admin API, not by the frontend.

## Development

```bash
just dev editor    # editor-api + vite on :7300, against Keycloak
just dev           # the same plus the admin API, so the Corpusinwinning section works
```

`just dev` needs `.env.sso-local` (see [Auth and roles](/auth-and-roles/)). Running `npm run dev` in `frontend/` starts only Vite on port 3000 and proxies `/api`, `/auth` and `/health` to an editor-api on port 8000 (`API_PORT` overrides it).

## Deployment

The editor ships as one Docker image (`regelrecht-editor`) that bundles the built frontend with the editor-api binary, which serves the static files and the REST API. It runs on RIG/ZAD:

- **Production**: `editor.regelrecht.rijks.app`
- **PR previews**: for a pull request that carries the `deploy:preview` label

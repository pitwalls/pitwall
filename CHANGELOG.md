# Changelog

All notable changes to Pitwall. Generated with [git-cliff](https://git-cliff.org) from [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/); see [CONTRIBUTING.md](CONTRIBUTING.md#commit-messages).

## Unreleased

- Extensions can embed self-contained HTML artifacts in their tiles using `html_view`. The surface supports inline styling and optional scripts in an opaque sandbox, blocks external resources and host access, and follows the tile between layouts and windows. Artifact management remains in extensions.

## [0.9.3](https://github.com/pitwalls/pitwall/releases/tag/v0.9.3) - 2026-12-03

### Highlights

- Extensions can prepare a pinned private native runtime for the current host, reuse it only after verifying its installed hash, and cancel preparation without blocking the UI. A separate global runtime installation is unnecessary for extensions using this API.
- Extension pages, permission reviews and feedback follow the active window. Extension headers and tile text fit narrower layouts.
- Signed catalog updates are discovered for installed packages, and stale installation reviews are discarded when the offered release changes.
- Profile connection overrides stay optional; extension setup belongs on its extension page.

## [0.9.2](https://github.com/pitwalls/pitwall/releases/tag/v0.9.2) - 2026-12-02

### Highlights

- Extensions can guide secure local HTTPS setup through explicit native review, with scoped trust for their owned, supervised localhost server. macOS user Keychain and Windows current-user trust setup are supported. Linux can connect to existing HTTPS servers; native local certificate setup stays visibly unsupported there.
- Saved server connections and secure keys are retained separately when choosing a local connection. New local agents can use the approved public CA while keeping their existing profile certificate roots.
- Author Setup stays primary until a connection is ready. Permission requests focus the native review without granting access, and restart policy stays under Manage.
- Catalog refreshes retain package screenshots and README mappings, including same-count replacements, and failed media downloads can be retried.

### Features

- Scaffold supervised localhost HTTPS trust boundaries ([`59b4412`](https://github.com/pitwalls/pitwall/commit/59b44121e5c692d7d9dcae9c7a2966ca7b8ac8b6))
- Provision supervised localhost HTTPS with native trust approval ([`421d3af`](https://github.com/pitwalls/pitwall/commit/421d3afdf2957a3a6f0233a1ee42bb95bf52a544))

### Fixes

- **core:** Keep local TLS storage behind platform boundary ([`59279cf`](https://github.com/pitwalls/pitwall/commit/59279cf1b337417ca1cf40b52a7ba5e3df76ee4d))
- **core:** Version the new localhost HTTPS compatibility boundary ([`6b4029d`](https://github.com/pitwalls/pitwall/commit/6b4029df667e04e3102b807b48249b08c39000f4))
- **ui:** Keep connection setup primary until it reports ready ([`91e880e`](https://github.com/pitwalls/pitwall/commit/91e880e8eebf569693adeb37da8579b83b162ca3))
- Retain cleanup after partial local HTTPS trust setup ([`eff6ae9`](https://github.com/pitwalls/pitwall/commit/eff6ae9e5dae55ee45d1154e2af4b95bc318ba62))
- Resolve font sources for the active build worktree ([`756979b`](https://github.com/pitwalls/pitwall/commit/756979bbc160827bffa368e9950fedfd16e0f653))
- Guard local HTTPS mutations and bind approved server arguments ([`86d33a2`](https://github.com/pitwalls/pitwall/commit/86d33a20cf2ea3f251d4b072f3a620fe5eb197ec))
- **core:** Rebuild retained catalog media on every publication ([`76e9783`](https://github.com/pitwalls/pitwall/commit/76e978391cc9632c114045f21e50792ea08e7df7))
- **app:** Refresh derived README image mappings ([`36ff2a4`](https://github.com/pitwalls/pitwall/commit/36ff2a488bfa648d056a1bdfcebc848e50ec705c))
- **release:** Preserve AppRun permissions and tagged source ([`10806ee`](https://github.com/pitwalls/pitwall/commit/10806ee29341aa2487d317743fd78f8976efd633))

### Documentation

- **release:** Describe supporting localhost HTTPS release ([`4be76fd`](https://github.com/pitwalls/pitwall/commit/4be76fd1ba83d7487fba2054732c0c3dfd5cd92a))

### Tests

- **core:** Wait for completed live terminal activity bookkeeping ([`63946bd`](https://github.com/pitwalls/pitwall/commit/63946bde2590dc8973c772c455a86a2b244724e3))

### Chores

- Merge released 0.9.1 into localhost HTTPS integration ([`99b576b`](https://github.com/pitwalls/pitwall/commit/99b576b3266c1ac8189df9ef084ca0a32f67d8dd))
- Merge catalog media and release packaging fixes ([`84c7e62`](https://github.com/pitwalls/pitwall/commit/84c7e626cdf0677691d50a8db0d63b2ad72c12f1))


## [0.9.1](https://github.com/pitwalls/pitwall/releases/tag/v0.9.1) - 2026-12-01

### Highlights

- Windows discovery skips broken Claude Code native launchers and npm shims instead of opening an unsupported 16-bit application dialog. Claude launches use the validated fallback; valid PowerShell scripts and explicitly selected POSIX shells keep working.
- Settings opens in the focused tile and swaps places without collapsing the layout.
- Usage in the top and bottom bars is grouped by profile, with provider logos, compact quota meters and content-sized spacing. Accounts shows combined usage and API-equivalent cost estimates.
- Extension installation reviews have clearer next steps, readable permission summaries and centered tile controls.
- Extension setup puts Enable and Open first. Optional permissions, agent settings and package details expand when needed, while unanswered permissions and failures stay visible.
- Pitwall bundles the verified, signed Agention 4.0 extension, with guided connection setup and daily inbox workflows using Agention’s general API 10. It requires Agention server and plugins 0.9; existing settings, saved keys and extension data are retained.
- The website adds an extensions directory with search, categories and individual extension pages, including the published Terraform Diagrams and Agention 4 releases, plus clearer documentation navigation and search metadata. Preview extensions explain how to include preview releases in Browse.

### Features

- **website:** Improve docs structure and preserve navigation ([`9568c21`](https://github.com/pitwalls/pitwall/commit/9568c21e5e29c4523e40e3df8ecfb09fc33262c9))
- **app:** Summarize account usage and API-equivalent costs ([#193](https://github.com/pitwalls/pitwall/issues/193)) ([`d065f2d`](https://github.com/pitwalls/pitwall/commit/d065f2db065b81344518165e186a0448eb2a0621))
- **app:** Show profile usage with logos and token-share bars ([#195](https://github.com/pitwalls/pitwall/issues/195)) ([`7c4bc3b`](https://github.com/pitwalls/pitwall/commit/7c4bc3bc3f6e2fb60e017dfd5878414e9447dd08))
- **app:** Group bar usage by profile with compact meters ([#196](https://github.com/pitwalls/pitwall/issues/196)) ([`44a4f58`](https://github.com/pitwalls/pitwall/commit/44a4f580b464e2bc4dd6f91aa385b10c9c76bcd7))
- **website:** Add an extension directory and search metadata ([#198](https://github.com/pitwalls/pitwall/issues/198)) ([`a608fb9`](https://github.com/pitwalls/pitwall/commit/a608fb94a6c306e07b981c80b9a6a38525c6a9fb))
- **app:** Simplify extension setup and entry actions ([#201](https://github.com/pitwalls/pitwall/issues/201)) ([`4035bb3`](https://github.com/pitwalls/pitwall/commit/4035bb32c6c6ac7900e17c6c15e4a4c7343be5a5))
- **app:** Bundle verified signed Agention 4.0 ([#203](https://github.com/pitwalls/pitwall/issues/203)) ([`3bce86d`](https://github.com/pitwalls/pitwall/commit/3bce86d34355dd8de0c6867fe85f76e696179208))
- **website:** Showcase Terraform and Agention 4 extensions ([#202](https://github.com/pitwalls/pitwall/issues/202)) ([`d1ab020`](https://github.com/pitwalls/pitwall/commit/d1ab0207d956661fc910c9d0d631e17ba7a8d8e1))

### Fixes

- **website:** Keep deep docs anchors below the header ([`f260ca0`](https://github.com/pitwalls/pitwall/commit/f260ca0316564d20df1ee782a3925cdbeaf2134f))
- **website:** Keep documentation table columns readable ([`5057748`](https://github.com/pitwalls/pitwall/commit/5057748cf4d724f254b809bbe9719b20c8dd2ea2))
- **app:** Show readable extension permission summaries ([#189](https://github.com/pitwalls/pitwall/issues/189)) ([`e886995`](https://github.com/pitwalls/pitwall/commit/e88699529c83221048c53b626efa6df53501a8ef))
- **app:** Make catalog installation review a clear next step ([#190](https://github.com/pitwalls/pitwall/issues/190)) ([`6815c9a`](https://github.com/pitwalls/pitwall/commit/6815c9aa55d4f34e7a52a15def0546dd2a473bca))
- **app:** Center icons in extension tile buttons ([#191](https://github.com/pitwalls/pitwall/issues/191)) ([`c6a1e76`](https://github.com/pitwalls/pitwall/commit/c6a1e76270689d931cabeefb24228e5c729952e1))
- **app:** Open Settings in the focused tile ([#192](https://github.com/pitwalls/pitwall/issues/192)) ([`f8c9400`](https://github.com/pitwalls/pitwall/commit/f8c94005ec3179457975a24b38b70427024cfd7d))
- **app:** Swap Settings tiles without collapsing their slots ([#194](https://github.com/pitwalls/pitwall/issues/194)) ([`3fed605`](https://github.com/pitwalls/pitwall/commit/3fed6050f2ea27e3f863293928970d671b78124d))
- **app:** Remove excess spacing from profile usage bars ([#197](https://github.com/pitwalls/pitwall/issues/197)) ([`94a4135`](https://github.com/pitwalls/pitwall/commit/94a4135d260719a95e98fb0466ae78cd42a2027c))
- **core:** Skip broken Windows Claude launchers ([#199](https://github.com/pitwalls/pitwall/issues/199)) ([`cd80917`](https://github.com/pitwalls/pitwall/commit/cd809177af53d34af5ecf752e6facc56e1e4d338))

### Documentation

- **release:** Record published 0.9 host and signed packages ([`9e266eb`](https://github.com/pitwalls/pitwall/commit/9e266eb678c53832877266b36776735c50a2fb13))
- **release:** Verify live catalog and released host Browse ([`e9729f7`](https://github.com/pitwalls/pitwall/commit/e9729f7836a1026be6e7ca418f4b61b2459078ff))
- **release:** Highlight the 0.9.1 desktop fixes ([`7c3ca9d`](https://github.com/pitwalls/pitwall/commit/7c3ca9d098c3ecd3bdfbddc82348b3c75d3c55c3))

### Tests

- **website:** Cover native fragment history restoration ([`83442e3`](https://github.com/pitwalls/pitwall/commit/83442e3e668df2938ba8bedb09959df7d567b9e3))


## [0.9.0](https://github.com/pitwalls/pitwall/releases/tag/v0.9.0) - 2026-11-29

- Extensions can draw their own Setup view using host-owned settings and secure credential fields. The public SDK supports approved native programs, supervision, pinned downloads, external sign-in links and project-scoped agent environment variables.
- Agention 3.0 brings a fresh inbox, secure connection setup, optional local server management, and pinned Claude Code/Codex plugin setup. Updates preserve extension data and saved credentials while asking for new permissions.
- `pitwall extension new --program` scaffolds a helper with explicit approval and fake-program tests. C4, Notes and Agention packages include their license and listing media and require the matching 0.9 runtime.
- Catalog operators can create password-encrypted signing keys with `pitwall catalog setup --directory`, and publishers sign packages with `pitwall extension sign --key`. Extension packages, catalogs, block lists and reviews use purpose-specific `.pwsig` signatures verified by Pitwall; no external signing tool is needed. This replaces the preview's Minisign keys and signatures, which must be recreated with Pitwall.

### Highlights

- Next up moved to the agent's tile, and the right Details panel is gone. While prompts wait for an agent, its tile's header shows "2 queued"; click it (or "Show Next up for <agent>" in the command palette) for a small popover with the numbered queue, Send now and Remove, items an extension queued marked as before, the Auto-send switch and the last prompt sent. Esc or a click outside closes it. You still queue with "name: prompt" in the palette, Review's "Add to Next up", `pitwall queue` or an extension, and Auto-send works as before; the prompt box that sat in the panel is gone. So are the panel's Changes list and Files tab (Review and the files viewer have both), its worktree list (the sidebar has it), the top bar's Details button and ⌘. (Ctrl+>). An extension's right-panel sections (`contributes.panels`) still install but aren't shown, and `pitwall extension check` says to make them views.
- A simulator an agent starts opens in Pitwall, beside that agent. When an agent boots an iOS Simulator or starts an Android emulator (`simctl boot`, `flutter run`, `expo run:ios`, `emulator -avd`, …), its screen opens in a device tile right of the agent's terminal, without taking the keyboard. A boot Pitwall can't tie to one agent is only offered ("iPhone 17 started", Open in Pitwall), and a tile you close stays closed. Ask an agent to "show me on the simulator" and it boots one if needed and opens it the same way (Pitwall's MCP tool `show_device`, or `pitwall open --device`); it only shows you the screen. `general.deviceAutoOpen` (beside, offer, off) and `agents.showDevice` turn each off.
- Agents can set up your extensions. Ask the Race Engineer (or any agent) to set one up and it reads where it stands with `pitwall extension status`, the same checklist as its card plus the next step, and moves it forward one step at a time. Each change (install, turn on, a setup action, confirming and starting its server, its first sign-in, a setting) shows you an approval in Pitwall naming the agent and listing exactly what will run; nothing runs until you approve, and a declined step isn't asked again. Keys never go through the agent: it opens Settings next to its terminal at the field, and you enter the key there. A sign-in link opens in your browser and the agent only hears that it did. The agent can't grant more permissions than turning on shows, delete an extension's data or let it send without asking. `pitwall extension list`, `status` and `log` read; `pitwall extension --help` lists the rest.
- Updating an extension no longer breaks running agents or its server. Update is now one ordered step, listed in full on the review with every command: Pitwall stops the extension's server and backs up its data, installs the new files, updates the server's program if the new version needs it, starts the server and checks that it and the inbox come back, and only then updates the plugin in your agents. If the server doesn't come up, Pitwall puts back the previous extension, its data and the previous server by itself, and says what failed. A setup that fails for one account keeps the update and offers Retry. Go back asks whether to put the data backup back too. Agents started before an update keep the setup they started with until restarted: their row and pane show *old setup*, the extension's card lists them with Restart now and Restart all idle, and `pitwall agent list` says so. Settings → Extensions → "After an update, restart agents that use the old setup" is Ask (default), When idle (only once an agent has waited for you for 30 seconds, one at a time, continuing its conversation; never one that is working or waiting on an approval) or Never, and each card can override it. Agention 1.3.0 backs up its database with `agention backup`. For authors: `service.backup`, the manifest's `update` block, and `docs/extensions/updates.md`.
- Agention from its releases. The operator API Pitwall's inbox uses shipped in Agention v0.5.0, so the extension (now 1.1.0; Settings → Extensions offers Update) pins Agention's plugin to v0.6.0 and no longer needs a pre-release server. A new button, "Install Agention's server here", installs that server on this computer with npm after you confirm. A server from a pre-release build can't be upgraded in place: start the released one with a new data folder.
- Agention 0.7.0. The extension (now 1.4.0) pins Agention's plugin and server to v0.7.0. Its plugin refuses an older server, so Update first installs the 0.7.0 server Pitwall runs for you, after a backup of its database, and only then sets up your agents again. Agents already running keep working with the new server until you restart them. If you run your own server, upgrade it to 0.7.0 before you set up your agents again.
- Extensions can keep a local server running. An extension whose agents need a server on this computer can declare it, and Pitwall installs it through the extension's own install button, checks its version, starts it, restarts it if it stops (after 1, 5 and 30 seconds, then it gives up and shows the server's last lines), and stops it with everything it started when you turn the extension off, update or remove it, or quit. Nothing runs until you confirm the exact command once, and an update that changes it asks again. The server gets only your PATH, home and language, plus what the card lists. Its output is in the extension's Log, and its data is in a private folder of its own that Remove keeps unless you say otherwise. A server you already run on the same address is left alone: the card says "running elsewhere" and uses it. A first sign-in button opens the one-time link the server prints in your browser and keeps it nowhere. Agention 1.2.0 uses this: turn it on, confirm, sign in. For authors: `pitwall extension new --service` and `docs/extensions/service.md`.
- Questions from your extensions' inboxes in the floating "needs you" control. While you're in another app, the open questions of an extension that is on (Agention, the demo inbox) are cards under your agents': who asks and in which thread, the suggestions to click, a field for your own answer, Decline and Open in inbox. It's the inbox's own question, so answering it in either place answers it in both. With no such extension on, the control is as before.
- The floating "needs you" control says who waits and what for. Instead of a tile with a count, it's a pill with the agent's logo and name and one plain line of what it wants ("Run: pnpm test", "Edit src/cart/total.ts", the question), with Accept and Reject right on it for a plain yes or no, and "+2" when others wait. Opened, it shows one prompt at a time, oldest first, with "1 of 3" and arrows: a summary made of lines of the prompt itself over the terminal rows that ask, and Show all. ⏎ accepts and esc rejects, both re-checked against the screen like the buttons; ←/→ go between prompts. After an answer it says "Sent to api-fix" for a moment and moves on; if the prompt changed, "The prompt changed: nothing was sent." Accept all appears only when every prompt is a yes or no.
- The floating control's size is yours. Resize the open card by any edge or corner; go back to the pill and a click brings it back at the same size. A double click on an edge goes back to the default, and the size is kept for the next start.
- Writing extensions. `pitwall extension new my-inbox` writes a working starter (a manifest and a small Node adapter showing one inbox thread), and `pitwall extension check` and `test` check a folder offline: its manifest, what it would run and set in plain words, and its adapter actually answering. In Settings → Extensions, "Load from folder…" uses your folder where it is, never copied, marked "development", with Reload; Log on any extension shows what Pitwall and its adapter said to each other, secrets taken out. Stopping an adapter now stops everything it started. The author's guide is in `docs/extensions/`.
- Extensions update from their own releases, without waiting for Pitwall. An extension whose manifest names a git `source` is checked at start, once a day and with "Check for updates" on its card; a newer release tag is fetched only when you press Review, which lists what changes on this computer (its program, the variables it sets on agents, its setup commands, settings and source), and installed only when you press Update. The card shows where it came from (tag and commit) and when it was last checked; "Go back" returns the copy from before the last update. A setup action whose commands changed is unticked and asks to be run again. "Add from Git…" under Available installs one from an https repository the same way. Pitwall never runs anything from a fetched release, refuses a tag that moved, and never asks for a password. Agention's extension now releases from this repository, tags `agention-v*`.
- Extensions from npm. An extension's manifest can name an npm package as its `source` instead of a git repository, and "Add from Git or npm…" under Available installs one by its package name (npm's registry, or another https one). Checks, Review, Update and Go back work as for git, and the card says "From npm: …" with the version. Pitwall reads the registry and downloads the package itself, with no sign-in: it checks the download against the registry's sha512 integrity, unpacks only plain files, refuses a version that changed after it was seen, and never runs npm, node or a package's scripts, nor installs its dependencies. For authors: "Publishing on npm" in `docs/extensions/manifest.md`.
- Extensions can read what Pitwall knows, with your permission. An extension written for the new manifest format 2 says which permissions it asks for (your agents, your projects, your worktrees, its own connections), each with its reason, and turning it on shows them first: grant or refuse each, and nothing runs until you press Turn on. Its card lists them with the date you answered and a switch; turning one off applies to its very next call. An update that asks for more says so before installing, and the new permission stays off until you allow it. A program the extension starts gets the same grants on Pitwall's socket, your own terminal is unchanged, and Activity, next to Log, lists every call it made and what was refused. Extensions also get text, choice, switch and number settings. Existing extensions work as before. For authors: `pitwall extension new --protocol 2`, and the new pages in `docs/extensions/`.
- Extensions can add view tiles, commands, badges and notifications. A view opens from the command palette ("Open …") as a tile next to your terminals, showing a list with the selected item's details, a page of fields and text, or a status. Like the inbox, you can move it, maximise it, open it in its own window, and it's back after a restart. An extension's commands appear in the palette under its name. It can put a count or a few words on an agent's or a project's row in the sidebar, and a click opens what it points to. With the new Notify permission it can send you notifications, at most three a minute, only while Pitwall isn't in front, each marked with the extension's name. Before you turn an extension on, Settings shows what it adds, and an update's review lists what changes. Pitwall draws all of this itself, and none of it lets an extension act on your agents. The demo inbox now has a "Demo runs" view to try. For authors: `pitwall extension new --view`, and `docs/extensions/views.md`.
- Extensions can act, each step behind a permission you grant. All four start off. "Show you files and pages" opens a file at a line or a page next to an agent, as the agents' own show tools do, without taking the keyboard or bringing Pitwall forward. "Focus an agent" moves the focus to an agent's tile, but only while Pitwall is in front. "Send text to your agents" puts text in an agent's Next up, drawn in its own colour with "From <extension>". It waits for you to press Send: Auto-send skips it unless you turn on "Send what <extension> queues without asking", which is off and comes with a warning. It's at most 4000 characters, one item every 10 seconds and three waiting per agent, and you can remove it like your own. "Start agents" asks you every time, showing the project, the tool and the first prompt in full. Nobody answering in time means no, and it's limited to three requests in ten minutes. The two that reach your agents explain the risk in plain words on the permission screen and in an update's review. None of them changes what an agent itself may do. Activity logs every call with what it asked for, refused or not. View buttons can use the same actions, and a button without its permission is shown disabled, saying which permission it needs.
- Settings can be a tile. "Open as a tile" in the Settings dialog's header (or "Open Settings as a tile" in the command palette) puts the same Settings, every page, in a tile of the layout at its full size, with the page list beside the page, or above it in a narrow tile. Like the other tiles it focuses with a click, maximises with ⌘⏎, moves by its bar, opens in a window of its own and back, and is there after a restart at the page you left. There's only ever one Settings: the dialog hands over what you were typing, and while the tile is open, the Settings shortcut goes to it.
- Agents can show you Settings. Ask an agent where a setting is and it opens Settings at that page in the Settings tile next to its terminal, or switches the tile you already have (Pitwall's MCP tool `show_settings`, or `pitwall open --settings <page>`; `--extension <id>` unfolds an extension's card). It only shows you Settings: the agent gets nothing back from it, can't change anything there, and the keyboard stays where it was. Off with Settings → Agents → "Agents can show you Settings" (`agents.showSettings`). Extensions can't use it.
- Extensions can add a web page that opens from the command palette in a web tile. The page has its own browser data, apart from your accounts, and can't reach Pitwall: https, or a local address on this computer only. For authors: `pitwall extension check` describing the new permissions, and `docs/extensions/actions.md`.
- Switch a files tile's or window's folder yourself. The folder in its bar opens a menu: your repository's worktrees with their branches (the one shown ticked, filter by typing), "Open folder…" with a path field (`~` works) or the folder picker, "Up to parent folder" and "Back to the agent's folder". A folder's right-click menu in the tree has "Open as root", and the command palette has "Files: open folder…" and "Files: switch worktree…". The new folder shows its own branch and git status, tabs that are there too stay open, unsaved edits are never dropped (the switch is refused until you save or discard them), and the folder is kept for the next start. Folders on this computer only; an agent on another machine's files keep its folder.
- A text editor. "New file" or "Open file in editor…" in the command palette, or "Open in editor" in the files viewer, opens an editor tile next to your terminals for any file on this computer, its files in tabs that show unsaved edits and git's status. It edits with several cursors (⌘-click, ⌘D for the next match, ⌘⇧L for every one, ⌥⌘↑/↓), comments lines out by the file's language (⌘/), types brackets and quotes in pairs, indents after an opening bracket, goes to a line (⌃G), and marks the lines changed since git's last commit in the margin. ⌘S saves, ⇧⌘S saves as, ⌥⌘S saves all; a new file is named on its first save, and closing a file, the editor, its window or Pitwall asks about unsaved edits. When an agent changes an open file, the editor shows it at once if you have nothing unsaved; otherwise it asks, as the viewer does: Keep mine, Take theirs or Show difference. Files up to 2 MiB are edited, up to 10 MiB shown read-only. Like the other tiles it moves, maximises, opens in a window of its own, and is back after a restart with its files (not their unsaved text). There's no autocomplete, language server or debugger.
- Start an agent and give it its task in one command. `pitwall agent new --kind claude --project ~/code/api --name api --prompt "fix the failing tests"` (or `--prompt -` for stdin, `--prompt-file task.md`) puts the task in the new agent's Next up as it is created, as `pitwall queue add` would, and it goes in when the agent is first free, as long as Auto-send is on. It works for any kind, terminals included, and with `--machine`, where the approval shows the task too. The JSON gains `queued` and the text output says "Queued its first instruction". An empty prompt creates nothing. If the agent is created but its task can't be queued, the command says so, prints the agent and exits 1 (`queue_failed`), so a script can retry with `queue add <id>`. Nothing else is asked of you beyond what `agent new` and `queue add` already ask. The `pitwall` skill now shows this for "start an agent to do X".

### Fixes

- An extension's setup now covers every account of a tool. Setting up an extension such as Agention ran its commands (`claude plugin install …`) only for the tool's own folder, so agents on your other Pitwall accounts of that tool didn't get its plugin, while Settings showed setup as done. A setup step for a tool now runs for the tool's default folder and for each of your accounts of it, each with that account's own folder, and the confirmation lists every command under the account it is for. The step is ticked only once every account is covered; otherwise it says which accounts still need it. Setup also keeps covering accounts you add later: Pitwall runs the commands you already confirmed for the new account by itself, while the extension is on, and never runs commands you haven't confirmed (after an update changes them, it asks again). If you have accounts and set up an extension before this version, Pitwall finishes setting it up for them at start, or the step asks you to run it again.
- Asking for a worktree now shows that worktree. An agent whose files were shown from a folder above its repository (its home folder, a projects folder) asked for a sibling worktree by its path, its folder name or its branch, in a tile or a window, and the viewer stayed on the home folder with the worktree a folder in it, or answered that no such worktree exists. A `root` is now always the root, with that worktree's branch and git status; a name is also looked up in the repositories inside the agent's folder; a folder in another worktree roots the viewer there; and the answer gives the root actually shown, with a note when it isn't plainly what was asked. Agents are told to pass `root` for a worktree (`pitwall open --root`, the `root` of `show_files` / `show_folder`).

### Features

- Install Agention's server from the extension ([`a9c5d57`](https://github.com/pitwalls/pitwall/commit/a9c5d571fdd43c5a0a41a983d45bb943667dc8f4))
- **app:** Answer inbox questions in the float, resize any edge ([`8c128c9`](https://github.com/pitwalls/pitwall/commit/8c128c9ed181a27bb074e2484711e7112981a02b))
- **app:** Preview the float inside the main bench window ([`708f12a`](https://github.com/pitwalls/pitwall/commit/708f12a5c96df627f5e96f5a44d4fa398ded8d1f))
- **core:** Extension checks, starter, log and process groups ([`d308c0a`](https://github.com/pitwalls/pitwall/commit/d308c0af2bc2598081ad2e9fb3ea664e6b7df480))
- **app:** Load an extension from a folder, with reload and a log ([`1323d39`](https://github.com/pitwalls/pitwall/commit/1323d39fd828b217073974165b5078d5f01bc898))
- **cli:** Pitwall extension check, test and new ([`15cd944`](https://github.com/pitwalls/pitwall/commit/15cd94475e887db41ffde21dbb6fe827dc6ee0a4))
- **core:** Fetch and update extensions from a git source ([`29896eb`](https://github.com/pitwalls/pitwall/commit/29896eb882ec261c6bd7d69e45cb46f72eb4b567))
- **app:** Check, review and install extension updates from git ([`55c0a4c`](https://github.com/pitwalls/pitwall/commit/55c0a4cff7057ca6cf6530f50f52c11d4bcff025))
- **core:** Describe an extension's source in extension check ([`1c51f53`](https://github.com/pitwalls/pitwall/commit/1c51f53933384ca45a94e23f20a951f49e06b938))
- **core:** Manifest format 2, permissions and protocol 2 ([`0e08bc7`](https://github.com/pitwalls/pitwall/commit/0e08bc7a979e6bcab6dfbfd857ee4a8560105eb5))
- **daemon:** Extensions as callers with permission-checked reads ([`fcd8105`](https://github.com/pitwalls/pitwall/commit/fcd81057f871a07f22597b8bdba6a5dfbf2e1b2c))
- **cli:** Pitwall extension new --protocol 2 ([`82cc434`](https://github.com/pitwalls/pitwall/commit/82cc43475ee89594f56afb1cd0b42c3704d6b2d6))
- **app:** Extension permissions, calls and activity in settings ([`1bd2a3f`](https://github.com/pitwalls/pitwall/commit/1bd2a3f5a715d5ccba829f0f9b41abb4e7011da8))
- **core:** Views, commands, badges and notifications in format 2 ([`9ee5dd2`](https://github.com/pitwalls/pitwall/commit/9ee5dd23df85ae7bb1b5b935d7eed79166d0048f))
- **cli:** Pitwall extension new --view ([`7fcf404`](https://github.com/pitwalls/pitwall/commit/7fcf4046f8973898a2b40c700b1a896673162ba0))
- **app:** Extension view tiles, commands, badges and notifications ([`19a83f9`](https://github.com/pitwalls/pitwall/commit/19a83f94d7b055ea24516f6115aee6d339156099))
- The demo inbox draws a view tile, a command and a badge ([`ac45abc`](https://github.com/pitwalls/pitwall/commit/ac45abc9c94fe6aabc020459643179901f719d42))
- **core:** Mark next up items with the extension that queued them ([`1b10f43`](https://github.com/pitwalls/pitwall/commit/1b10f433cae43a2456b4cd0ff5820ce3363ac6d4))
- **core:** Action permissions, panels and web views for extensions ([`36ef8d6`](https://github.com/pitwalls/pitwall/commit/36ef8d6cfa8d526e116d7bbe9c5c2c7b1ac4f474))
- **daemon:** Let extensions show, focus, queue and start behind grants ([`8a75e8a`](https://github.com/pitwalls/pitwall/commit/8a75e8a2c3de5d9f11db915a627c9a4c5ef44fc2))
- **app:** Extension actions, panel sections and web views ([`0ca2260`](https://github.com/pitwalls/pitwall/commit/0ca226002139ba40365732b2f944c52c8cab54f8))
- Update extensions from an npm package ([`dcf48e6`](https://github.com/pitwalls/pitwall/commit/dcf48e62c96b9540c3e43ffdf996705c2f7c95ae))
- **app:** Add extensions from an npm package in settings ([`a16e566`](https://github.com/pitwalls/pitwall/commit/a16e566042bc22c110d35310beba65b8292acde6))
- **daemon:** Let agents show the user settings at a page ([`8d1611c`](https://github.com/pitwalls/pitwall/commit/8d1611c0b592bae2799a1f3427c7793de0902b37))
- **cli:** Show settings with pitwall open --settings ([`f06e174`](https://github.com/pitwalls/pitwall/commit/f06e174dd8d3baca1f307f4a6dc0b52b752b7a51))
- **app:** Settings as a tile in the layout ([`e73f952`](https://github.com/pitwalls/pitwall/commit/e73f952c2d48c7e25b4c865742dd3468fa9fe06c))
- **app:** Open the settings tile for an agent's show_settings ([`9091140`](https://github.com/pitwalls/pitwall/commit/90911405bfa7ebf449a3cbdede8b4cd7ca6d4bc5))
- **app:** Bench commands to maximise and size the settings tile ([`9db321d`](https://github.com/pitwalls/pitwall/commit/9db321d19b07b067757a2397d98b13c36a23a936))
- **core:** Start a program in its group with only the env it is given ([`1ac6121`](https://github.com/pitwalls/pitwall/commit/1ac61211c0fab1f6f987be5420b7622a6b58d61c))
- **core:** Let a format 2 manifest declare a service ([`ad0e9fe`](https://github.com/pitwalls/pitwall/commit/ad0e9fe3e55b44826350b20c27f6e90dbad1eb07))
- **cli:** Write a starter with a local server with --service ([`0bafa81`](https://github.com/pitwalls/pitwall/commit/0bafa815964c28b989d66b0ca895b7771b0c1117))
- **app:** Keep an extension's service running while it is on ([`1bee517`](https://github.com/pitwalls/pitwall/commit/1bee517dd94f03eab872166daf4deee15996690d))
- Run the agention server as the extension's service ([`e7e4364`](https://github.com/pitwalls/pitwall/commit/e7e436414ea27e030705a71f260467c6ac876e49))
- **daemon:** Let agents read and set up extensions, each step asked ([`b329f4e`](https://github.com/pitwalls/pitwall/commit/b329f4e7323665386477124ea41c259f6396da96))
- **app:** Set up extensions for agents with the card's own code ([`92bb4e8`](https://github.com/pitwalls/pitwall/commit/92bb4e8ea0d89d62cf675be2e4de732b00bd59e7))
- **cli:** Add pitwall extension list, status and the setup commands ([`f2c75c3`](https://github.com/pitwalls/pitwall/commit/f2c75c3d00e0b4d137f264c3b3aa6064606ad56d))
- **core:** Plan an extension's update as one ordered step ([`139cd39`](https://github.com/pitwalls/pitwall/commit/139cd397a41da1b6bab3270bf00955ec35ec5f0f))
- **core:** Tell which agents started before an extension changed ([`40ef324`](https://github.com/pitwalls/pitwall/commit/40ef3245b3d60ae5d63f729eec57e1f76695b510))
- **core:** List an extension's users and confirm a reviewed service ([`e06ebad`](https://github.com/pitwalls/pitwall/commit/e06ebadf89d97544ad9fe82ec2f458666c13b84e))
- Add a setting for restarting agents after an update ([`078d1cb`](https://github.com/pitwalls/pitwall/commit/078d1cb321afac0d9ccd25c760e66fc415075cd9))
- **app:** Update an extension as one ordered step ([`d055259`](https://github.com/pitwalls/pitwall/commit/d055259d02f54d880e15bd2ca12fb61c75ad00e4))
- Back up agention's database before an update ([`f08ba14`](https://github.com/pitwalls/pitwall/commit/f08ba1410e10ee8c19727d7dbffbad673cb61bd2))
- **app:** Switch a files tile's or window's root from its bar ([`47b2ca7`](https://github.com/pitwalls/pitwall/commit/47b2ca79e3c5e5a5947c10e8ac103b0ec543f45c))
- **ui:** Show files and a preview as tiles beside the terminals ([`143f19d`](https://github.com/pitwalls/pitwall/commit/143f19d4dd07c77b17f24a79cff5b9f1b2f5551a))
- **ui:** Add Files and Web views to the demo bridge ([`00a857e`](https://github.com/pitwalls/pitwall/commit/00a857ec9a81d5deff7fa7257c8c1967837361a6))
- **website:** Build the landing page around one main demo ([`88790b1`](https://github.com/pitwalls/pitwall/commit/88790b16348820a4891ad38181c439cd4c5420f2))
- **app:** Show made-up agents in the float's bench preview ([`ebb58fe`](https://github.com/pitwalls/pitwall/commit/ebb58fec8a986e23e452a0bdf32951706d4014c4))
- **app:** Show who waits and what it wants in the floating control ([`2c1ab98`](https://github.com/pitwalls/pitwall/commit/2c1ab98c6fd11e40d8b52d62b0a14cc5f79016cc))
- **website:** Explain answering prompts from another app ([`04a1ef9`](https://github.com/pitwalls/pitwall/commit/04a1ef90f3ea71da708a3499893275701dba9b58))
- **core:** Add the device tile's video framing and simulator input ([`90f0f14`](https://github.com/pitwalls/pitwall/commit/90f0f14b5527acb064e504581db9756b9189c9ea))
- Stream and drive a headless iOS Simulator from a helper ([`000262b`](https://github.com/pitwalls/pitwall/commit/000262b2a3c8a8dffc1e3d64d606f32554b9a501))
- **app:** Decode device video with VideoToolbox ([`eeb2f6f`](https://github.com/pitwalls/pitwall/commit/eeb2f6f24e20f11115bb8af85e4592b9a6f8c0db))
- **app:** List devices and run a device stream from start to stop ([`19700be`](https://github.com/pitwalls/pitwall/commit/19700be8aa8aa1ecacf420f17455d62847c7649b))
- **app:** Show a device's screen in a tile ([`bef15c8`](https://github.com/pitwalls/pitwall/commit/bef15c8114ce0d600b4868f90fbe1e856a2a3ab8))
- **release:** Bundle the ios simulator helper on macos ([`c1d32b8`](https://github.com/pitwalls/pitwall/commit/c1d32b8f5ffb2b9caa95f028b2fd0abb4e63e961))
- **app:** Edit with several cursors, comments and bracket pairs ([`e39865d`](https://github.com/pitwalls/pitwall/commit/e39865d2e7d80baddce554664790da3845d299e3))
- **core:** Save, create and ask git about files by their full path ([`24c9eab`](https://github.com/pitwalls/pitwall/commit/24c9eabf0ae7423f00420485333814c291c7e7d7))
- **app:** Add a text editor tile with tabs, saving and git marks ([`7acd07f`](https://github.com/pitwalls/pitwall/commit/7acd07faa709006fa1c58a3fe6bb0558dd1a59c0))
- **app:** Open the editor from the palette and the files viewer ([`1d5b508`](https://github.com/pitwalls/pitwall/commit/1d5b508182357d195290061d7127621569731629))
- **daemon:** Let agents show the user a device's screen ([`1df0348`](https://github.com/pitwalls/pitwall/commit/1df0348d5159f84fe8d346ba57c6a3bdc01b57ff))
- **core:** See agents starting simulators and emulators ([`9772d0b`](https://github.com/pitwalls/pitwall/commit/9772d0b2b4e10e60c9e53ba8df25b223d70c0dea))
- **app:** List when simulators booted and ask adb's server directly ([`a88d3e6`](https://github.com/pitwalls/pitwall/commit/a88d3e662843c7efe89a7334760bfdd2da0a354b))
- **app:** Open a device beside the agent that started it ([`bc2ab23`](https://github.com/pitwalls/pitwall/commit/bc2ab233b1615e6ff9f23614549bea2d840cffd9))
- **daemon:** Queue a first instruction when agent.create is asked ([`d037317`](https://github.com/pitwalls/pitwall/commit/d037317a157432ccefca13538f088dd610351e7c))
- **cli:** Give a new agent its first instruction with --prompt ([`7024800`](https://github.com/pitwalls/pitwall/commit/70248003e9a0f68c0ba65e5ec71d8d9d4076ad39))
- **app:** Move next up from the details panel to the agent's tile ([`7db31d1`](https://github.com/pitwalls/pitwall/commit/7db31d18a1ac4e5de4288b2b4900a03552796bcf))
- **core:** Read extension panels but never draw them ([`e3ed794`](https://github.com/pitwalls/pitwall/commit/e3ed79457a75e3e51c44e83737d53e695c74c7fb))
- **ui:** Show next up on the agent's tile in the web mock ([`78548e0`](https://github.com/pitwalls/pitwall/commit/78548e029b2cad9ca4e0231cd3be4381dabd2c20))
- **core:** Read tiles and the memory permission in manifests ([`82bb439`](https://github.com/pitwalls/pitwall/commit/82bb43900b0fc56fc185d5a7a6c7b420c704a638))
- **core:** Read the content a tile accepts in manifests ([`ce5c30a`](https://github.com/pitwalls/pitwall/commit/ce5c30a2337fce84334f24be3afa76e57fd3a9b8))
- Add the tile host runtime with wit 0.1 ([`ca19960`](https://github.com/pitwalls/pitwall/commit/ca1996083a8c8b3e4e288bc73d6bac35c5aba017))
- Add the c4 tile core as its own cargo workspace ([`20f799c`](https://github.com/pitwalls/pitwall/commit/20f799ca501a99e954aa5abf7fa8a100b0a59e54))
- **website:** Add docs includes, wit reference, llms.txt and link check ([`1518388`](https://github.com/pitwalls/pitwall/commit/15183887e836d5ee7e319a09d10babb4b7698be5))
- **website:** Add the extensions docs group as a preview ([`65151e4`](https://github.com/pitwalls/pitwall/commit/65151e4df7f4e5503d4f807dbfe9f989b0f2c2fa))
- **website:** Add agent tools to the extensions docs ([`bb1b05d`](https://github.com/pitwalls/pitwall/commit/bb1b05d2be8176c5c9e16513c22d70a68e162c27))
- **website:** Split the cli reference into a page per command ([`749ae05`](https://github.com/pitwalls/pitwall/commit/749ae058f656c6a3709083783b86e74d997242f1))
- Add the pitwall-extension guest sdk and port the hello tile ([`6154af8`](https://github.com/pitwalls/pitwall/commit/6154af8f83e0a74ec183abf3d0e10f17dc672d51))
- Add the pitwall-extension-test harness for tiles ([`1c29dab`](https://github.com/pitwalls/pitwall/commit/1c29dab70c04b0af375cff95a9937cb9e50efd5c))
- **cli:** Add tile templates, dev and component checks to extensions ([`2c883b4`](https://github.com/pitwalls/pitwall/commit/2c883b4b6db4aeb6c89c178581884a19fccc5177))
- **core:** Add the memory permission and preview folders of tiles ([`5e086e9`](https://github.com/pitwalls/pitwall/commit/5e086e9afe06f65b5d8bdb6b5a0b180b71fdc918))
- **daemon:** Add extension.devReload and installing from a folder ([`b30633f`](https://github.com/pitwalls/pitwall/commit/b30633f66b77b16e730fca47083ec63898cbf3a1))
- **cli:** Install an extension of tiles from a folder ([`ae5e961`](https://github.com/pitwalls/pitwall/commit/ae5e961ce3264f059cede27110fdf35145ad945b))
- **app:** Draw extensions' tiles and install them from a folder ([`df10a48`](https://github.com/pitwalls/pitwall/commit/df10a48195b4b45cb00d664c69b7c05ea10841ce))
- **website:** Add the for coding agents page and the skill download ([`46a869c`](https://github.com/pitwalls/pitwall/commit/46a869c43a587c91468a38dc361f69cde6e73572))
- Add the notes tile preview on the tile sdk ([`0762d23`](https://github.com/pitwalls/pitwall/commit/0762d23f7678d046597fd4858af93198740bb87c))
- **app:** Open extensions' tiles from a project's menu in the sidebar ([`e7bfce3`](https://github.com/pitwalls/pitwall/commit/e7bfce31dad7454bedb8894bf1e422f865f8e4ab))
- **app:** Give hidden tiles a minute before suspending them ([`20e1cd8`](https://github.com/pitwalls/pitwall/commit/20e1cd806d3f7a1543c443c5707be25fce810c58))
- **app:** Move focus with tab in a tile and scroll to a keyed node ([`3dc760c`](https://github.com/pitwalls/pitwall/commit/3dc760c42c6d826eab14f6b68783a93594193f14))
- **app:** Check a tile's imports when it is installed or loaded ([`3f98d15`](https://github.com/pitwalls/pitwall/commit/3f98d152d84829d9cadbc57bffd60f8d9919669a))
- Add field blur, batch reads and button sizes to wit 0.1 ([`c4a5f8e`](https://github.com/pitwalls/pitwall/commit/c4a5f8e51a19d7c007d4cacf5bba6797096d1aad))
- Drive focus, time, size and restarts in the tile harness ([`dfbd17d`](https://github.com/pitwalls/pitwall/commit/dfbd17df82bce4f445957183b9292664157be265))
- **app:** Draw tile button sizes, hover groups and filling fields ([`82a8e0e`](https://github.com/pitwalls/pitwall/commit/82a8e0e4d3a72ab225415902800e1602e237cef7))
- **cli:** Relative sdk paths, no skill copies and icon checks ([`bdffef7`](https://github.com/pitwalls/pitwall/commit/bdffef7fc313a14975566dade25ef7f789ed2b37))
- Save notes on blur and read them in one batch ([`98847f3`](https://github.com/pitwalls/pitwall/commit/98847f3d8b4e22b3cc5c3a12b46617b048fbbe43))
- Add canvas, drag and drop, and code and diff views to tiles ([`761c484`](https://github.com/pitwalls/pitwall/commit/761c484dcbf53c38d04cec8701ddb25dd45d1cbe))
- **app:** Draw tile canvases, drags, and code and diff views ([`024a577`](https://github.com/pitwalls/pitwall/commit/024a5776a183f6f7677a75c66914d515856c8009))
- Draw c4 diagrams on the tile canvas ([`385c679`](https://github.com/pitwalls/pitwall/commit/385c6796b36a11f8fe2f2c0742b8d68d136987d8))
- Add the agents' questions group to the tile host and sdk ([`109840d`](https://github.com/pitwalls/pitwall/commit/109840dfc7caffc1fbd0bcc653014b79ba61ecdb))
- **app:** Show tiles' badges and questions and let tiles queue prompts ([`5bfb475`](https://github.com/pitwalls/pitwall/commit/5bfb4750174db3e9287a08b7c4e80e3f9c55f6f0))
- Add list, table, tree, menu, markdown and image components ([`51bcf9f`](https://github.com/pitwalls/pitwall/commit/51bcf9f4264b9d064061d5f42717c258ea4e18b1))
- **app:** Draw tile components with pitwall's own lists and menus ([`5c222b1`](https://github.com/pitwalls/pitwall/commit/5c222b137af11dc8754dea0210a4159c22b3d8fd))
- Preview a note as markdown and tick its tasks there ([`6465f29`](https://github.com/pitwalls/pitwall/commit/6465f29201287615d9f7f1e83aaf7186172a91c0))
- **website:** Show pictures from the extensions docs' images folder ([`c7a4154`](https://github.com/pitwalls/pitwall/commit/c7a41549abcda1164c04fb3627eee4933b87d6bb))
- **core:** Read net hosts, the sql size and toolbar items in manifests ([`e5d2d4a`](https://github.com/pitwalls/pitwall/commit/e5d2d4a6b7660d233ce4ead44f2896485d6057c1))
- Add net, sql, notify, show, toolbar and service to tiles ([`332b331`](https://github.com/pitwalls/pitwall/commit/332b331307553d91f833efddb7352712c26b39fd))
- **app:** Show tiles' toolbar buttons and apply their service requests ([`4be50b2`](https://github.com/pitwalls/pitwall/commit/4be50b26d57ac5cfd0c19937353515b7ade300e7))
- **cli:** Accept the tile services' interfaces in extension check ([`4014bf4`](https://github.com/pitwalls/pitwall/commit/4014bf48c49abf181d9f150c4856819926ac3bb8))
- Answer agents' calls in the tile world and host ([`28b7c83`](https://github.com/pitwalls/pitwall/commit/28b7c839cf51791c3a160657acf906068a0a0a83))
- Declare show tools with #[tools] in the sdk ([`c17d0c2`](https://github.com/pitwalls/pitwall/commit/c17d0c2e041c8899378a71474e302c17295db8e4))
- **core:** Read tile tools from manifests and allow them at launch ([`63d860d`](https://github.com/pitwalls/pitwall/commit/63d860ddadf63d298ff1fbdf7bcdcc1b9e34d398))
- Offer tile tools to agents through the mcp server ([`1e81c6f`](https://github.com/pitwalls/pitwall/commit/1e81c6fcdc3a209366b0ec7ae5d9b67d50f77683))
- Call tile tools as an agent in the harness ([`ab93700`](https://github.com/pitwalls/pitwall/commit/ab9370099e7e431bedfafde494c0dabef59445c6))
- **app:** Open tiles for agents next to their terminal ([`f2ba819`](https://github.com/pitwalls/pitwall/commit/f2ba819451c83ccd3d4dda7238107b35ee10e7fe))
- Let agents draft notes in the notes tile ([`9f4952c`](https://github.com/pitwalls/pitwall/commit/9f4952c8b74e50f35429f192ea9285b3e1cdb0ac))
- Add form, feedback, layout, data and chart components ([`9cb2889`](https://github.com/pitwalls/pitwall/commit/9cb28898a0801733550fdb678a667da2a6f3a4f4))
- **app:** Draw form controls, feedback, layout, data and charts ([`15bea2f`](https://github.com/pitwalls/pitwall/commit/15bea2f0e1f78f4c62694866390f6c77face032b))
- **core:** Read, write and verify signed tile packages ([`1c7ba6e`](https://github.com/pitwalls/pitwall/commit/1c7ba6e2ba793da0975ed0691e50b9025c913e5e))
- **cli:** Pack, sign and install tile packages ([`e973ee3`](https://github.com/pitwalls/pitwall/commit/e973ee30515e53f15eec0cb593efff6568ea33fc))
- **app:** Install tile packages from a file with a trust screen ([`aecf5a5`](https://github.com/pitwalls/pitwall/commit/aecf5a589a3b4e5786cd83ec8787ac1f7bcdcd6d))
- Draw the diagrams agents show with c4__show in the c4 tile ([`dd5b22d`](https://github.com/pitwalls/pitwall/commit/dd5b22dd89599300ba3d2862af1ae8bba01752a2))
- Send a note to an agent from the notes tile ([`88f12c8`](https://github.com/pitwalls/pitwall/commit/88f12c8a4b38f6cf64496020c63dbb09e49b8c74))
- Answer read and act calls in the tile world and host ([`a9add71`](https://github.com/pitwalls/pitwall/commit/a9add71fda280c7f6c143783d3151744b5c67399))
- Declare read and act tools and undo presented items in the sdk ([`88a6f71`](https://github.com/pitwalls/pitwall/commit/88a6f711aaa4e6af9ae4349ec6c3edb951c4e730))
- Call read and act tools with approvals and undo in the harness ([`4b3993a`](https://github.com/pitwalls/pitwall/commit/4b3993a7014fefd33694cc27c95fcf1f48ec9182))
- Route read and act tile tools through mcp with their own hints ([`93c0a2b`](https://github.com/pitwalls/pitwall/commit/93c0a2be104988f205057e8d3fee26411449a741))
- **core:** Check an extension's skill for agents ([`91b7733`](https://github.com/pitwalls/pitwall/commit/91b7733c6e053e070f6d0fca2d997e1c56a59001))
- **app:** Ask the user before agents read or act in tiles ([`3b6dfa1`](https://github.com/pitwalls/pitwall/commit/3b6dfa15e70c8ffc1d9aa14e4fef962c95da6eee))
- **cli:** List, call and run tiles' tools from the shell ([`e6f21d4`](https://github.com/pitwalls/pitwall/commit/e6f21d45ae5d2334a467e9a668225305df65641a))
- **core:** Give agents extensions' skills with their rules ([`7be64c6`](https://github.com/pitwalls/pitwall/commit/7be64c605e3583752a2d35d743e811e64dae2eb2))
- **app:** Answer tiles' approvals in the floating control ([`ae483e8`](https://github.com/pitwalls/pitwall/commit/ae483e884f4a6257291a249bde97bdb303712962))
- **app:** Ask for palette commands' input and give skills to projects ([`a527dce`](https://github.com/pitwalls/pitwall/commit/a527dcefef02fabfb734fc4bc106972917a7cea3))
- Measure text, anchor popovers and mark problem lines for tiles ([`733e3fe`](https://github.com/pitwalls/pitwall/commit/733e3fe3e8f4a76c56949dc62276f5d00e277828))
- Open the c4 box menu under the box and mark bad lines as errors ([`1fd1cf1`](https://github.com/pitwalls/pitwall/commit/1fd1cf12c2bf5ad198ffa6ceb18854235a1d4ce6))
- Send the selected text of a note to an agent ([`e9c4529`](https://github.com/pitwalls/pitwall/commit/e9c45290ff360f8986e69a5b5f9d46ff80a59349))
- Give tiles their project's files with files.read and files.write ([`f2ddb46`](https://github.com/pitwalls/pitwall/commit/f2ddb46d0198da1b24d008cd4afe9e385a7b341f))
- **app:** Tell each view its project and list files in its activity ([`a4deb2f`](https://github.com/pitwalls/pitwall/commit/a4deb2fc7f4726e851fb414d071f668754b1defa))
- Draw the c4 tile's diagrams from the project's docs ([`42eb94b`](https://github.com/pitwalls/pitwall/commit/42eb94b5e4ac34b30c43040323d6fceaf01a2ab1))
- Keep project notes as files in the notes tile ([`94a7a82`](https://github.com/pitwalls/pitwall/commit/94a7a823c4df9e2c2089a2863d4368d38a586d43))
- **app:** Name the project folders files reach on the permission screen ([`11ad812`](https://github.com/pitwalls/pitwall/commit/11ad812d26a6166c14dee7fd76b37407f0d8b338))
- Open a project note in pitwall's editor from the notes tile ([`8155f3a`](https://github.com/pitwalls/pitwall/commit/8155f3afe818df5d56884f6ce19178382511d810))
- **core:** Read the extensions index and its block list ([`28fe203`](https://github.com/pitwalls/pitwall/commit/28fe203b0d1cbc2ff078194ac16224a7162279db))
- Check and build the extensions index with pitwall-index ([`fd0b09f`](https://github.com/pitwalls/pitwall/commit/fd0b09f9e4b431b75dea0670157549e6c1394083))
- **cli:** Publish a signed tile to the extensions index ([`ac7f094`](https://github.com/pitwalls/pitwall/commit/ac7f094d68eab32e374e6ae0842a9d9abca79fd2))
- **core:** Record that an installed package came from the index ([`6a3d1f9`](https://github.com/pitwalls/pitwall/commit/6a3d1f9cafd173f6f5ce3115cf10926188e2be68))
- **app:** A real extensions page and the extensions tile ([`f70bdc8`](https://github.com/pitwalls/pitwall/commit/f70bdc87ed40860c78f740f1a2385f3b6d544faa))
- **core:** Let net reach the host of a url setting ([`ac31e3e`](https://github.com/pitwalls/pitwall/commit/ac31e3eb3576733f0be66e8118c4e09f74d6bd5d))
- Port the agention extension to a tile ([`3aa6d63`](https://github.com/pitwalls/pitwall/commit/3aa6d630e6a272fa14fdb01bbf7b4ad5261bfb1b))
- Tile status, shortcuts and send with take-back ([`766d19f`](https://github.com/pitwalls/pitwall/commit/766d19f2588a2690659625408928c9ea78accddd))
- Agention tile reports status, has a shortcut and take-back ([`92852ea`](https://github.com/pitwalls/pitwall/commit/92852eadbbc23d893811258ee50e6c4945af521b))
- **core:** Extensions' icon files, screenshots and readme images ([`4e674ac`](https://github.com/pitwalls/pitwall/commit/4e674ac6d4e43bcf60540398ff24c89b6149720d))
- **app:** Extensions' own icons, screenshots and readme images ([`a52f66a`](https://github.com/pitwalls/pitwall/commit/a52f66a8bdd9d4374b0b3b9348bf9887cb93724e))
- C4 and notes get their own icons, screenshots and readme images ([`42513a5`](https://github.com/pitwalls/pitwall/commit/42513a59b0e17ab531abb0e681ffae3713de83f8))
- Let a manifest name a setup view its component draws ([`9f54bf1`](https://github.com/pitwalls/pitwall/commit/9f54bf1f39044c80052a51c56246bcb5db92324e))
- **app:** Draw an extension's setup view on its page ([`4312cc5`](https://github.com/pitwalls/pitwall/commit/4312cc54ad4cf71e3a47fd98290469979f1051f6))
- Agents.env sets variables on agents in an extension's projects ([`155f341`](https://github.com/pitwalls/pitwall/commit/155f341dd6f27879a67fef8114ef71ca0fd7314e))
- **core:** Stage hash-pinned program downloads ([`270330b`](https://github.com/pitwalls/pitwall/commit/270330b75ae2920a15140a1e98ab4edfa1a3c9df))
- Keep setup secrets in host-owned fields ([`6911dc5`](https://github.com/pitwalls/pitwall/commit/6911dc505151d788d20d5e6fda23a6010c77949d))
- Let setup views save settings through host-owned fields ([`85fda27`](https://github.com/pitwalls/pitwall/commit/85fda27ace1b82ea6925f856ff1eb5fca9994b3c))
- Open external browser links without keeping their urls ([`fda4fda`](https://github.com/pitwalls/pitwall/commit/fda4fdaad822ba7a84e52906074ffe9979f68d98))
- Gate private browser links behind a separate permission ([`4aec05a`](https://github.com/pitwalls/pitwall/commit/4aec05a8613ac27484fabd127f5e4cb9aae51edb))
- Rebuild the operator inbox from the tile scaffold ([`ea54782`](https://github.com/pitwalls/pitwall/commit/ea5478267f6ced8fb5433032a4b7584ee30505b4))
- Finish the fresh inbox on the keyed settings API ([`708b61e`](https://github.com/pitwalls/pitwall/commit/708b61e995e5fe85640e16ebed94800be437b546))
- Add program patterns and the host request boundary ([`d1a5554`](https://github.com/pitwalls/pitwall/commit/d1a5554bc1330b588356cd5b3b9ec9a21916dd20))
- **app:** Approve and supervise extension programs with live grants ([`09c70da`](https://github.com/pitwalls/pitwall/commit/09c70da1c762d0996f0c6947e38237381a030dce))
- Complete program lifecycle and pinned download workflows ([`5c27541`](https://github.com/pitwalls/pitwall/commit/5c27541837b12be2cd4789062338ec0b493abe49))
- **app:** Pause an extension's tiles after a crash while they start ([`67154c3`](https://github.com/pitwalls/pitwall/commit/67154c3a3e2e7ea4d11b3d7fa1d358b04d5ebb71))
- Add the operator inbox setup view ([`15d3b72`](https://github.com/pitwalls/pitwall/commit/15d3b722245b466678b90b8e38a252a5ec5131fa))
- Open the inbox server with the private browser helper ([`16b04b2`](https://github.com/pitwalls/pitwall/commit/16b04b2d6bded400ad6e058e2b8588915c79ffb4))
- Set up pinned agent plugins through approved commands ([`3b57a15`](https://github.com/pitwalls/pitwall/commit/3b57a1577fd90874913595378fe134e2c140dc92))
- **cli:** Scaffold approved native program extensions ([`13cbf4e`](https://github.com/pitwalls/pitwall/commit/13cbf4e4db71cdd8e1e561dad110d8142d0bcf1a))
- Manage the pinned agention local server ([`1dfa817`](https://github.com/pitwalls/pitwall/commit/1dfa81725100962e626b6c80b0652a1cba45a5a3))
- Prepare agention and seed extension release metadata ([`74ee08b`](https://github.com/pitwalls/pitwall/commit/74ee08b91e006c07315d402404aeb6a58bbf0cae))

### Fixes

- **app:** Keep the float's size when a drag has no room to grow ([`345e197`](https://github.com/pitwalls/pitwall/commit/345e197cd6cc0e34bd7e745fb272364454e2efcc))
- **app:** Report an extension update's early outcome after the click ([`7bfe73b`](https://github.com/pitwalls/pitwall/commit/7bfe73be6aec12d018e1687bb39eec3524f5b1eb))
- **daemon:** Let an extension start agents where pitwall's agents work ([`77de35e`](https://github.com/pitwalls/pitwall/commit/77de35e850bd021aa8aeb99621807a554592734c))
- **app:** Keep an extension's next up header clear of its buttons ([`2fd4eed`](https://github.com/pitwalls/pitwall/commit/2fd4eedb20ed958124a62cfe5ce1513fe6381c1d))
- **core:** Plan a tool's setup steps for each of its accounts ([`d0fa811`](https://github.com/pitwalls/pitwall/commit/d0fa811b8114d4590450e60905cebe24f72441ff))
- **app:** Set extensions up for every account of their tools ([`6eb9059`](https://github.com/pitwalls/pitwall/commit/6eb90594572aeeccf5f2f2b2b846a9f8db96dd11))
- **app:** Keep an extension card's footer buttons inside the card ([`b66fbd2`](https://github.com/pitwalls/pitwall/commit/b66fbd26b35bd8f8014de888680cbd42225bc76a))
- **app:** Build the agent setup tests' helper only where they run ([`513a82d`](https://github.com/pitwalls/pitwall/commit/513a82de553d42e9feb91dbe88e31b4905997e97))
- **app:** Tell agents when a service is stopped for an update ([`451ceee`](https://github.com/pitwalls/pitwall/commit/451ceee950f6223504e546242881786191640f4b))
- **core:** Find worktrees by name from any agent folder ([`0de8681`](https://github.com/pitwalls/pitwall/commit/0de86817728aed10d3bec1aa163a71a51b329111))
- **app:** Root the file viewer exactly where an agent asks ([`1a50e58`](https://github.com/pitwalls/pitwall/commit/1a50e5855ea2226a56d3194fee69ce48b0ce1d47))
- **cli:** Tell agents how to open a worktree in the viewer ([`d2979ad`](https://github.com/pitwalls/pitwall/commit/d2979adff6b7c4846a473249647fbe27843b28e5))
- **core:** Never look into guarded home folders for a worktree name ([`64c6fa2`](https://github.com/pitwalls/pitwall/commit/64c6fa29c41916974728bd90548ed62f9c2ed684))
- **website:** Let the feature slides' animations speak for themselves ([`7f2d397`](https://github.com/pitwalls/pitwall/commit/7f2d3978719bb19c1029e0885a67194297f216d5))
- **core:** Let an extension's update check name the installed tools ([`a3ea334`](https://github.com/pitwalls/pitwall/commit/a3ea334342a5381f269f08d5c5c9ba7f1a49bc68))
- **website:** Keep vitest away from the website's node tests ([`e517554`](https://github.com/pitwalls/pitwall/commit/e5175546ba5848b2c73ef95a92d583a058ac3925))
- **app:** Say what both kinds of extension add in settings ([`bb02f55`](https://github.com/pitwalls/pitwall/commit/bb02f556a2c6604a0bdfb0f1a2b5106567a8aabd))
- **app:** Name a tile once when its title is its extension's name ([`f64dc56`](https://github.com/pitwalls/pitwall/commit/f64dc56a914750f1deb59fe43f84be812630cf81))
- Read linux's add and subtract keys as plus and minus ([`674dbde`](https://github.com/pitwalls/pitwall/commit/674dbde21ac768922140c6f81bc3751bf523ea25))
- **cli:** Accept the agents, badges and asks interfaces in check ([`c65d73b`](https://github.com/pitwalls/pitwall/commit/c65d73b3bb2e574deeb848b5c8fbbd61a618f340))
- **cli:** Accept the agent-tools import in extension check ([`494e93d`](https://github.com/pitwalls/pitwall/commit/494e93d58542540f9863e1b927789bb47e3f6e2c))
- **app:** Keep macos-only screenshot helpers off other platforms' lints ([`a3f3ccb`](https://github.com/pitwalls/pitwall/commit/a3f3ccb605e841db78320fb3e70a0e2ae29ce658))
- **core:** Fetch nothing while no index key is set ([`6a2be47`](https://github.com/pitwalls/pitwall/commit/6a2be4737e5df49f125bda3bc70f19e7bb9b3093))
- **release:** Let the app run tiles under the hardened runtime ([`22be49e`](https://github.com/pitwalls/pitwall/commit/22be49ee5f66dcc17f6d79643ffc3bf3e25d2b6d))
- End what a revoked grant started in a running tile ([`43ccc55`](https://github.com/pitwalls/pitwall/commit/43ccc552f553250186c6073558866fd094e0239d))
- **app:** Send changed grants to running tiles without a restart ([`39ceaa3`](https://github.com/pitwalls/pitwall/commit/39ceaa3092d0a033ee527be4ee3f0c4f938fb57c))
- Clippy on listing media ([`ac8884e`](https://github.com/pitwalls/pitwall/commit/ac8884ebd8c3887d20e75b648bae6259f0fcc000))
- **core:** Protect every agent login from extension variables ([`adacaf6`](https://github.com/pitwalls/pitwall/commit/adacaf6c47609608052498783c2873fbcd92678e))
- Keep agent environment changes out of read-only tool calls ([`fadb0bf`](https://github.com/pitwalls/pitwall/commit/fadb0bf9792f5e3de0390f5dc4e97d24d058b1a9))
- **core:** Reserve github cli authentication variables too ([`cb5286d`](https://github.com/pitwalls/pitwall/commit/cb5286de7fed6ed0a4b34690b450cbec540f6bb3))
- Make secure-field secrets permanently reference-only ([`f825c6b`](https://github.com/pitwalls/pitwall/commit/f825c6b8e1d11207943238fec117e346047888bb))
- Apply secret grant revokes before queued worker updates ([`353f9dc`](https://github.com/pitwalls/pitwall/commit/353f9dcbb308f4ea69600f0ce9e196a947664c8c))
- **app:** Keep host setting edits outside component shortcuts ([`272240b`](https://github.com/pitwalls/pitwall/commit/272240b40abefbd3f4c4f46fdaf59d24a48c0425))
- **app:** Wait for palette tile commands off the test executor ([`1804c81`](https://github.com/pitwalls/pitwall/commit/1804c81220313064b6b09aa699ba7e6e9a2f8491))
- **app:** Mirror setup settings into the persisted ui state ([`32e24d6`](https://github.com/pitwalls/pitwall/commit/32e24d63d4ee9dd470f2c92967eb1dc09c63fb79))
- Keep pending answers safe across refreshes ([`683c77a`](https://github.com/pitwalls/pitwall/commit/683c77ab06ac9b933ac714eca8f20a7d9d9d3753))
- Bound inbox identities and verify retry timing ([`ed01538`](https://github.com/pitwalls/pitwall/commit/ed0153839ae845d0c822beb37640b4c2d127cd47))
- Stop inbox detail requests when signed out ([`b507d24`](https://github.com/pitwalls/pitwall/commit/b507d246b3bf4d2cacc90fccb86c68bdffb9516e))
- Align inbox panes at the top of their frame ([`6358565`](https://github.com/pitwalls/pitwall/commit/6358565093df275c69d9d208bf6c17404081b929))
- Describe granted programs in extension review summaries ([`6ecaf4c`](https://github.com/pitwalls/pitwall/commit/6ecaf4c7a58d14ac2237f54927afdf7080657380))
- Finish cancelled downloads before changing program data ([`7337e9c`](https://github.com/pitwalls/pitwall/commit/7337e9c9abca433c7352a5754eb0cef9edc49832))
- **app:** Withdraw program starts stopped during approval ([`a1236bc`](https://github.com/pitwalls/pitwall/commit/a1236bc1b8de622778f09effbbba56857880cf34))
- Preserve program boundaries across shared sdk integration ([`e9dec51`](https://github.com/pitwalls/pitwall/commit/e9dec510124a5797e49448aaf8915e3300a5d3b1))
- **cli:** Accept program imports when checking tile packages ([`4bbdbd8`](https://github.com/pitwalls/pitwall/commit/4bbdbd818a22f5a7141c2409a22c1643ee39c0df))
- **app:** Maximise the settings and extensions tiles with cmd-enter ([`de9ad7f`](https://github.com/pitwalls/pitwall/commit/de9ad7fc8f1d9afe984f54e6e478b24da445bbc6))
- Load cached tiles under macos's hardened runtime ([`e789e1f`](https://github.com/pitwalls/pitwall/commit/e789e1f61d8359fb8958ff500ba4a14f587e260b))
- **release:** Check in ci that tiles run under the hardened runtime ([`5fb97e8`](https://github.com/pitwalls/pitwall/commit/5fb97e854b35c3e60c48c11edceb60dab11c4fc9))
- **app:** Press the platform's find key in the cmd-enter test ([`12dca6e`](https://github.com/pitwalls/pitwall/commit/12dca6e77dddd2541e7c6acd725dcc05958477dd))
- **app:** Wait for palette tile commands off the test executor ([`47f27ef`](https://github.com/pitwalls/pitwall/commit/47f27efb4aeb523fa09bdae048c8da792b4a9e2b))
- Explain refused setup requests and discard stale hosts ([`d3fa712`](https://github.com/pitwalls/pitwall/commit/d3fa712315f660ec3e4efb5a698f5052e9773e61))
- Capture setup cases on the extensions surface ([`0e839fc`](https://github.com/pitwalls/pitwall/commit/0e839fc998cc44dffda306b985f7f0d5c516fe81))
- Keep setup fields and connection feedback together ([`6c249cc`](https://github.com/pitwalls/pitwall/commit/6c249cc38344a76765cc8ce87166fed1b00d5315))
- Use the documented default server listener in setup ([`243ea21`](https://github.com/pitwalls/pitwall/commit/243ea21e1c501a64ad1eee5e02094902c481c349))
- Keep c4 build fonts out of its package ([`66508f4`](https://github.com/pitwalls/pitwall/commit/66508f41fdebf75aebc8fac221f650b15732ec35))
- Include licenses in seed extension packages ([`7618547`](https://github.com/pitwalls/pitwall/commit/76185470b344ec1f9c9ff54da30860367b43abc9))
- Wait for tile startup before timing harness responses ([`636fa5d`](https://github.com/pitwalls/pitwall/commit/636fa5db8f2082a6aa21656d20eeae51f02be961))
- **app:** Explain preserved extension data during updates ([`bc05cb4`](https://github.com/pitwalls/pitwall/commit/bc05cb40b3d270c5f2f6257c95ac192221370c87))
- **core:** Read the catalog from its Pages deployment ([`a143bfe`](https://github.com/pitwalls/pitwall/commit/a143bfe9d6ada07c9b59be71cd2135dd0bea5292))

### Performance

- **app:** Check a row image's asset once per view ([`066d0e3`](https://github.com/pitwalls/pitwall/commit/066d0e3c08437ffa002c0939ee9aec2d35125b68))

### Refactors

- **app:** Name the view tile's data and tidy two tests for clippy ([`4e59feb`](https://github.com/pitwalls/pitwall/commit/4e59febec49888a70d7a07206ec57a0d104d4258))
- Fetch npm packages through the app's https client ([`e9ec187`](https://github.com/pitwalls/pitwall/commit/e9ec187a26a2bdd2f23335482d873df50f19f71d))
- **core:** Name the output a started service gives ([`e1a9a9a`](https://github.com/pitwalls/pitwall/commit/e1a9a9a3109ef58bc809bd7838b7f4bf04ec4f94))

### Documentation

- Propose a public extension API ([`fa4739e`](https://github.com/pitwalls/pitwall/commit/fa4739e8f9aff163b8d3ce4d0d49620378981af9))
- Specify inbox questions and sizes in the floating control ([`6720d3e`](https://github.com/pitwalls/pitwall/commit/6720d3e40c99680d4fb277c0a30f7665c06deef1))
- Extension author's guide, dev mode and checks ([`0f1b5cf`](https://github.com/pitwalls/pitwall/commit/0f1b5cfc949eb552873db2619fe78dd186d6ba3b))
- Regenerate the settings schema for extension setup digests ([`c04e2dd`](https://github.com/pitwalls/pitwall/commit/c04e2dd199bb78d17216808d9762e91b430c9032))
- Manifest format 2, protocol 2 and extension permissions ([`d194dfd`](https://github.com/pitwalls/pitwall/commit/d194dfd4fecf03489366b2bea8b1e6d024d9f00c))
- Views, commands, badges and notifications for extensions ([`9a49c0b`](https://github.com/pitwalls/pitwall/commit/9a49c0b46c8465f651fd4bd6b5abcb63c51432df))
- Extension actions, panel sections and web views ([`0a1da99`](https://github.com/pitwalls/pitwall/commit/0a1da999eb433c3b730387345de7e75f84516adc))
- Extensions from an npm package ([`8d6bd7c`](https://github.com/pitwalls/pitwall/commit/8d6bd7cb26a1165b7c5ef412dd0e1c39a151c42b))
- The settings tile and agents' show_settings ([`b54fa13`](https://github.com/pitwalls/pitwall/commit/b54fa130f2a1314620382cda51455af6338a387a))
- Setup actions cover every account of a tool ([`9fe2336`](https://github.com/pitwalls/pitwall/commit/9fe2336dad0cf991d3bd75f13c5f5100cc63fb05))
- Describe the service an extension can declare ([`66833b4`](https://github.com/pitwalls/pitwall/commit/66833b45cc1a518cf81663f77aacc6ca7e436811))
- Teach agents to set up an extension ([`eb71345`](https://github.com/pitwalls/pitwall/commit/eb713457f238c1997a93d9969a8c601d207fe5e3))
- Describe updating an extension as one step ([`8c9434c`](https://github.com/pitwalls/pitwall/commit/8c9434c5a024f84a1a555ead23e3cb1ce92c316f))
- Describe how the viewer picks and switches its root ([`661051d`](https://github.com/pitwalls/pitwall/commit/661051db22fdeaf140a4e4d3149c8267b9c41515))
- Describe the floating control's pill and one-card view ([`b8c6ead`](https://github.com/pitwalls/pitwall/commit/b8c6ead5640c60f9376048511fdeb487e99c917c))
- Keep one section on answering from another app ([`a9d4cbf`](https://github.com/pitwalls/pitwall/commit/a9d4cbf839282d67ab5e895cfda062e7d3f949c6))
- Describe device tiles and their sources ([`9d73939`](https://github.com/pitwalls/pitwall/commit/9d7393992c58cb739e3d0f341b7f887062748eff))
- Describe the text editor tile ([`0c562a5`](https://github.com/pitwalls/pitwall/commit/0c562a5404f475d2466d936da818b975ab17a49a))
- Link r/pitwalls from the readme, site footer and new-issue page ([`48daa7d`](https://github.com/pitwalls/pitwall/commit/48daa7de91ffdae7fa9ad521973831fa569b1cc4))
- Describe devices opening beside their agent and show_device ([`42cf917`](https://github.com/pitwalls/pitwall/commit/42cf917f7f47e7575e7fdb18bdc67427ca59980a))
- Start an agent with its task in one command ([`ba477e8`](https://github.com/pitwalls/pitwall/commit/ba477e83672c1f58db49c063cc14e43e396ad7e1))
- Design the tile sdk, agent tools and marketplace ([`a8bc21d`](https://github.com/pitwalls/pitwall/commit/a8bc21d9a74a3e3fd7f1ed5d3d9d263c1e259390))
- Let tile packages bring a managed or wasm service ([`af842dd`](https://github.com/pitwalls/pitwall/commit/af842dd5f7f6a0a8decf50f6b1aecca9ee0b64a8))
- Define the minimum platform services tiles get ([`76892c4`](https://github.com/pitwalls/pitwall/commit/76892c43e9119af3d76e4e8c14fbd1f40a18892e))
- Let tile packages bring an agent skill and commands ([`c070e0f`](https://github.com/pitwalls/pitwall/commit/c070e0f179b7f5ba9a8590eb3fc414ba6c010cc3))
- Add agents' questions and next up to the tile minimum ([`4aa3cc2`](https://github.com/pitwalls/pitwall/commit/4aa3cc2f0ab5d14df7fb3d62612d56ef1b79adee))
- Restore the alternatives heading in the tile sdk spec ([`da4bf81`](https://github.com/pitwalls/pitwall/commit/da4bf8139e3da7451bbfc78734567259c9a5e928))
- Propose one extension model with wasm components ([`7e097a3`](https://github.com/pitwalls/pitwall/commit/7e097a3a4c84a4f4db3f073fa454df87ffb1d33b))
- Let authors build their own extensions on the sdk preview ([`ee7aa9f`](https://github.com/pitwalls/pitwall/commit/ee7aa9f0cc7c751f1c1462eec6f270eddc164adc))
- Add native building blocks and built-in tile ports to the sdk ([`e19a045`](https://github.com/pitwalls/pitwall/commit/e19a045b95e9ec4b103b69c746db33fd6d0ff951))
- Split the tile sdk spec into a folder ([`0e6a817`](https://github.com/pitwalls/pitwall/commit/0e6a817e05beca20ecabfe1a6841d727d40c19c9))
- Plan the website docs for extensions in the tile sdk spec ([`6de0631`](https://github.com/pitwalls/pitwall/commit/6de063106d0effd2716e38e92eb0becf22d931ba))
- Keep the tile sdk phases table from splitting a cell ([`61ca9e9`](https://github.com/pitwalls/pitwall/commit/61ca9e977692fedf2ddf52e913bffe4c7cf284f1))
- Record the owner's decisions in the tile sdk spec ([`4669792`](https://github.com/pitwalls/pitwall/commit/4669792a902915f29d18838b50c2605b8db744ce))
- Add toolbar items to the tile sdk spec ([`a924996`](https://github.com/pitwalls/pitwall/commit/a924996bc3a3978e1df9ec0931cc93a0ebfe6f4a))
- Drop next up and the details panel from the tile sdk spec ([`8a8315d`](https://github.com/pitwalls/pitwall/commit/8a8315d9512d49573ac99f1e1ef647febe4f2b37))
- Keep next up in the tile sdk spec, drop only the panel ([`1b47a62`](https://github.com/pitwalls/pitwall/commit/1b47a62cdf81f5b01e358dc4a3f9a138cdf8deef))
- Describe next up on the agent's tile and drop the details panel ([`ed25083`](https://github.com/pitwalls/pitwall/commit/ed25083818944602cce88575bcb96015556ab80b))
- **website:** Describe next up as a chip on the agent's tile ([`f7e9e08`](https://github.com/pitwalls/pitwall/commit/f7e9e085c89f763319058d8b8708fb51bc1c3b02))
- Add phase 0 gates, early sharing and a security review to tile sdk ([`c98fcb8`](https://github.com/pitwalls/pitwall/commit/c98fcb812adcee1682944fd480d9f77e0f6f5bf5))
- Keep tile sdk tables from splitting cells at pipes ([`772f2ff`](https://github.com/pitwalls/pitwall/commit/772f2ff594dac9f6d614c7e9d67764a165349bca))
- Name the tile sdk cli and crates pitwall extension ([`f5f3792`](https://github.com/pitwalls/pitwall/commit/f5f3792b4c58a0d15ccedcdd139d2d31cd2454c5))
- Add the sdd skill and a progress plan for the tile sdk ([`0b3f4c0`](https://github.com/pitwalls/pitwall/commit/0b3f4c00cbb133a3f58772d58bf259546ee41618))
- Record the owner's go after the tile sdk phase 0 spike ([`b74cfd7`](https://github.com/pitwalls/pitwall/commit/b74cfd74e23687076901108bd4acd3550c870d46))
- Settle wit 0.1 inputs, pointer events and views in the tile sdk ([`e02bda4`](https://github.com/pitwalls/pitwall/commit/e02bda44cc7d8289891978c0ca43fa0e5ad244ec))
- Link the tile sdk plan items to their pull request ([`1623817`](https://github.com/pitwalls/pitwall/commit/1623817a7c9bb4fa16e68faadfc34a62e6c0a600))
- Add the c4 diagram tile spec as the flagship seed tile ([`82381a5`](https://github.com/pitwalls/pitwall/commit/82381a5a320a38785a8511bb0c5a2d7b76d24a6e))
- Let agents show c4 diagrams and open any tile in phase 2 ([`fdfa3f0`](https://github.com/pitwalls/pitwall/commit/fdfa3f014338f0be6cbb0a8a1b2f5d1e8d2bcd61))
- Add the notes tile spec with frd, architecture and plan ([`61224d7`](https://github.com/pitwalls/pitwall/commit/61224d7a011dd1445af840ed48d39f178f2c1451))
- Let agents open notes with a draft note in v1 ([`753edb6`](https://github.com/pitwalls/pitwall/commit/753edb6dc99b28b6b25f842df3a7b46071e37e81))
- Add the c4 tile's mermaid and layout llds ([`6851d16`](https://github.com/pitwalls/pitwall/commit/6851d168e491a6e9f7b2b40d2af76c4ad1d44cbc))
- Record the owner's c4 tile decisions and phase a results ([`dc8bac1`](https://github.com/pitwalls/pitwall/commit/dc8bac1c71589e663c9f4bf39b2473566d0e8d76))
- Tick the c4 tile's phase a items ([`598142b`](https://github.com/pitwalls/pitwall/commit/598142bb752c056863a982ea8e7f23a0b08ef9e9))
- Tick the tile sdk docs pipeline in the plan ([`b08dd07`](https://github.com/pitwalls/pitwall/commit/b08dd079e1e2cb49948c4628243bf0eebbfe7374))
- Tick the tile sdk, harness and authoring cli in the plan ([`02308ea`](https://github.com/pitwalls/pitwall/commit/02308ea5420b58c36e34c11030aec368ce624aaf))
- Tick the tile view and folder install in the tile sdk plan ([`bf2dffd`](https://github.com/pitwalls/pitwall/commit/bf2dffdb3570267128c391be150d9893a7cef127))
- Mark example regions in the tile templates ([`3671f5b`](https://github.com/pitwalls/pitwall/commit/3671f5bd3bcbe4f2aadbfab6663cdde4b580fc03))
- Write the extensions pages for the tile sdk preview ([`ffab485`](https://github.com/pitwalls/pitwall/commit/ffab48509373245de561a7814ace5c3cd0c705bb))
- Tick the tile sdk website docs in the plan ([`fdcbae3`](https://github.com/pitwalls/pitwall/commit/fdcbae38134dcec6ad7f80b3ce1d550cb0a7ffff))
- Describe tiles in the layout, dev reloads and folder install ([`5e09007`](https://github.com/pitwalls/pitwall/commit/5e09007813ea44ca405b63c89c9fceaefea92364))
- Record the notes tile's sdk gaps and tick step 0 ([`d209625`](https://github.com/pitwalls/pitwall/commit/d209625be1dd072aa11c755d9fd5cbe0f943c714))
- Note the tile view polish in the tile sdk plan ([`4b1425c`](https://github.com/pitwalls/pitwall/commit/4b1425c3c0a98380f197ef71cd255905e84a03d1))
- Document reserved keys, blur, icons, batch reads and clocks ([`3adaeed`](https://github.com/pitwalls/pitwall/commit/3adaeed98e9e4d60ab20b37e5c96e44a8924dfc3))
- Tick the notes sdk gaps closed in #121 ([`6a82e36`](https://github.com/pitwalls/pitwall/commit/6a82e362991db7707e793a06cdaaf09b8e89090f))
- Document the tile canvas, drag and native building blocks ([`4a5c3ab`](https://github.com/pitwalls/pitwall/commit/4a5c3ab3ca858417e596ce475cb9d5273a5e16f4))
- Tick the agents' questions group in the tile sdk plan ([`dfc6978`](https://github.com/pitwalls/pitwall/commit/dfc69785758a33588631621adad8e3233e92e990))
- Document the tile components and the 100k-row list numbers ([`ce8989e`](https://github.com/pitwalls/pitwall/commit/ce8989ee847a47bed5e7dd1a8a6102c08c49f105))
- Describe each tile component with dark and light screenshots ([`c8ff8a2`](https://github.com/pitwalls/pitwall/commit/c8ff8a23cd4b60d61e19b9d9df574aab8d3958d1))
- Name the harness's list row type listrow in the skill ([`5d8f912`](https://github.com/pitwalls/pitwall/commit/5d8f9121d4e3e70e9462f238f91eda76f6cb5607))
- Note the components' keyboard and what is left in the ui spec ([`85db303`](https://github.com/pitwalls/pitwall/commit/85db303ff7c7c2a07019483f21df22c623146566))
- Tick the components in the tile sdk plan ([`b1e9435`](https://github.com/pitwalls/pitwall/commit/b1e9435fd3a8b7ba2ebd01860fbaa77830b1e0ef))
- Document net, sql, notify, show, the toolbar and own servers ([`94e087f`](https://github.com/pitwalls/pitwall/commit/94e087fcb40c6952ce1009edfb8c42918cb491ef))
- Tick the tile services in the tile sdk plan ([`7ece798`](https://github.com/pitwalls/pitwall/commit/7ece798e87cc469440a77a1341e28cc1925ce5c6))
- Document agents opening tiles and show tools ([`cea8f41`](https://github.com/pitwalls/pitwall/commit/cea8f4112e33caa8cc411becfecef4f860175cec))
- Tick the agent tile tools in the phase 2 plan ([`24d64a5`](https://github.com/pitwalls/pitwall/commit/24d64a570033e3b7cb106e05402f9c7af907275e))
- Describe each batch 2 tile component with dark and light shots ([`8c7de64`](https://github.com/pitwalls/pitwall/commit/8c7de646328548266abc868abc3b14ce0d0840ad))
- Name the components batch 2 pr in the tile sdk plan ([`bef674e`](https://github.com/pitwalls/pitwall/commit/bef674e1c52ea217d5c4c9e561b37a45fa08dcb4))
- Describe packaging, signing and install from a file ([`5fe874d`](https://github.com/pitwalls/pitwall/commit/5fe874df771ac7c1bdb4eb0ef2fa0d82c7dc029b))
- Name the packages pr in the tile sdk plan ([`52ace9b`](https://github.com/pitwalls/pitwall/commit/52ace9bcf9b283f688bcefd9770e791e3f259509))
- Describe the c4 and notes seed tiles ([`3fbf7f9`](https://github.com/pitwalls/pitwall/commit/3fbf7f961b317f781357b8bfc4e384f993853ad6))
- Name the seed tiles pr in the plans ([`4433c8e`](https://github.com/pitwalls/pitwall/commit/4433c8ed338365e5beaa851cb8e05d378beea1ae))
- Describe reading, acting, undo and commands for tile tools ([`5b05f1d`](https://github.com/pitwalls/pitwall/commit/5b05f1dca8412975e7d3f6988be17d315113f6f7))
- Name the agent tools pr in the tile sdk plan ([`31dd9e2`](https://github.com/pitwalls/pitwall/commit/31dd9e2c47ab02a2b0385eff741e9e6766876b81))
- Describe approval cards, palette forms and tiles' agent skills ([`8ef3b4d`](https://github.com/pitwalls/pitwall/commit/8ef3b4d5972f707c8e027195fca745b112be8889))
- Name the agent tools finish pr in the tile sdk plan ([`4d0d0dd`](https://github.com/pitwalls/pitwall/commit/4d0d0dde9c45353c65c834a8085575d3dc13e33d))
- Describe the seed tiles' sdk gaps and tick them in the plans ([`30470cc`](https://github.com/pitwalls/pitwall/commit/30470cc815de674fea765b9b67d9e737e521bd3c))
- Name the sdk gaps pr in the plans ([`9be44c6`](https://github.com/pitwalls/pitwall/commit/9be44c67668363d774056c5ebd06fd779837825d))
- Add the notes tile's lld for project notes as files ([`64dd8d3`](https://github.com/pitwalls/pitwall/commit/64dd8d3765d324c58592ee64a4fc88bfd18e2645))
- Describe files in projects and tick the seed tiles' plans ([`94d8ff6`](https://github.com/pitwalls/pitwall/commit/94d8ff638401c6e78f53b72253c37f09d8a8753e))
- Name the files pr in the plans ([`96f1224`](https://github.com/pitwalls/pitwall/commit/96f1224e1f52e727ac8bc09604c46e2f1cc53a0a))
- Extensions in settings page, the extensions tile and plan ([`738961b`](https://github.com/pitwalls/pitwall/commit/738961bbb2cc1d9e85fdbf52cdfcb9f3d39e90b9))
- Design self-contained extensions and plan the move ([`95b50a5`](https://github.com/pitwalls/pitwall/commit/95b50a5d48e690bf22d51e28edf338d6b75ef9da))
- Record the owner's yes to agents.env, limited ([`29df9c1`](https://github.com/pitwalls/pitwall/commit/29df9c11926e06138e347448ec2d5cffa72a433e))
- Extensions' listing media, adding images, index media ([`c7b0d42`](https://github.com/pitwalls/pitwall/commit/c7b0d42ca5bbbf60ae42c6a75a899d0fb78dd439))
- Tick listing media in the tile sdk plan ([`24c9ae1`](https://github.com/pitwalls/pitwall/commit/24c9ae18f3d99abcdbf2aceb5bafe467b6616c3d))
- Tick the setup view in the plan ([`c3ac673`](https://github.com/pitwalls/pitwall/commit/c3ac67381451b2f127fcac9acc0c43e7227e8f90))
- Align setup view design with its implementation ([`f0d19cc`](https://github.com/pitwalls/pitwall/commit/f0d19cc015606fd30d4313a6ec28d4f396bf2630))
- Link the agent environment work to its pull request ([`ffcd786`](https://github.com/pitwalls/pitwall/commit/ffcd7861b4fd67fdf9e95175ea68584f889fef14))
- Link the core download installer in the plan ([`913d64b`](https://github.com/pitwalls/pitwall/commit/913d64b55ae4d66a504d5f6de740e27d8eb2bf76))
- Describe durable secret protection and fetcher references ([`98a13dc`](https://github.com/pitwalls/pitwall/commit/98a13dc89d3f9864c38c568dcbff929da6d67fcc))
- Record secure fields and secret references in the plan ([`dd3b6d3`](https://github.com/pitwalls/pitwall/commit/dd3b6d30a9b7c74a9e6914ee4c0aa3b4b2328ab1))
- Record setting field implementation in platform plan ([`3f669bf`](https://github.com/pitwalls/pitwall/commit/3f669bf9cb4daeff87cf3fd902a519824de032f9))
- Record private browser links in the extension plan ([`daeaf88`](https://github.com/pitwalls/pitwall/commit/daeaf884c7d314e1f5e2e7ce748ee2af05989ee7))
- Record the fresh inbox scaffold command ([`9eb1be7`](https://github.com/pitwalls/pitwall/commit/9eb1be799e997e492e4306555c9350b047cf411d))
- Define event-driven agent nudges ([`e4f3fef`](https://github.com/pitwalls/pitwall/commit/e4f3fefe54d7c0cee264d5ece22d35b0db722acb))
- Record programs and download verification in the plan ([`29e6d04`](https://github.com/pitwalls/pitwall/commit/29e6d04edf8a8f4a28a271068fbcca40abb0aceb))
- Record primary-source orca plugin research ([`e7da44e`](https://github.com/pitwalls/pitwall/commit/e7da44ed1f6b6c45ad1421ddd244ea70436513b3))
- Explain paused tiles and the tile signing guards ([`14ca77d`](https://github.com/pitwalls/pitwall/commit/14ca77dda551863b6a32ed6f42d657b354ea5767))
- Describe the implemented plugin setup scope ([`1e53a92`](https://github.com/pitwalls/pitwall/commit/1e53a92e77732f36c923fa24739533eaaeecdd83))
- Track program starter and follow-up verification ([`edab83f`](https://github.com/pitwalls/pitwall/commit/edab83fcc6ee286ab2272faea23a1dd71535b1f1))
- Explain local server setup and first sign-in ([`5c0496e`](https://github.com/pitwalls/pitwall/commit/5c0496e89f16e6c4f9210fe48a91fb49a1c3d44f))

### Tests

- **app:** Expect the float's corner shift on macOS only ([`41b0a04`](https://github.com/pitwalls/pitwall/commit/41b0a041dd9a394ea0a706a5e42b3b2e08be470f))
- **core:** Keep the permissions review test free of key order ([`fb5bd2d`](https://github.com/pitwalls/pitwall/commit/fb5bd2d2a066f035a5023034e450aa57cffdbc66))
- **core:** Expect show_settings among the pre-approved tools ([`d7823b7`](https://github.com/pitwalls/pitwall/commit/d7823b7ae5081c444f73f39fa49c3234c95ce403))
- **app:** Expect the footer's buttons to wrap on a narrow page ([`08e73a3`](https://github.com/pitwalls/pitwall/commit/08e73a3f8d298ad5bb98de711e1a948a67beca29))
- **app:** Load and reload a development folder over the socket ([`7166e5b`](https://github.com/pitwalls/pitwall/commit/7166e5bc81b85a3d87764ff9f6c2aa97fd8e4a85))
- **app:** Screenshot the new intro, a refused folder and tab focus ([`9d2e625`](https://github.com/pitwalls/pitwall/commit/9d2e6251c2d2e28985fe333360b724331d24ecd9))
- Drive components in the harness with a gallery fixture tile ([`2c749af`](https://github.com/pitwalls/pitwall/commit/2c749af96d93f915936c5961c1f5ccf2dafd6a1a))
- Drive net, sql, notify, show and the toolbar in the harness ([`e4db9d8`](https://github.com/pitwalls/pitwall/commit/e4db9d8648e3fe9af1c6d1b7c39bffc1625b665b))
- Pass the data folder to the harness's database path as is ([`3308cbb`](https://github.com/pitwalls/pitwall/commit/3308cbb795e5aad9da35cc3c818fe755daeae76e))
- Rebuild the tile fixtures on the merged wit ([`d81999a`](https://github.com/pitwalls/pitwall/commit/d81999a994d81b7e39b0692eacd9328e7cf04da0))
- **app:** Record and scroll to the agent parts in the tile shots ([`140fed5`](https://github.com/pitwalls/pitwall/commit/140fed59b0a1cdd4fe007c94870daa55697d6fd4))
- **cli:** Check that every import of the world is provided ([`7cac3d8`](https://github.com/pitwalls/pitwall/commit/7cac3d8fc8741052df8c87dda039d9d05db90be8))
- Drive the batch 2 components in the harness on the gallery ([`e180bc9`](https://github.com/pitwalls/pitwall/commit/e180bc9f934363916992fd24d115eb132a6aa3b4))
- **app:** Name the component shots' paths without format ([`8d3b363`](https://github.com/pitwalls/pitwall/commit/8d3b3634ec7e9ebedec9f7b0385bd648c1ea8d96))
- **app:** Call c4__show through the mcp server, headless ([`a2b3b4f`](https://github.com/pitwalls/pitwall/commit/a2b3b4f270d0a2e10f8f49ec1917505b2735f7f0))
- **app:** Give the c4 shots' show call its append and large fields ([`3176150`](https://github.com/pitwalls/pitwall/commit/3176150f6b00260e54d1b7302de7781e923a4bc7))
- Check the c4 tile leaves out a doc over the size limit ([`88d24ff`](https://github.com/pitwalls/pitwall/commit/88d24ff729dd67b4d0f05578e836c7006c1eff0f))
- **app:** Compare the scoped folders without a clone ([`9de051b`](https://github.com/pitwalls/pitwall/commit/9de051b0c6e77561e78cec1adff5171455591f98))
- **cli:** Count files among the interfaces a tile may import ([`fa9d829`](https://github.com/pitwalls/pitwall/commit/fa9d829041d16fbe688109cc3584d221fe9fa9b0))
- **app:** Headless shots of extensions' listing media ([`2b48c29`](https://github.com/pitwalls/pitwall/commit/2b48c29253863cade12e1016426e520199c5fcc3))
- Prove settings writes and fields respect their authority ([`eebc1e7`](https://github.com/pitwalls/pitwall/commit/eebc1e71dd3f3438073267d9635264c7e066e779))
- Refresh schema expectations and component fixtures ([`871ba62`](https://github.com/pitwalls/pitwall/commit/871ba623c8328835187d7bfce285a83fc4459c65))
- Cover operator inbox sends and connection states ([`0ca790e`](https://github.com/pitwalls/pitwall/commit/0ca790e1f69876e26bc058d763b99b292c32f165))
- Keep a fresh shipped inbox fixture for headless app checks ([`16a0396`](https://github.com/pitwalls/pitwall/commit/16a03963bd98b831f95130cd76ec5283a4d0fd90))
- Rebuild shared components with programs and setting fields ([`26bfd62`](https://github.com/pitwalls/pitwall/commit/26bfd6262e1e6716fddacb71955a482b70f506a6))
- Rebuild shipped tiles against the combined program sdk ([`7d39dda`](https://github.com/pitwalls/pitwall/commit/7d39ddae05c2a9f242d50d6f932127a03d134bff))
- Rebuild the current inbox against the program sdk ([`3ec10f3`](https://github.com/pitwalls/pitwall/commit/3ec10f32b962396c1b92dca97b58ce1619549d2d))
- Verify the current inbox component in the app ([`9b80412`](https://github.com/pitwalls/pitwall/commit/9b804126686dcf93b0700864a902a558c2adc317))
- Cover setup credentials and stale authenticated replies ([`5a0d952`](https://github.com/pitwalls/pitwall/commit/5a0d9520dd186b54b532530d49111e7ea8eab664))
- Cover an operator key without the required scopes ([`b55540d`](https://github.com/pitwalls/pitwall/commit/b55540df50b27d4bb88e93898f7beef098d206ae))
- Verify setup reports in the host connection header ([`9e6d05c`](https://github.com/pitwalls/pitwall/commit/9e6d05cf6cb5adf80cbf897ee9a446af47cc0b35))
- **app:** Assert component variables on fake agent launches ([`0aae105`](https://github.com/pitwalls/pitwall/commit/0aae105112c15e78e39c400823ac2651313635aa))
- Verify plugin variables on a headless fake agent launch ([`713f5ec`](https://github.com/pitwalls/pitwall/commit/713f5ec4444452dbc5d77cad1f8b984890313742))
- Match fake program replies by arguments and invocation ([`940185b`](https://github.com/pitwalls/pitwall/commit/940185b74d68122f516d4bee3749e80e9710db8a))
- Capture the combined agention inbox in the app ([`162eb83`](https://github.com/pitwalls/pitwall/commit/162eb83a4ccae2a7103fe13187bb9aaf4870f028))

### CI/Build

- Run the tile host tests on windows ([`bc79495`](https://github.com/pitwalls/pitwall/commit/bc7949524790728934bb839b8bd0a70d3abfec4c))
- Skip the rust jobs when a change only touches docs ([`603c74c`](https://github.com/pitwalls/pitwall/commit/603c74c7ca4184b5bce14aa4137fc487c5186692))
- Run pull request checks only for pull requests into main ([`6dc3c5a`](https://github.com/pitwalls/pitwall/commit/6dc3c5aaa003a79565e176b616b73400e39eab0b))
- Test the c4 tile and check its dependencies ([`c1af3aa`](https://github.com/pitwalls/pitwall/commit/c1af3aa3a081bce07f209d7f2605f99598b183fd))
- Skip the c4 tile job when a change only touches docs ([`cdce11b`](https://github.com/pitwalls/pitwall/commit/cdce11bf2058b5e7bd532376e044d8dbf3282c28))
- Build the tile sdk and test the tile templates on linux ([`e951f66`](https://github.com/pitwalls/pitwall/commit/e951f663e6e521c42f0b1a946842ce452b39dd50))
- Build, test and check the notes tile ([`f336611`](https://github.com/pitwalls/pitwall/commit/f3366117c7f83f4cd56596235e1c6133c321f8d2))
- Quote the tile test filter so the workflow parses ([`5d436d6`](https://github.com/pitwalls/pitwall/commit/5d436d652f49fe3f3d3c6b099d1f53803afa3bc9))
- Rebuild the c4 tile for the tile world's tool export ([`5f9e3b7`](https://github.com/pitwalls/pitwall/commit/5f9e3b77305c9573a2c4ab287a3118ea92f6aa33))
- Build the c4 tile's test dependencies optimised ([`263121e`](https://github.com/pitwalls/pitwall/commit/263121e91562c117140e61b9d1db9db22219c98c))
- Rebuild the fixture tiles for the files interface ([`e9a939c`](https://github.com/pitwalls/pitwall/commit/e9a939cd37547f09f281c0969d74adbd6c23f25e))
- Rebuild bundled tiles for secure fields ([`13c06cc`](https://github.com/pitwalls/pitwall/commit/13c06ccd2b3169a5f013379e3791dbb17e0bf970))
- Verify setup against the private browser interface ([`32755b3`](https://github.com/pitwalls/pitwall/commit/32755b375212ede4fdf678b9ac26899e2c516809))
- Verify the setup component on the combined platform ([`6fe4a1b`](https://github.com/pitwalls/pitwall/commit/6fe4a1b70e02c10e217492ea98c5d7d443713012))
- Record the combined agention server component ([`2a879e9`](https://github.com/pitwalls/pitwall/commit/2a879e9a21068fb5b30ec4c827bf437df0994b8f))

### Chores

- Pin Agention's plugin and server to v0.6.0 ([`a570d33`](https://github.com/pitwalls/pitwall/commit/a570d33100fd31b1f6ad7c86437d85ef3d1f54d8))
- Pin Agention's plugin and server to v0.7.0 ([`ca8fae3`](https://github.com/pitwalls/pitwall/commit/ca8fae3d05cf19386493f453a81a87c80387542f))
- Move links to the pitwalls organization ([`f38db85`](https://github.com/pitwalls/pitwall/commit/f38db85e6e690d3abd8db08bef772c26efffe3d1))
- Lock the sdk's macros crate in the c4 tile ([`4e7be69`](https://github.com/pitwalls/pitwall/commit/4e7be6944e4d2f201b7d55d619af58d1a640c24c))
- Rebuild the fixture tiles with agent tools in the world ([`9c9fc8f`](https://github.com/pitwalls/pitwall/commit/9c9fc8f2c9392a7eb8b20099ad9a6a12a8eae1f9))


## [0.8.0](https://github.com/pitwalls/pitwall/releases/tag/v0.8.0) - 2026-11-22

### Highlights

- Web pages in tiles. "Open web page…" (⌘L / Ctrl+Shift+L) opens a page in a tile of the layout next to your terminals, in the system's own web view: type an address (`example.com`, `localhost:3000`; there's no search), go back and forward, reload, open it in your browser. An agent's Preview of its dev server is such a tile too, right of its terminal, still following what the terminal prints. Web tiles move, resize, go into a window of their own and come back after a restart like files tiles do. Turn it off in Settings → General.
- Agents can show you web pages. Ask an agent to open a page, a local dev server or an empty browser in Pitwall and it opens in a web tile next to its terminal: Pitwall's MCP tool `show_web`, or `pitwall open --web` from a shell. It only shows you the page: the agent gets nothing back from it and can't click or type in it, and it never takes the keyboard or brings Pitwall forward. Turn it off in Settings → Agents (`agents.showWeb`).
- Browser accounts: separate sign-ins for the web pages in Pitwall, such as a work one for the work Teams, Slack and mail and a personal one for yours. Add one in Settings → Accounts or from a project's dialog. Pages the project's agents open are in it, and so is a page you open while one of its agents has the focus; everything else stays in Default, where your current sign-ins are. Each page's bar shows its account and can switch it. Each keeps its own cookies and site data on this computer, and removing one deletes them. Needs macOS 14 or later on a Mac (before that, Default only).
- Profiles. A profile ("Work", "Personal") bundles what a project's agents run with: the account of each tool, the git identity, the browser account and each extension's connection. Make them in Settings → Profiles; a project picks one from its right-click → Profile…, or by dropping it on a profile in the sidebar, which groups projects by profile once you have one. A project can still change a single pick for itself. Changing a pick moves the project's running agents right away, as changing an account did. With no profiles, everything looks and works as before. Also in the CLI (`pitwall profile`).
- Extensions, a first draft. An extension is a folder with a short manifest in the `extensions` folder of Pitwall's data folder; it can run a small adapter process that brings its data in, keep a server address and an API key (in the system's secure store), give agents Pitwall launches a few environment variables, and offer setup buttons that run commands only after you confirm them. Settings → Extensions lists the ones Pitwall ships under Available: Install, turn on (nothing of an extension runs before that), then a numbered setup checklist that ticks as you go and shows a setup action's steps live. Update and Remove are there too.
- An inbox for your agents' questions. An extension's inbox opens as a tile of your layout (⌘I, or "Open … inbox" in the command palette): questions first, each a card you answer with a click or a number key. An agent with an open question gets a badge on its sidebar row, and a new question notifies you as an agent that needs you does. The tile moves like a web tile, into a window of its own and back. Agention is the first extension, with a demo inbox beside it.
- Several connections per extension, such as a work and a personal server. Each has its own settings and secrets, a profile or a project picks one, and the inbox shows all of them or one. What you had set up before becomes the default connection, with the same saved secrets.
- Files, web and inbox tiles are focused and maximised like terminals. A click in one makes it the focused tile, with a border, and gives it the keyboard, so ⌘⏎ (Ctrl+Shift+Enter on Windows and Linux) maximises and restores it with what it had open. ⌘↵ in a text box that sends with it, such as the Next up queue box and review comments, sends instead of maximising.
- Move around a zoomed picture with the mouse: drag an image, an SVG's picture or a PDF's pages, or scroll with two fingers. Pinch on a trackpad or ⌘-scroll (Ctrl+scroll on Windows and Linux) zooms about the pointer; a double click zooms about the point clicked.
- Files windows come back. A file viewer window open when you quit Pitwall opens again at the next start with the same folder, tabs, place and size. Unsaved edits aren't kept (quitting asks about them first).
- Checked by hand on macOS. The Windows and Linux builds pass their tests but have not been run by hand, and Agention was tried against a pre-release build of its server.

### Features

- **website:** Show agents opening files in a files tile ([`f536d24`](https://github.com/pitwalls/pitwall/commit/f536d24c418d6d5f9d6a60a4b36490d9ba4fb671))
- **app:** Drag, pinch and ⌘-scroll images and PDFs in the viewer ([`ed807fb`](https://github.com/pitwalls/pitwall/commit/ed807fbd0298e8fd2958b1de990d8231469a0ae7))
- **app:** Open web pages in tiles; Preview becomes one ([`bd02f20`](https://github.com/pitwalls/pitwall/commit/bd02f20341c3bda4b7da496baaa54469f879a432))
- **website:** Show features as a carousel, with an accounts slide ([`ef6053c`](https://github.com/pitwalls/pitwall/commit/ef6053c2591b347bcb44a373ed053cd1c8ec1076))
- Add the show_web tool and web.open for agents ([`7f7fb14`](https://github.com/pitwalls/pitwall/commit/7f7fb1419ea16fec73d7540b52c3491a81b1c243))
- **app:** Open agents' web pages, and web pages in their own windows ([`71bfb72`](https://github.com/pitwalls/pitwall/commit/71bfb725362d11ce9203a84dedc07ecf972d3a98))
- **app:** Open files windows again after a restart ([`2681a46`](https://github.com/pitwalls/pitwall/commit/2681a46e73070d58e33166494a93c8a16a8e8e45))
- **core:** Browser profiles as accounts of kind web ([`083bf85`](https://github.com/pitwalls/pitwall/commit/083bf8548f3703341b32c01230adcd3c8ae1c0d4))
- **app:** Web pages open in their project's browser profile ([`47e3523`](https://github.com/pitwalls/pitwall/commit/47e352315afa67ae99a63e86d1c94b0bdc6f69ea))
- **app:** Manage browser profiles in Settings and a project's Accounts ([`659153b`](https://github.com/pitwalls/pitwall/commit/659153b8e6cd3d4cf6081a62536b58ef3cecdbd6))
- **core:** Find extensions and check their manifests ([`2222028`](https://github.com/pitwalls/pitwall/commit/22220289e995c9880f1968a1d9ae20d4cb149fa5))
- **app:** Turn extensions on in Settings and show them in the sidebar ([`8ec712e`](https://github.com/pitwalls/pitwall/commit/8ec712e8c509dd590343996400b11477a4825a3f))
- **core:** Spec the extension adapter protocol and richer manifests ([`8c01591`](https://github.com/pitwalls/pitwall/commit/8c015915a74e0078dcffbbbb2cecf587567e307b))
- Add the Agention adapter, its API client and a fake server ([`321019b`](https://github.com/pitwalls/pitwall/commit/321019b9a027a58358dafaa0a248e18e76a01c90))
- **core:** Carry counts, blocking asks and answers in the protocol ([`9899903`](https://github.com/pitwalls/pitwall/commit/989990326a11745cd1a6b382203861af5234ec06))
- **app:** Run extension adapters and keep their secrets ([`337498d`](https://github.com/pitwalls/pitwall/commit/337498d6aa5a8c14a351fa0df5f057e72bdb5e3d))
- **core:** Set extensions' variables on agents Pitwall launches ([`9b6a4fb`](https://github.com/pitwalls/pitwall/commit/9b6a4fba315de9d10ddeb0cf09a2111c63af9ced))
- **app:** Run an extension's setup actions after confirming them ([`dcc2333`](https://github.com/pitwalls/pitwall/commit/dcc2333135a469effd171f164b03ee9d4134690f))
- **app:** Open an extension's inbox as a layout tile ([`187b31c`](https://github.com/pitwalls/pitwall/commit/187b31c26cf5aab17948098f62e6af1bb15b1050))
- **app:** Polish the inbox tile after looking at it ([`6f54ebd`](https://github.com/pitwalls/pitwall/commit/6f54ebd30797032e1fb40a9fade88f44108077cd))
- **app:** Grow the inbox reply box with its text ([`d0fed4d`](https://github.com/pitwalls/pitwall/commit/d0fed4dedcbdf64531651f7485ed9dde96ad7d88))
- **core:** Install, update and remove shipped extensions ([`8f844d3`](https://github.com/pitwalls/pitwall/commit/8f844d34617b63fc0fac5cbe46fd23a64eb5e686))
- **app:** Give extensions a Settings tab with guided setup ([`1335e6b`](https://github.com/pitwalls/pitwall/commit/1335e6b7f4c91ed72283f91516c7faa089be1241))
- **core:** Resolve every pick through profiles and connections ([`d8ec0d9`](https://github.com/pitwalls/pitwall/commit/d8ec0d95cdaf87b363963299842b6862d989187d))
- **app:** Run one extension adapter per connection ([`ebb4f46`](https://github.com/pitwalls/pitwall/commit/ebb4f46ad107f07b29489c3d3cbcc4f365d5db56))
- Call browser profiles browser accounts in tool results ([`0bb1f06`](https://github.com/pitwalls/pitwall/commit/0bb1f06a47d6c6d4eab1b015d0ea1fb6554080f3))
- **cli:** Manage accounts, profiles and project picks ([`741d597`](https://github.com/pitwalls/pitwall/commit/741d597eb8ac59b9c85453aaf7314bf88164728c))
- Say browser account wherever the user reads it ([`c42fca0`](https://github.com/pitwalls/pitwall/commit/c42fca08da713bd3ae03f6a8cf71a5a7fe812756))
- **app:** Set up each extension connection on its card ([`1c44b5f`](https://github.com/pitwalls/pitwall/commit/1c44b5fa7b823eedc62ef712a037e5526646a1a8))
- **app:** Fill profiles in Settings and pick them per project ([`05f7b99`](https://github.com/pitwalls/pitwall/commit/05f7b9938ab54ef00d44c6c6cd0f0448b8018b9a))
- **app:** Show profiles only when there is a choice to bundle ([`aee151f`](https://github.com/pitwalls/pitwall/commit/aee151f847c7a4ba981d0344547e1cd289ef24ae))
- **app:** Filter the inbox by connection and say which is offline ([`e831e48`](https://github.com/pitwalls/pitwall/commit/e831e489ba85aa06d7de332c2e8bdad162814f85))
- **app:** Lead with profiles in Settings and the project dialog ([`4aaedb4`](https://github.com/pitwalls/pitwall/commit/4aaedb4f32cd4bbf24a36591da2ed11ef69fed1c))
- **app:** Group the sidebar by profile once one exists ([`4af6406`](https://github.com/pitwalls/pitwall/commit/4af6406fc2015fdee908677379f9ad18f661d60b))
- **website:** Your agents' workstation, and a web pages slide ([`c1d9b48`](https://github.com/pitwalls/pitwall/commit/c1d9b4831a13cf98f630a3c6689b2e143915368f))
- **website:** Show browser profiles, add web pages to How it works ([`6b2ee1e`](https://github.com/pitwalls/pitwall/commit/6b2ee1ecb63662e77263b4b4a7caecd7c6283519))

### Fixes

- **app:** Pass a typed nil block when web views pause media ([`f2f9156`](https://github.com/pitwalls/pitwall/commit/f2f91567197d9891cb266a2bef625662b70a0b93))
- **app:** The web tile's address field takes the bar's room first ([`fda3e76`](https://github.com/pitwalls/pitwall/commit/fda3e763baf8e050070fbb79b23c6def940ed435))
- **app:** Web tiles identify as Safari on macOS ([`9b77b92`](https://github.com/pitwalls/pitwall/commit/9b77b923d3c23f6012093f23b32dd0be838a44b6))
- Say a moved page is the agent's own, keep bench web windows away ([`cf373eb`](https://github.com/pitwalls/pitwall/commit/cf373eb63285f38566a98d5cfff3ba869796bcf8))
- Mark show_web read-only, as the files tools ([`98e6e77`](https://github.com/pitwalls/pitwall/commit/98e6e772b8ff9ff862e6022dc7cb275e91f69e36))
- Give agents.showWeb and webPages the sensitivity of showFiles ([`22fad6f`](https://github.com/pitwalls/pitwall/commit/22fad6f021bf38a1398cf6add358cba8c528745f))
- **app:** Give browser profiles their own WebKit stores on macOS ([`daddb17`](https://github.com/pitwalls/pitwall/commit/daddb17134be4d409ab4ebcbaeb3138ceef0a64f))
- **app:** Draw a space's tiles when there are no agents ([`9058166`](https://github.com/pitwalls/pitwall/commit/9058166107be222f6cbbde1427c818c8047ea934))
- Run only the Agention adapter's test files with npm test ([`9b0e269`](https://github.com/pitwalls/pitwall/commit/9b0e269be2f461462106851ae487a1f0bba05848))
- **app:** Keep typing in the inbox's fields, and move it as a tile ([`49e5d61`](https://github.com/pitwalls/pitwall/commit/49e5d612624ff9ccb51595826a3b1386c9de61a4))
- **app:** Let text fields keep Cmd-Enter over the tile's Maximise ([`fab65c3`](https://github.com/pitwalls/pitwall/commit/fab65c31eac0017f4419e9bd8de5d56a30e193dd))
- **app:** Focus and maximise files and web tiles like terminals ([`e55fc70`](https://github.com/pitwalls/pitwall/commit/e55fc70f01f34ebd53422699e46ead8dc341b456))
- **app:** Keep the project dialog within the window ([`be27f95`](https://github.com/pitwalls/pitwall/commit/be27f95138a77b81c7be1f0fda90c1fbaef3da54))

### Refactors

- **app:** Drop the extensions' sidebar sections ([`033f262`](https://github.com/pitwalls/pitwall/commit/033f26245caa0cd72eb6949065307f81b9630a6f))

### Documentation

- **website:** Explain files agents show you in How it works ([`9b05013`](https://github.com/pitwalls/pitwall/commit/9b050136144b3c8a76cc4ad366ad4abdaff91241))
- Describe moving and zooming pictures in the viewer ([`6d164e6`](https://github.com/pitwalls/pitwall/commit/6d164e6e880857e12b314250ad5f53bd58259b08))
- Spec web tiles and the Preview as a tile ([`f702c75`](https://github.com/pitwalls/pitwall/commit/f702c757b9a9a180c5740c6dd156a1afca61f697))
- Spec agents' web pages and pages in windows ([`680bf16`](https://github.com/pitwalls/pitwall/commit/680bf16afdcc73fa41fd551801cdb6113ba62462))
- Spec browser profiles ([`4cd6d2a`](https://github.com/pitwalls/pitwall/commit/4cd6d2abb6d54ecaa35afc41ec04abd202fd8596))
- Say where each page's store is on macOS ([`dae32f4`](https://github.com/pitwalls/pitwall/commit/dae32f4c454d533abbf0b65ee718569afc80238c))
- Spec extensions as a draft with panels left open ([`f20edd0`](https://github.com/pitwalls/pitwall/commit/f20edd0bd8a6d01da2943f2a0f790a87949aa3bc))
- Say when an extension's code runs in the changelog ([`fd4243d`](https://github.com/pitwalls/pitwall/commit/fd4243d73ad21188eb5a24027c0ea206702f8f4f))
- Describe installing extensions and the Extensions tab ([`5575e98`](https://github.com/pitwalls/pitwall/commit/5575e98a66d765f6d421d06dbb14c9223028f5af))
- Say how the inbox moves, takes keys and maximises ([`520e887`](https://github.com/pitwalls/pitwall/commit/520e887b1eedf99646c40bff19e51196898dc581))
- Say that files and web tiles focus and maximise like terminals ([`b28556d`](https://github.com/pitwalls/pitwall/commit/b28556d525f0f248de0d0dbb473ae0811603b7ce))
- Describe extension connections and profiles ([`29d7f73`](https://github.com/pitwalls/pitwall/commit/29d7f7355546f6d16dc7fceb96fe1e13c97b526d))
- Say your agents' workstation in the README tagline ([`7c3bcc4`](https://github.com/pitwalls/pitwall/commit/7c3bcc4a3d04b15d63bda73174dd1f800e666074))
- **website:** Say browser accounts, and what a profile bundles ([`11b4c01`](https://github.com/pitwalls/pitwall/commit/11b4c011cd28041d4a622b04651076d2efc5b6d7))
- Highlights for 0.8.0 ([`fe24577`](https://github.com/pitwalls/pitwall/commit/fe245772fcbb23164f93ed214119a8df3991ad27))

### Tests

- **app:** A browser profile is no project's sidebar account ([`fa0fa94`](https://github.com/pitwalls/pitwall/commit/fa0fa9432d18074b71ee9db8c4e194c5f4e58aab))
- Cover the Agention adapter's wait loop, model and stdio ([`2955dbb`](https://github.com/pitwalls/pitwall/commit/2955dbbeb1381f9e801fd42de4161c0060d82345))
- Check every extension folder from its own fixtures ([`36692ee`](https://github.com/pitwalls/pitwall/commit/36692ee2d8fd5811f71256fedafcc56bd870aeab))
- Keep extensions' own tests out of the vitest run ([`4c6c00f`](https://github.com/pitwalls/pitwall/commit/4c6c00fa7107f2c44a86f58a9c6f6e4e91542ff0))
- **app:** Press the platform's Maximise and send keys in inbox tests ([`1b61ec5`](https://github.com/pitwalls/pitwall/commit/1b61ec506bd71f6ccdb52548d785197b3d0164a8))

### CI/Build

- Ship the repo's extensions with the app ([`a4a2425`](https://github.com/pitwalls/pitwall/commit/a4a2425e9396ffdbd6a4251109b897c26dc7fffa))


## [0.7.0](https://github.com/pitwalls/pitwall/releases/tag/v0.7.0) - 2026-11-19

### Highlights

- Agents can show you files. Ask an agent Pitwall started to open a file (at a line, which is marked), a folder, a worktree or an image, and it opens in a files tile: a slot of its own in the layout of the window that shows the agent, right of its terminal, or left, above or below it, in place of a terminal, or in a window of its own when you ask for it separately. Neither takes the keyboard or brings Pitwall forward. Turn it off in Settings → Agents.
- Files tiles move like terminals do. Drag one by its bar anywhere in a Pitwall window's layout (beside any tile, along an edge, or onto a terminal to take its place: that terminal keeps running and stays in the sidebar), out into a window, and back. "Move…", "Dock…" and "Open in window" do the same without dragging. Tiles come back after a restart with what they had open, and the window can be pinned above other apps.
- It works with most agents. Claude Code, Codex, Copilot CLI, Qwen Code, Amp and opencode get Pitwall's own MCP server (`show_files`, `show_folder`) at each launch, without a change to your config files. Gemini CLI and Cursor Agent only read their own MCP files, so Settings → Agents offers to add Pitwall's entry there. Aider gets a short rule to run `pitwall open`, which also works from any shell. Agents started before an update pick up the new tools without a restart.
- Files come from where the agent works now: a worktree it entered mid-session or a folder its terminal `cd`-ed to, not only where it started. The tree, branch and git status are that worktree's.
- Edit in the viewer. Change a text file where it is shown and save with ⌘S / Ctrl+S: undo, Tab in the file's own indentation, Replace and Replace All, input methods, line endings kept, atomic save. If the agent changes the file meanwhile, you choose Keep mine, Take theirs or Show difference; nothing is overwritten without asking. Files of agents on this computer only. Turn it off with `agents.editFiles`.
- The viewer shows more. Images (PNG, JPEG, GIF, WebP, SVG) fit the pane, at 100 % or zoomed. An SVG switches between its picture and its source (⌘⇧V / Ctrl+Shift+Alt+V), and the source can be edited. PDFs are drawn by the system's PDF engine with zoom, the current page and Find (⌘F). PDFs are macOS only for now: on Windows and Linux a PDF says so and offers "Open in default app".
- A design pass over the viewer: one bar with the agent, its folder and branch; tabs that scroll and mark unsaved files; a file tree that hides (⌘⇧E / Ctrl+Shift+Alt+E) and resizes by its edge, as does Review's list of changes. The light theme's code colours were redone so every one reads on the background (WCAG AA).
- Resize more with the mouse: the sidebar by its right edge, and the floating "needs you" control's opened cards by their edges and corner. Sizes are kept across restarts, and a double click on an edge goes back to the default.
- Real Liquid Glass for everything that floats, on macOS 26 with the Glass look: menus, dropdowns, the command palette, quick open, dialogs, Settings, toasts, tooltips and the floating control. Flat, older macOS, Windows and Linux look and behave as before.
- Showing files was checked by hand with Claude Code on macOS. The routes for the other agents are tested in code but not yet run against the real CLIs, and the Windows and Linux builds pass their tests but have not been run by hand.

### Features

- **website:** Show answering agents from the floating control ([`22f2490`](https://github.com/pitwalls/pitwall/commit/22f2490dd2cc8c975b2772f3b469c0448de089b7))
- **app:** The floating control is Liquid Glass on macOS 26 ([`96e1612`](https://github.com/pitwalls/pitwall/commit/96e161263bdd7c86a99712ddb7133549b37f9a5a))
- **app:** A host for floating surfaces as glass pop-up windows ([`203b3f1`](https://github.com/pitwalls/pitwall/commit/203b3f13adf81b1d6cf456cd7ba1a44d1c6b3ead))
- **app:** Context menus are Liquid Glass pop-ups on macOS 26 ([`8a4e0d2`](https://github.com/pitwalls/pitwall/commit/8a4e0d276d27581db465d49d3888270ed51057b1))
- **app:** Dropdowns are Liquid Glass pop-ups on macOS 26 ([`da62835`](https://github.com/pitwalls/pitwall/commit/da62835a8d496b33e19a59660282e531d2d8cbc5))
- **app:** The command palette is a Liquid Glass pop-up on macOS 26 ([`17d97a1`](https://github.com/pitwalls/pitwall/commit/17d97a19d1bd5bcaa481c1762070033f9f5da17c))
- **app:** Quick open is a Liquid Glass pop-up on macOS 26 ([`3bfe685`](https://github.com/pitwalls/pitwall/commit/3bfe685c205122e3d80d0996a3de938638d97b12))
- **app:** The task dropdown in Review is a Liquid Glass pop-up ([`f096ad2`](https://github.com/pitwalls/pitwall/commit/f096ad29b35a9906d2359336462533b263a4a35e))
- **app:** The menu of the Preview is a Liquid Glass pop-up ([`6baa702`](https://github.com/pitwalls/pitwall/commit/6baa7029c72c820b487cbdbb0320fa02428c91f4))
- **app:** The code view's menu is a Liquid Glass pop-up ([`511a57d`](https://github.com/pitwalls/pitwall/commit/511a57d59c3e50917da3d492cda661d72e5c9803))
- **app:** Passive glass pop-ups for surfaces that only show ([`ef27a53`](https://github.com/pitwalls/pitwall/commit/ef27a5359b9c90d74c0e4b397db7a7183c56de31))
- **app:** Toasts are Liquid Glass pop-ups on macOS 26 ([`43bb9ec`](https://github.com/pitwalls/pitwall/commit/43bb9ec9f4783d9b71f725ef3607eff414719cc6))
- **app:** The explorer's notice is a Liquid Glass pop-up on macOS 26 ([`682c42d`](https://github.com/pitwalls/pitwall/commit/682c42d4353bd373137abc82c6dede1bb141e105))
- **app:** Tooltips are Liquid Glass pop-ups on macOS 26 ([`3b1ef98`](https://github.com/pitwalls/pitwall/commit/3b1ef988a04deb8bed46f56ff08a6b9c570288f5))
- **app:** The code view's hovers and menu are glass pop-ups ([`a65251a`](https://github.com/pitwalls/pitwall/commit/a65251a28291780efe5ac4c151113b407ffe6899))
- **app:** Glass pop-ups nest, and a dialog is one that stays ([`8a06946`](https://github.com/pitwalls/pitwall/commit/8a0694610960fabf54addb2457c343e5b0db94ad))
- **app:** Dialogs are Liquid Glass pop-ups on macOS 26 ([`44c1608`](https://github.com/pitwalls/pitwall/commit/44c16087a6dc1d0becbaf50ff29055ae8941829c))
- **app:** Review dialogs are Liquid Glass pop-ups on macOS 26 ([`f95f39e`](https://github.com/pitwalls/pitwall/commit/f95f39e61f00bb1fdf73f2cec9174c4b735ad187))
- **app:** Settings and about are Liquid Glass pop-ups on macOS 26 ([`fa6ad79`](https://github.com/pitwalls/pitwall/commit/fa6ad79b7719344055558aa71200ab8d66c7b44f))
- **app:** Resize the floating control with the mouse ([`fad5e6c`](https://github.com/pitwalls/pitwall/commit/fad5e6c7c7397c689595073dabf595b1134fa2cb))
- **core:** Images are an explorer content kind ([`0c3aab1`](https://github.com/pitwalls/pitwall/commit/0c3aab1061a9b28cf7e394fb20365845cd92ef11))
- **core:** Agents get Pitwall's MCP server at launch ([`8b686d1`](https://github.com/pitwalls/pitwall/commit/8b686d1030dbb6be89939873491ee05d650dbdce))
- **cli:** Pitwall open and the pitwall MCP server ([`7eaa64f`](https://github.com/pitwalls/pitwall/commit/7eaa64f5b7bd6d4c4a7135071e9d6d8d2fcfe213))
- **app:** Agents show files in the viewer; images drawn ([`192d11f`](https://github.com/pitwalls/pitwall/commit/192d11faa3aeb508c26d50092599aa938f97f5d0))
- **core:** The explorer reads any folder on this computer ([`a1b304c`](https://github.com/pitwalls/pitwall/commit/a1b304c9f179252eddbfdb1a5cac8fc35c043871))
- **app:** Files beside the agent's terminal, or in a window of its own ([`2cf015c`](https://github.com/pitwalls/pitwall/commit/2cf015c9d12945347549061b68fa48c2f88289c9))
- **core:** More agents get Pitwall's MCP server at launch ([`39705a0`](https://github.com/pitwalls/pitwall/commit/39705a0ee7fba24bdb9b53b08875875fc95bdcfa))
- **core:** Agents without MCP are told to run pitwall-cli open ([`01885b4`](https://github.com/pitwalls/pitwall/commit/01885b438704e762a28bf508556cf69b6624ce8a))
- **app:** Show in Settings how each agent kind shows files ([`066fe0f`](https://github.com/pitwalls/pitwall/commit/066fe0f6b5e146bf402c32d46d61af65e90e0e2d))
- **core:** Save a file edited in the viewer, on this computer only ([`827d4e3`](https://github.com/pitwalls/pitwall/commit/827d4e3bdf5909a1b6e5456d15223de4b36345de))
- **app:** The code view can edit a single file ([`f58574d`](https://github.com/pitwalls/pitwall/commit/f58574d3e80a8db155f22746f804e9bd8d95d7e1))
- **app:** Edit and save files in the file viewer ([`d869c0e`](https://github.com/pitwalls/pitwall/commit/d869c0e4981bf208ab5621b162c3edaf8dd04715))
- **app:** Files open in a window of their own by default ([`ef88206`](https://github.com/pitwalls/pitwall/commit/ef8820613d132384f926150e17438b176fa7dff1))
- **app:** Files take a slot of their own in the layout ([`2ed5caf`](https://github.com/pitwalls/pitwall/commit/2ed5caffde3a97d29e96a5c31e968eba12079c93))
- **app:** Files come from the worktree the agent works in now ([`9dc2b9c`](https://github.com/pitwalls/pitwall/commit/9dc2b9c5b02da5d76cdbf2b11bd537271d0872ab))
- **app:** A kit side column that hides and is resized ([`16d5eca`](https://github.com/pitwalls/pitwall/commit/16d5eca3c2c8cd7a9e476afd4927f881e56f487d))
- **app:** The file tree and Review's list hide and resize ([`5bb8d69`](https://github.com/pitwalls/pitwall/commit/5bb8d698d379351ab2c0c7f06002b07faf8a07d7))
- **app:** The viewer's new look in files tiles and windows ([`fb466f2`](https://github.com/pitwalls/pitwall/commit/fb466f2ebfc40a7a42fca616ecad4de8ec89dc1a))
- **app:** Go to file and search in files in a files window ([`d289dbb`](https://github.com/pitwalls/pitwall/commit/d289dbb18b06cb81226a0b9ad06451c6f97e41d9))
- **app:** Resize the sidebar by dragging its edge ([`2fd086a`](https://github.com/pitwalls/pitwall/commit/2fd086a03a97db05321f59fcd1595b710139c9cb))
- **app:** Files dropped on a terminal take its place ([`bb03502`](https://github.com/pitwalls/pitwall/commit/bb03502200fa806dd80682ecd1d8e06f75e2a78a))
- **core:** Send an SVG's text and read PDFs' bytes for the viewer ([`3142c52`](https://github.com/pitwalls/pitwall/commit/3142c52e23493e176a7ae51e3744dff5d90dfb28))
- **app:** Draw PDF pages and find text with PDFKit on macOS ([`cafb573`](https://github.com/pitwalls/pitwall/commit/cafb573b4a4958174176bc852affef8a4a3b3b69))
- **app:** Show PDFs and an SVG's source in the files viewer ([`935c13b`](https://github.com/pitwalls/pitwall/commit/935c13b934d45d40116000eafa7b85385a362830))

### Fixes

- **website:** The control is for anywhere outside Pitwall ([`22a18af`](https://github.com/pitwalls/pitwall/commit/22a18af48860dd01a753987bd9cd60d28d879e8e))
- **app:** A glass pop-up leaves room for its soft shadow ([`cbe4441`](https://github.com/pitwalls/pitwall/commit/cbe4441bcee54d0b61acf3be10120953c24272b7))
- **app:** A glass pop-up's window stays the main one ([`3441310`](https://github.com/pitwalls/pitwall/commit/3441310f5371658a0aea5e2db472155bc151f49d))
- **core:** Keep --mcp-config's keys in one order ([`eca852c`](https://github.com/pitwalls/pitwall/commit/eca852ca6768b8443aa306a409deb35b1248478f))
- **app:** Agents' MCP server runs a stable copy of the CLI ([`4a4183a`](https://github.com/pitwalls/pitwall/commit/4a4183a874ad9122fd8c8b9de576b346315a1be4))
- **app:** A line given without a column is marked ([`9940200`](https://github.com/pitwalls/pitwall/commit/9940200450e27bf6774ba2fa794eab65e70dc60f))
- **core:** The show-files rule keeps its commands as code ([`63c4062`](https://github.com/pitwalls/pitwall/commit/63c406220be126e4cff5d4ee7020f9011e419c85))
- **cli:** The show tools no longer call the viewer read-only ([`8c684d2`](https://github.com/pitwalls/pitwall/commit/8c684d20ca87903c30050967a468c37aaa335a63))
- **core:** The save test sets permissions through platform ([`fe2fb73`](https://github.com/pitwalls/pitwall/commit/fe2fb737b345ecfb4f37d8192a73a6535ed95c32))
- **app:** Say where a files tile is from the laid-out tiles ([`a6bab8c`](https://github.com/pitwalls/pitwall/commit/a6bab8c85956f6ddece00cd298c6a093c3b71332))
- **app:** A removed agent's files close, or stay for unsaved edits ([`88044fc`](https://github.com/pitwalls/pitwall/commit/88044fcb813946fbae91635d28867d9c64f2fd21))
- **app:** Light code colours that read on their background ([`bec8409`](https://github.com/pitwalls/pitwall/commit/bec8409a04aa83371cbc0253b6670f9feb8e5789))
- **app:** Typing reaches fields in glass pop-ups again ([`23e204a`](https://github.com/pitwalls/pitwall/commit/23e204a388fff558bc3f22a96973b51d3ad34896))
- **app:** Ticked boxes show their mark on glass and dark ([`03f47ab`](https://github.com/pitwalls/pitwall/commit/03f47abae6359eceaffc1627904278450bdd7b48))
- **app:** Drag files by their whole bar, not only the grip ([`352d6f4`](https://github.com/pitwalls/pitwall/commit/352d6f41591f03b7713b247421f9811b2e4b43fa))
- **cli:** Agents' tool servers take their tools from the running pitwall ([`9c28e8b`](https://github.com/pitwalls/pitwall/commit/9c28e8bc552cab9980cd35644659901a7bd14b3f))
- **app:** Windows test builds don't use the files window's pin ([`0145cd7`](https://github.com/pitwalls/pitwall/commit/0145cd768046e472409262e27c88c200dcca07a6))

### Documentation

- Roadmap up to 0.6.0 ([`21c279b`](https://github.com/pitwalls/pitwall/commit/21c279b55a727a0073866c3b05decf9ce544e1fb))
- Highlights for glass surfaces ([`e5c9617`](https://github.com/pitwalls/pitwall/commit/e5c9617ef332032f1b2926a2affd112d87a61129))
- Changelog for agents showing files ([`96a74ec`](https://github.com/pitwalls/pitwall/commit/96a74ec80f5cc7dab6f06e62c410e9416af21f21))
- Changelog for files beside the terminal or in a window ([`63369b1`](https://github.com/pitwalls/pitwall/commit/63369b17345ddd48dfe63457a19aeacc0a0dde9b))
- Changelog for more agents showing files ([`91da5cc`](https://github.com/pitwalls/pitwall/commit/91da5ccb8c452ebf2c4f3418257ab8ef68c97c8d))
- Editing in the file viewer ([`b174fed`](https://github.com/pitwalls/pitwall/commit/b174fede68ee97390ad0da9fa458b63e7271dd48))
- Files tiles in the layout and moving them ([`caa3580`](https://github.com/pitwalls/pitwall/commit/caa3580f4cf7f826cec8b0dff0bee5ecc62a1e81))
- The hiding file tree and the viewer's new look in the changelog ([`6a4593c`](https://github.com/pitwalls/pitwall/commit/6a4593c309be3a05a58e341dda4637cedc8f8c26))
- Describe the viewer's PDFs (macOS only) and SVG source ([`8360215`](https://github.com/pitwalls/pitwall/commit/83602153b5934ee5f907d69b7879e28a5ea44970))
- Highlights for 0.7.0 ([`4618eef`](https://github.com/pitwalls/pitwall/commit/4618eef5fb3a4a08cfa6fdcdb4615768a978a4a7))

### Chores

- **app:** Debug commands for an ordinary window ([`c5d08af`](https://github.com/pitwalls/pitwall/commit/c5d08af39acb49fdbe98bdd3abee3b3dc365eae9))
- **app:** Debug commands to drive editing in the file viewer ([`7c88994`](https://github.com/pitwalls/pitwall/commit/7c88994e8fcdf7790adc6787bff496df6fffdf55))
- **app:** Debug verbs to answer approvals and show a files tile's tree ([`372e785`](https://github.com/pitwalls/pitwall/commit/372e7854f80f39823eb997e25348af34a57a3766))
- **app:** Bring in main's sidebar resize and glass fixes ([`da341c1`](https://github.com/pitwalls/pitwall/commit/da341c11c857555ded43e765bb4e2386d1729cf7))


## [0.6.0](https://github.com/pitwalls/pitwall/releases/tag/v0.6.0) - 2026-11-12

### Highlights

- Answer agents without going back to Pitwall. While you're in another app and an agent asks something, a small Pitwall tile floats over your desktop, on every Space and over full-screen apps. Click it and each asking agent gets a card showing the live part of its terminal that holds the prompt, with Accept and Reject for plain yes/no prompts, Accept all when several ask, and Open for anything else.
- Or answer with the keyboard: once the cards are open, arrows, Enter, Esc and text go to the first card's agent as they would in its pane (click another card's terminal to type there), and Pitwall still doesn't come forward. The wheel scrolls its screen.
- Nothing is typed blind: Pitwall reads the agent's screen again before it sends a key, and sends nothing if the prompt is no longer the one you saw.
- The tile can be dragged anywhere and stays there. Settings → General → "Show a floating control when an agent needs you" turns it off.
- Accept and Reject keys were checked against Claude Code and Codex; the ones for Gemini, Qwen, Cursor, Copilot, OpenCode, Amp and aider are written from their prompts and not yet checked against the real CLIs. Tested on macOS; Linux and Windows builds have the control but it has not been run there.

### Features

- **detect:** The keys that answer a yes/no prompt ([`b8c9cc9`](https://github.com/pitwalls/pitwall/commit/b8c9cc9293379076c05870352306af9acfb065b7))
- **core:** What a blocked agent asks, and answering it ([`80d81d9`](https://github.com/pitwalls/pitwall/commit/80d81d9e007f0b05cf77133a90867126d71adb61))
- **app:** Answer agents from a floating control ([`079384b`](https://github.com/pitwalls/pitwall/commit/079384ba6f33224ac9c743fe4ab62c977ac3d98d))
- **app:** The opened control has the keyboard right away ([`5a12795`](https://github.com/pitwalls/pitwall/commit/5a127953a00665a3631105ed2fe7e487387a4865))

### Documentation

- Highlights for 0.6.0 ([`41a3114`](https://github.com/pitwalls/pitwall/commit/41a311468911a3687185c5e23fa0a7dbcfc0046c))


## [0.5.2](https://github.com/pitwalls/pitwall/releases/tag/v0.5.2) - 2026-11-10

### Highlights

- Much less CPU with many worktrees: Pitwall checks every worktree for changes about once a minute, and each git it started cost 50–100 ms of kernel time. Programs are now started by their full path, which the OS launches directly (about 30× less kernel time while git runs).
- Review's file list scrolls smoothly with hundreds of changed files: only the rows on screen are built, and scrolling the list no longer redraws the diff.
- Settings scrolls smoothly too, and the main screen is no longer redrawn behind Settings, About or the palette while they are open.

### Fixes

- **app:** Don't rediscover peers on every redraw after a failure ([`78778b0`](https://github.com/pitwalls/pitwall/commit/78778b0a06a983a4fc81325f53294a4b9d1ce477))
- **gpui:** A cached view replays only the frame before ([`b39f65c`](https://github.com/pitwalls/pitwall/commit/b39f65c039bdd15b31f28b88d3e0f15a5310aef0))

### Performance

- **app:** Let a cached view keep the caches inside it ([`288583e`](https://github.com/pitwalls/pitwall/commit/288583ed6d6b4d717cfaaf3a341fc4576066adef))
- **app:** Replay the main screen under an overlay ([`b0d0791`](https://github.com/pitwalls/pitwall/commit/b0d07913e493ab5bc34e7877435a20eaee124922))
- **app:** Build only the settings parts on screen when scrolling ([`5dc0d54`](https://github.com/pitwalls/pitwall/commit/5dc0d54d38302bf42f4d1a92143419bc3a389619))
- **core:** Start programs by their full path ([`22814dc`](https://github.com/pitwalls/pitwall/commit/22814dc2e493ced2676d1a6aa2d65c36602426ea))
- **app:** Draw only the review list's rows on screen ([`4d3219c`](https://github.com/pitwalls/pitwall/commit/4d3219c13238b4f430ccec9c93fa63aab05912e0))

### Documentation

- Highlights for 0.5.2 ([`6479c60`](https://github.com/pitwalls/pitwall/commit/6479c60306257651c400c902b9a63c6a16686133))


## [0.5.1](https://github.com/pitwalls/pitwall/releases/tag/v0.5.1) - 2026-11-10

### Highlights

- Smoother scrolling on macOS 26: Pitwall now runs on Zed's current GPUI, which paces frames with the display (`CAMetalDisplayLink`) instead of waiting up to a frame and a half for each drawable.
- The sidebar draws only the rows on screen, so scrolling a long list of agents and worktrees no longer rebuilds every row on each frame (about 3× less work per frame).

### Fixes

- **app:** The windows preview's key names and window proc on new gpui ([`219cc36`](https://github.com/pitwalls/pitwall/commit/219cc3693afeedd92c0fb9f199e214bca73504c6))
- **app:** New clippy lints in the windows and linux code ([`ee0f42a`](https://github.com/pitwalls/pitwall/commit/ee0f42a50721554768b8c549ceb3d1a292044131))

### Performance

- **app:** Derive worktrees by agent when the list changes ([`f6dea2c`](https://github.com/pitwalls/pitwall/commit/f6dea2c7a58e61c61a7cfa09cef80b82a9b670a1))
- **app:** Draw only the sidebar rows on screen ([`05663ae`](https://github.com/pitwalls/pitwall/commit/05663aeef592b246738228de3a11b0d609e417ae))

### Refactors

- **app:** Port the app and terminal view to the new gpui ([`d08f7d7`](https://github.com/pitwalls/pitwall/commit/d08f7d7a76c20ca6abfad3e58da0210b8376abec))

### Documentation

- Gpui vendored from zed, its licences and patches ([`de28d38`](https://github.com/pitwalls/pitwall/commit/de28d385955fb3bc113fbe6b0b1e615f253da04f))
- Highlights for 0.5.1 ([`d702236`](https://github.com/pitwalls/pitwall/commit/d7022367feff40afd20cc0ebe8361e2dc3e51dbf))

### Chores

- **deps:** Rust 1.98.1 ([`f7028c7`](https://github.com/pitwalls/pitwall/commit/f7028c719610fc2ccce61472a3cb67b8300ef8b4))
- **gpui:** Vendor gpui from zed's repository ([`73b451d`](https://github.com/pitwalls/pitwall/commit/73b451dfa425168f68b30ea0d067882ba155acb7))


## [0.5.0](https://github.com/pitwalls/pitwall/releases/tag/v0.5.0) - 2026-11-08

### Highlights

- Settings → Accounts: every agent login in one place, with its plan's limits and the tokens it used, read from each tool's own logs (Claude Code, Codex), next to your git identities. Gemini CLI and Copilot CLI can have more than one account too.
- Agents can tell Pitwall which worktrees they work in: `pitwall agent track <path>` (and `untrack`, `tracked`). Inside an agent Pitwall started, `$PITWALL_AGENT_ID` names it, so any agent that can run a command can say so, and its word beats Pitwall's guesses.
- Worktrees belong to the agent that worked there recently, by its hooks (this week's work outweighs last month's), not by where the folder lives. The sidebar and Review fold old, empty and deleted worktrees the same way, newest first, and offer `git worktree prune` for deleted ones.
- Review shows only the agent's own work: a branch that merged `develop` in no longer lists all of develop's history, merged-in branches are named by their merge, and Review says when other agents share the folder.
- Smoother sidebar scrolling: with the Flat look the window is drawn opaque, so macOS no longer blends the whole window on every frame; under Liquid Glass, scrolling the sidebar redraws only the sidebar.

### Features

- **core:** Read each account's usage from its tool's logs ([`9cb8c8a`](https://github.com/pitwalls/pitwall/commit/9cb8c8a4693d75813ee97f234d8de9058e433e3c))
- **core:** Accounts for gemini cli and copilot cli ([`272ebcc`](https://github.com/pitwalls/pitwall/commit/272ebcc98bee2eb2a57b9df48907d2304e3a5930))
- **app:** A settings page for accounts, with their usage ([`058bc35`](https://github.com/pitwalls/pitwall/commit/058bc354c0883bef0e60881e4dca13bce15509d0))
- **app:** Review folds away worktrees without changes ([`3f798a0`](https://github.com/pitwalls/pitwall/commit/3f798a046e7eabd9d7eec666c35f96254e8c572b))
- **core:** Recent work decides a worktree's owner, and when it was used ([`92053b2`](https://github.com/pitwalls/pitwall/commit/92053b2738cdd49246adc60f3d4b5b221f67acd9))
- **app:** Fold old, empty and deleted worktrees the same everywhere ([`c994281`](https://github.com/pitwalls/pitwall/commit/c9942810701ef68782a17e112968c8cfd440523d))
- **core:** Let agents say which worktrees they work in ([`0d5be22`](https://github.com/pitwalls/pitwall/commit/0d5be225679b3851701cae418d78543d609315d2))

### Fixes

- **core:** A worktree is the agent's that worked there, by its hooks ([`50c1a87`](https://github.com/pitwalls/pitwall/commit/50c1a87e88dca21fa45e856f87838d2160b1df50))
- **core:** Review leaves out history merged in from other branches ([`97b0596`](https://github.com/pitwalls/pitwall/commit/97b0596b96e9d4e206597c31a18f88fb0abef639))
- **core:** Name merged-in branches by their merge, not the agent's own ([`2b591f3`](https://github.com/pitwalls/pitwall/commit/2b591f32751105e494bb297adb2c9d8abf381d77))

### Performance

- **app:** Keep the cached parts under liquid glass ([`9954cc2`](https://github.com/pitwalls/pitwall/commit/9954cc28fd7364911a066b6e8b7e7e40e4be639f))
- **gpui:** An opaque window draws to an opaque layer ([`d21f8c0`](https://github.com/pitwalls/pitwall/commit/d21f8c0fdff7929f17c313aacf0fbd50953173c3))

### Refactors

- **app:** Drop an unused worktree row selector ([`d336b1d`](https://github.com/pitwalls/pitwall/commit/d336b1dec1d2a0d61b728d4726d8d6fb9efb1f0f))
- **core:** Drop worktree_dirs, where a worktree lives never decides ([`257d1db`](https://github.com/pitwalls/pitwall/commit/257d1db43996806136c51290d81df8ea2ac835a0))

### Documentation

- Settings → accounts, usage, gemini and copilot logins ([`0a395b8`](https://github.com/pitwalls/pitwall/commit/0a395b8dfbc945375bd8a2368493ba796d702a7f))
- Highlights for 0.5.0 ([`7550201`](https://github.com/pitwalls/pitwall/commit/7550201950c2599ea5c3cbd9042c06985b374c50))


## [0.4.0](https://github.com/pitwalls/pitwall/releases/tag/v0.4.0) - 2026-10-31

### Highlights

- Watch another machine's agent live: open one of your other Mac's agents and its terminal streams in, colours, scrollback and all, following the theme and your tile font. View only: nothing you type reaches it. Works for every agent kind (Claude Code, Codex, any terminal), since it is the terminal itself that streams. Both Macs need this version.
- The sidebar groups by machine, then account and project, then agent, once agents run on more than one machine. Each machine has a badge with how it is doing (this Mac, an agw machine, or another Mac: connected, offline · last seen…, view only), needs-you and agent counts, and folds. Another Mac's agents sit under its own accounts, by their names, with an eye on each row. The icon rail on narrow windows groups the same way. With only this Mac, the sidebar looks as before.
- Settings → Peers lists all your machines in one place, this Mac included, with Pair, Pair again and Unpair, and a Refresh button to look again.
- Fixed: Pitwall opened from the Dock couldn't reach the Tailscale CLI ("Not listening"), so it never found your other machines.

### Features

- **app:** One list of your machines in settings, with refresh ([`768437f`](https://github.com/pitwalls/pitwall/commit/768437f01e6d8117e31f64c2b09967875989b7ca))
- **core:** Name each agent's account for other machines ([`d4917a4`](https://github.com/pitwalls/pitwall/commit/d4917a416343575557e760858d97361bc654b8ec))
- **app:** Group the sidebar by machine, then account and project ([`f55732e`](https://github.com/pitwalls/pitwall/commit/f55732e9d0421f7e5d9bbde67114f9a79cc6c3c0))
- **core:** Watch a terminal's output without nudging it ([`64ea5e2`](https://github.com/pitwalls/pitwall/commit/64ea5e2f3140fabdde20f2c3d74748a6439a854b))
- **core:** Stream a peer agent's terminal view-only over the tailnet ([`c00e49e`](https://github.com/pitwalls/pitwall/commit/c00e49ec5994dca04f2d00861f3a425133b7095b))
- **gpui:** A view-only mirror mode for terminals ([`f434ee4`](https://github.com/pitwalls/pitwall/commit/f434ee4895c3678df08c4af3443599b998847142))
- **app:** Show another machine's agent's terminal live, view-only ([`d1bd31f`](https://github.com/pitwalls/pitwall/commit/d1bd31fccc1769aedc889303032f01cbc117c8c6))
- **app:** A peer's terminal follows the theme and the tile font ([`df2bcc7`](https://github.com/pitwalls/pitwall/commit/df2bcc7f1166446f5c45275ab689e736385f8e8b))
- **app:** Machine badges, account initials and view-only marks ([`7e85a22`](https://github.com/pitwalls/pitwall/commit/7e85a2222d5811fbd24060f9964626ad741f99c7))

### Fixes

- **core:** Reach the tailscale cli from an app opened from the dock ([`71532bc`](https://github.com/pitwalls/pitwall/commit/71532bc6c55e3e559c53449d99a551ca1adcd1f4))
- **core:** Stop a peer connection's writers as soon as it ends ([`9a18c31`](https://github.com/pitwalls/pitwall/commit/9a18c31c6f9b073a58868782fd63c1e5a7a3a4df))

### Documentation

- The sidebar groups by machine, then account and project ([`4c982bd`](https://github.com/pitwalls/pitwall/commit/4c982bd9446f66887fdbfab225c60df5d6ab49ee))
- Live peer terminals, view only ([`a0b1160`](https://github.com/pitwalls/pitwall/commit/a0b116081bc8a71de083302a075e53aada92591d))
- Machine badges, account initials and the rail by machine ([`b5102fa`](https://github.com/pitwalls/pitwall/commit/b5102faf1cac252268a23303220d532ec17ae4bb))
- Highlights for 0.4.0 ([`d1e9aa5`](https://github.com/pitwalls/pitwall/commit/d1e9aa599dcd586c42d20d2723e816d4f6d37ca3))


## [0.3.0](https://github.com/pitwalls/pitwall/releases/tag/v0.3.0) - 2026-10-30

### Highlights

- Run Claude Code and Codex on more than one login (say work and personal): add accounts in Settings → Agents → Accounts, which shows who each is logged in as. Pick one in New agent, set one per project from its right-click → Accounts…, or move a running agent to another account: its conversation comes along and it resumes there. Settings → General → Group agents by → Account groups the sidebar by account.
- Git identities per project: the name and email on commits, a GitHub login (gh, also used for HTTPS pushes), Azure DevOps too, and an optional SSH key, set up in Settings → Agents → Accounts and picked in a project's Accounts…. Assigning one restarts the project's agents one at a time so they take it; busy ones wait until they finish.
- Arrange the sidebar by dragging: accounts, projects, and agents within a project keep the order you give them, and ⌘1–9 follow it. An agent that needs you turns amber where it is instead of jumping to the top. Grouped by account, drop an agent or a project on another account to move it there: its agents restart on that login at once, conversations included.
- See your other machines' agents: with Tailscale, Pitwall finds your own other computers running Pitwall and offers to show their agents in the sidebar under the machine's name, with live status and needs-you notifications. Read-only, and the other machine has to allow it first: Settings → Peers, or `pitwall peers`.
- Preview a dev server beside its terminal: when an agent prints a local address, Preview in the pane header opens the page next to the terminal (on macOS, Windows and Linux), following the server as it restarts or changes port. Markdown files show as formatted text in Review and the file viewer.
- The Changes list shows staged and unstaged changes apart, like VS Code's.
- Review compares an agent's branch with the branch it was created from (read from git's own records), not with a local `main` that may be months old: a branch made from `develop` shows only its own work. Of a branch and its `origin/` copy, the one that has moved on further is used; with no record, the main branch. The header says "Compared with <branch>", and its menu chooses another local or origin branch (remembered for that repository and branch) or Automatic. `pitwall review changes --base <branch>` does the same once.
- See what rules each agent gets: Settings → Rules & skills → Project defaults → Agents shows a project's default set, each agent's own set, the rules they add up to for that agent's kind, its files, and whether they are applied. `pitwall rules show <project>` (or `--agent <agent>`) prints the same.
- Gemini CLI and Aider get rules too, though rulesync has no target for them: Pitwall writes the rules into `GEMINI.md` (or a file of its own when the project has one) and `.aider.pitwall-rules.md` (passed with `--read`), kept out of git like the other generated files.
- The Race Engineer (and scripts) can manage rules from the CLI: `pitwall rules set create|add|remove|rename|delete` and `pitwall rules import project|file|git`. Deleting a set and importing a file or a repository ask you first.
- Skills come first: the library holds rulesync skills (`~/.pitwall/rules/skills/<name>/`) next to rules, and Settings (now Rules & skills) lists them first, with a New skill form. Assign skills to a project like rules (copied into `.rulesync/skills/`, with updates and diffs per file); a project with only skills keeps its own CLAUDE.md / AGENTS.md, as Pitwall then generates skills only. Agents can have personal skills too, kept out of git. `pitwall rules skill new` and `pitwall rules new` write new ones (replacing one asks), and importing a project, or a git repository with only `.claude/skills`, also brings in those skills. In New agent, the sets are grouped into rule sets and skills.
- Rules now end up in the project: assign a set or single rules from the library and Pitwall copies them into `.rulesync/rules/` (recording where each came from in `.rulesync/.pitwall.json`) and generates CLAUDE.md, AGENTS.md… for you to commit. Library updates are opt-in, with a diff; rules changed in the project are never overwritten, and conflicts need your choice. A hand-written CLAUDE.md is imported into `.rulesync/` first, and the old project default set can be moved into the project. Settings → Rules & skills → a project's Details, or `pitwall rules project …`.
- Agents take their name from their conversation: Claude Code's own title (yours from `/rename`, else the one it generates) or Codex's thread name, else the first prompt, read from the agent's own session files when a prompt is sent or a turn ends. A name you give (in New agent, or by renaming) is kept; right-click → Use session title, or `pitwall agent rename <agent> --auto`, follows the title again. Agents named before keep their names.
- Rename an agent in the app: right-click it in the sidebar → Rename…, or double-click its row. Enter saves, Esc cancels, and a bad name says why in place. Only the name changes: its worktree, branch and conversation stay (`pitwall agent rename <agent> <name>` does the same).
- After rules change, Settings → Rules & skills offers "Re-apply & restart all" for every affected agent, next to each pane's own button; `pitwall rules apply --stale [--project <p>] [--restart]` does the same from a terminal.

### Features

- **app:** Drop a space tab onto another window to move it there ([`42167b9`](https://github.com/pitwalls/pitwall/commit/42167b983812b4b69079add72bce1bf994c18778))
- **app:** File links outside the agent's folder open in the viewer ([`03187bf`](https://github.com/pitwalls/pitwall/commit/03187bf08b1d1a3e3cb5e1afbe99544dd97d00f2))
- **core:** Changes in repositories inside the agent's folder ([`0b8734b`](https://github.com/pitwalls/pitwall/commit/0b8734b2ffa6d9a03b08c618c749dab2c0ab93cc))
- **app:** A searchable project picker in New agent, More options, ⌘↵ ([`766a0f8`](https://github.com/pitwalls/pitwall/commit/766a0f84e677ec313065d5f324de1fa4517aa305))
- **core:** Repositories linked into the agent's folder count too ([`7b8edb2`](https://github.com/pitwalls/pitwall/commit/7b8edb2222d665f682fb400cc017bb88e9ac8cf1))
- **app:** Accounts for agents; staged and unstaged changes ([`e11c903`](https://github.com/pitwalls/pitwall/commit/e11c903bfb815d3226185135d2ad1f92cc923ffe))
- **app:** Group the sidebar by account; projects move their agents ([`5427b8f`](https://github.com/pitwalls/pitwall/commit/5427b8ffd7a2d7c30ff369bb3d00bb9df7117761))
- **ui:** The web demo shows accounts, staged changes and the new dialog ([`8b666c2`](https://github.com/pitwalls/pitwall/commit/8b666c2a1d4155b2f4b169c6315e21df7e4307b9))
- **ui:** Show agent logos next to each agent kind ([`68964f5`](https://github.com/pitwalls/pitwall/commit/68964f520aa301bc6e6b2731071a7bb43b22a28f))
- **core:** Keep agent tools up to date from pitwall, one at a time ([`f0e3c9f`](https://github.com/pitwalls/pitwall/commit/f0e3c9ff10677958b47f2fe296cd0a04e23ee960))
- **core:** Git identities per project for agents and terminals ([`dd5df49`](https://github.com/pitwalls/pitwall/commit/dd5df4934bd981afed4fa0f6a499c48c0b35b5c6))
- **app:** Bench opens a settings page or a project's accounts ([`8eaea3d`](https://github.com/pitwalls/pitwall/commit/8eaea3dfa0472d265cebf887910b23ae02384775))
- **core:** Git identities log in to azure devops too ([`4e5ee4f`](https://github.com/pitwalls/pitwall/commit/4e5ee4ff3cfc759d7b3dfdad0fd370a516fea504))
- **app:** Assigning a git identity restarts the project's agents ([`dc28cd7`](https://github.com/pitwalls/pitwall/commit/dc28cd70bf748b5328ebb8f07a580764b12d74cd))
- **core:** Show a project's and an agent's effective rules ([`e36a232`](https://github.com/pitwalls/pitwall/commit/e36a232593149b6aee1ab5bdd8cf3a9036ac2767))
- **core:** Rules for Gemini CLI and Aider without rulesync ([`56f74f0`](https://github.com/pitwalls/pitwall/commit/56f74f02cbc755b467714edeeab96e3ded774452))
- **cli:** Manage rule sets and import rules from the CLI ([`33178e5`](https://github.com/pitwalls/pitwall/commit/33178e536f65dd2fd47087780d5a5b9c184724f7))
- **app:** Re-apply and restart every agent whose rules changed ([`8bbdc0a`](https://github.com/pitwalls/pitwall/commit/8bbdc0a57eb1c1e58a05e140b125922afaa64d30))
- **core:** Project rules copied into the repository's .rulesync ([`613f9ac`](https://github.com/pitwalls/pitwall/commit/613f9accebbbbe349edc490ec81b87040a44ed6d))
- **cli:** Project rules on the socket and the command line ([`a80196d`](https://github.com/pitwalls/pitwall/commit/a80196d8e4d03fc4ca39893ed5bc8988730ac3f8))
- **app:** Project rules in Settings → Rules ([`084c036`](https://github.com/pitwalls/pitwall/commit/084c03656578b171d1daf12b624739edeafbeff4))
- **core:** Skills in the library, in projects and for agents ([`eae2f92`](https://github.com/pitwalls/pitwall/commit/eae2f9236c0f43a2e765a9c2f03151c2d480942c))
- **cli:** Skills on the command line ([`9996df8`](https://github.com/pitwalls/pitwall/commit/9996df80bf5e3ce53acd5d5000e46c775a0fcaec))
- **app:** Skills first in Settings → Rules ([`299cece`](https://github.com/pitwalls/pitwall/commit/299cece2ff2fc5c7bf1ec427da429f8c3b5033a2))
- **core:** Import a git repository's bare .claude/skills ([`f69085f`](https://github.com/pitwalls/pitwall/commit/f69085f7f49fe8016da767ea0f7b1b96c3bb70f8))
- **core:** New library entries from text ([`b01ec8c`](https://github.com/pitwalls/pitwall/commit/b01ec8cf154a233dbac33aaa79597707077f3a75))
- **app:** New skills from Settings, grouped sets in New agent ([`2bc21bf`](https://github.com/pitwalls/pitwall/commit/2bc21bf15c86edd23aa15764983a87dd405adbd4))
- **app:** The Settings page is Rules & skills ([`4236fe2`](https://github.com/pitwalls/pitwall/commit/4236fe24eb3e85150c35a0d4686ac0858c12e910))
- **core:** Check an agent's name before renaming it ([`56b9c7e`](https://github.com/pitwalls/pitwall/commit/56b9c7ed74f403402b86938ee53784f485a37210))
- **app:** Rename an agent from the sidebar ([`a82a230`](https://github.com/pitwalls/pitwall/commit/a82a230621437a54aa30782f7019c3d17833c6fd))
- **core:** Read a conversation's title from the agent's own files ([`4af6269`](https://github.com/pitwalls/pitwall/commit/4af6269169ffe48140c0e93a37038b9dd79d373a))
- **core:** Name agents after their conversation's title ([`2889288`](https://github.com/pitwalls/pitwall/commit/288928824930ac88ed4ac1ab89a4d4f4837160b5))
- **daemon:** Let agent.rename follow the session title again ([`6c927e8`](https://github.com/pitwalls/pitwall/commit/6c927e89748dd58bdaad4075fb8518c8069ee3c1))
- **cli:** Add pitwall agent rename --auto ([`902b762`](https://github.com/pitwalls/pitwall/commit/902b762348a39ca2a53043dfddd859dd3d41a367))
- **app:** Use an agent's session title from the sidebar ([`24e03e8`](https://github.com/pitwalls/pitwall/commit/24e03e8ceff2193b0e3402395d0bea0c6aad9f04))
- **app:** Review shows what it compares with and lets you choose ([`2658c61`](https://github.com/pitwalls/pitwall/commit/2658c61bf3735b6f0fc65b081d06f71c97ec5fb7))
- **daemon:** Review.changes says what it compares with ([`9d25278`](https://github.com/pitwalls/pitwall/commit/9d252780140cc9e6ec3ad82e89759659b7eef620))
- **cli:** Review changes --base compares with another branch ([`9c01588`](https://github.com/pitwalls/pitwall/commit/9c01588bd983a10b09fb7f50ca227cc9cf0ac73e))
- **app:** Review lists the focused agent alone ([`d771187`](https://github.com/pitwalls/pitwall/commit/d771187e2a8e63e16a8e7b0565fd8550ec6b7ab8))
- **core:** Agents report local dev-server addresses they print ([`18eda7e`](https://github.com/pitwalls/pitwall/commit/18eda7e1126e0f3f6f4521738629e686de4aa160))
- **app:** Pane header opens an agent's dev server in the browser ([`e2cb1c6`](https://github.com/pitwalls/pitwall/commit/e2cb1c61554abe2a0b9dcc8ab841492f22f7c5a7))
- **daemon:** Send agent events to subscribed socket clients ([`06f49a4`](https://github.com/pitwalls/pitwall/commit/06f49a48ae64d9e58da951ede0c558128cafe422))
- **cli:** Follow agents with pitwall events ([`b111e55`](https://github.com/pitwalls/pitwall/commit/b111e5506ec912e7989dd733f73115f64add3a14))
- **app:** Send the engine's events over the cli socket ([`04af321`](https://github.com/pitwalls/pitwall/commit/04af321557835afdc0e8f87a742f767866ff48cf))
- **app:** Preview markdown files in review and the file viewer ([`78dfd46`](https://github.com/pitwalls/pitwall/commit/78dfd46e7f12efa2554c96edb69d185882ea1c48))
- **daemon:** Add peer wire shapes and the methods peers may call ([`eb02a80`](https://github.com/pitwalls/pitwall/commit/eb02a809440570b02f2df479d7c43b668e791e0e))
- **core:** See the agents of your other machines over tailscale ([`5a60236`](https://github.com/pitwalls/pitwall/commit/5a60236b7e018edd58ca81c447fdf3725575ac1a))
- **cli:** Add pitwall peers to pair with your other machines ([`36decb8`](https://github.com/pitwalls/pitwall/commit/36decb8178846323b79e7260571a9ed7b19ed612))
- **app:** Liquid glass laid out as macOS does it ([`57d207b`](https://github.com/pitwalls/pitwall/commit/57d207bfe3d7726a6ca73814c984d840dfcb423f))
- **app:** An agent's name is optional in New agent ([`2a2f611`](https://github.com/pitwalls/pitwall/commit/2a2f61122e43ddee9467c3db9c9af6a17b43bcee))
- **app:** A web view interface for the in-app preview ([`f0ffc1f`](https://github.com/pitwalls/pitwall/commit/f0ffc1fec05284d1da14bfb27ff12e34b1530606))
- **core:** Count each time a terminal prints its dev-server address ([`764b01f`](https://github.com/pitwalls/pitwall/commit/764b01f58b870b39472b0feebaa0f2405b00816c))
- **gpui:** Let native views follow each drawn frame ([`c484c5a`](https://github.com/pitwalls/pitwall/commit/c484c5a3c38d593c3029ff790b7977ca8c8622df))
- **app:** Open a pane's dev server beside its terminal ([`3bd69d1`](https://github.com/pitwalls/pitwall/commit/3bd69d150f0b833b2d159527dc2e175aaf3d27dd))
- **app:** Show the in-app preview with WKWebView on macOS ([`95d5b24`](https://github.com/pitwalls/pitwall/commit/95d5b2487820b1333ae91a7b22abb9ef53b1c08c))
- **app:** The in-app preview on Windows, with WebView2 ([`a66ee4d`](https://github.com/pitwalls/pitwall/commit/a66ee4d4ceef4c0b6c477077ce84c135ca1b3ad4))
- **app:** The in-app preview on Linux, with WebKitGTK ([`4d0ba8f`](https://github.com/pitwalls/pitwall/commit/4d0ba8f827f92ea03ce90227e3a71d21b5cd368a))
- **app:** Put the in-app preview on the terminal's left too ([`ffd94d0`](https://github.com/pitwalls/pitwall/commit/ffd94d05cc675f86632ec044e8326511616c94b8))
- **core:** Peers reload what another process wrote to peers/ ([`90299a6`](https://github.com/pitwalls/pitwall/commit/90299a63baac9165eecf8a9675a561f6d11f54e6))
- **core:** A peers page in settings ([`34fe62d`](https://github.com/pitwalls/pitwall/commit/34fe62db3e3f5a16ad6fbdd9c801e1fc9feee878))
- **app:** Host tailnet peers and a settings page for them ([`f4bdacb`](https://github.com/pitwalls/pitwall/commit/f4bdacbf33f6d50f452ca53a1aa77031f4349680))
- **app:** Other machines' agents in the sidebar, read-only ([`70cbd95`](https://github.com/pitwalls/pitwall/commit/70cbd95265bafa074b858c8af63163ca2cac3238))
- **app:** Drag accounts, projects and agents in the sidebar ([`b751918`](https://github.com/pitwalls/pitwall/commit/b751918c544306945c88ba1854ed3674e722f1ee))

### Fixes

- **app:** "Choose folder…" opens the folder picker and keeps the dialog ([`09e8eeb`](https://github.com/pitwalls/pitwall/commit/09e8eeb68c0487ab8435483cf4eff92762dd4755))
- **detect:** Read your own rules from pitwall's data folder ([`ff96b0e`](https://github.com/pitwalls/pitwall/commit/ff96b0e64e982b403eba69b0bf1e5c667f715d42))
- **app:** Long account emails end in an ellipsis, not under buttons ([`398994f`](https://github.com/pitwalls/pitwall/commit/398994fc0c40c2f0dd11f03c8f839fb880a4aeae))
- **ui:** Terminals and empty projects sit under their project's account ([`d072d7d`](https://github.com/pitwalls/pitwall/commit/d072d7dfeeaeca86853414f7ea5c18cc70f1f6f1))
- **core:** Review compares with the agent's branch, not its start ([`3fca1b1`](https://github.com/pitwalls/pitwall/commit/3fca1b1323ba978884d984d6a9dab5143de70d94))
- **app:** Run terminals from a holder copy updates never replace ([`d12647a`](https://github.com/pitwalls/pitwall/commit/d12647ae8a13e27db1b45517a08af65e1b1befcf))
- **core:** Git config shows a git identity's name and email ([`d180e82`](https://github.com/pitwalls/pitwall/commit/d180e82f1075fcfc64a581e0b80892cf2d0bd3fd))
- **app:** Restart a project's agents one at a time on a new git identity ([`df58cdc`](https://github.com/pitwalls/pitwall/commit/df58cdc1962cda3675a6e8417e3240c16b1b4785))
- **app:** No rulesync warning for agents Pitwall writes rules for ([`f3d58c7`](https://github.com/pitwalls/pitwall/commit/f3d58c784e505f8eeabcefbac98a8511e4e7cb52))
- **core:** Imported CLAUDE.md and AGENTS.md stay apart when generated ([`b4765a2`](https://github.com/pitwalls/pitwall/commit/b4765a2c94bfbdf1f222c2821d72e0a60481df53))
- **core:** List generated rule files in a fixed order ([`9e66fc7`](https://github.com/pitwalls/pitwall/commit/9e66fc72d0b458eb25d9f0018e26e5d080f2ddb2))
- **core:** Personal skills' scripts stay executable in agents' folders ([`de70974`](https://github.com/pitwalls/pitwall/commit/de709742dc3f26b2f5cd45e4b5d97b9f16d67976))
- **core:** Review compares a branch with the one it was created from ([`c1f2f12`](https://github.com/pitwalls/pitwall/commit/c1f2f12c88f935b973d8a44d090ee02d46d1109b))
- **app:** Wrap text in a squeezed box without looping ([`89c70b9`](https://github.com/pitwalls/pitwall/commit/89c70b9b7030f3113d31b849de315e6e25477d51))
- **app:** Scroll the whole markdown preview and select its text ([`c326c43`](https://github.com/pitwalls/pitwall/commit/c326c437b5195c80235e3fe0d19333585d4f27b4))
- **app:** Draw html in the markdown preview as formatting ([`88543c9`](https://github.com/pitwalls/pitwall/commit/88543c91b6c63751e784f29b3fbf1131704f5fcb))
- **app:** Markdown preview fills the pane, wide code scrolls ([`7d64f0a`](https://github.com/pitwalls/pitwall/commit/7d64f0a960bf0720c5f46ad2061e2de31dcf6c04))
- **app:** Agents named from their folder follow the session title ([`c6c11d8`](https://github.com/pitwalls/pitwall/commit/c6c11d820248a119bc0a262cbbfcb5e58169e32c))
- **app:** Light glass reads as frosted white, not grey ([`0f7ed19`](https://github.com/pitwalls/pitwall/commit/0f7ed19e5215556916b3e179758c1ce0530afa4f))
- **gpui:** Give X11 windows a raw window handle ([`9eeb4ae`](https://github.com/pitwalls/pitwall/commit/9eeb4ae8328c6383018bc95a48452bc45ca37f94))
- **app:** Hand keys back on Windows and Linux as on macOS ([`e65bdb8`](https://github.com/pitwalls/pitwall/commit/e65bdb8515c4d315553c38aefd74cc522f894fbb))
- **app:** Keep the preview's web inspector out of the pane on macOS ([`7068c19`](https://github.com/pitwalls/pitwall/commit/7068c194e7a55aaf73b79a7459e0db99c9152f54))
- **app:** Read peers off the ui thread ([`03cd37c`](https://github.com/pitwalls/pitwall/commit/03cd37c6722472505b918dc1f307d4f040094585))

### Performance

- **core:** Run git on its own only for agents whose changes are shown ([`97bf3e1`](https://github.com/pitwalls/pitwall/commit/97bf3e18ccd16ce89cd5ceb566e439e14fb08b56))

### Refactors

- **core:** Name compare_with as what review compares with ([`f302573`](https://github.com/pitwalls/pitwall/commit/f302573ead118926206e7cc3f7015ef7ecc52aef))

### Documentation

- Accounts, linked repositories and staged changes ([`ed4b17d`](https://github.com/pitwalls/pitwall/commit/ed4b17d57624157ef4c602bfff06f03137067e80))
- A docs section with cli, settings, agent and detection references ([`f72c12b`](https://github.com/pitwalls/pitwall/commit/f72c12bdbf91d1d93ceb4c37cf5ab0831c78e38c))
- Project rules in the spec, skill, Race Engineer and changelog ([`8f810d4`](https://github.com/pitwalls/pitwall/commit/8f810d4f79846061ffd6e8ef7af37dc7002d0991))
- Skills in the rules spec, skill, Race Engineer and changelog ([`e71f560`](https://github.com/pitwalls/pitwall/commit/e71f5607d73459f1ea4c8c046336e461d7191519))
- Rules & skills page, new skill form, git skills import ([`cc91a01`](https://github.com/pitwalls/pitwall/commit/cc91a01e9c6f875a5982b5b13b21860fb40530c0))
- Renaming agents in the app ([`00bbe8b`](https://github.com/pitwalls/pitwall/commit/00bbe8b4bf7caa270ce949c8a6e30cbc6ffd957f))
- Agents named after their session title ([`cd70b29`](https://github.com/pitwalls/pitwall/commit/cd70b29e9d1fafc2dd396f5ec2763fc372d993c4))
- What review compares with ([`fc86cf4`](https://github.com/pitwalls/pitwall/commit/fc86cf416c000fd9742e7376710a3b2660fff6f2))
- Open preview chip for printed dev-server addresses ([`391c6f2`](https://github.com/pitwalls/pitwall/commit/391c6f2d3706859975f80e6b0b71247c450c8303))
- Socket events in the api, architecture and peers specs ([`0fee50e`](https://github.com/pitwalls/pitwall/commit/0fee50e185782f481e2d58ff0525a332bdb5a6c4))
- Selecting and copying the markdown preview, its html ([`29fdfd3`](https://github.com/pitwalls/pitwall/commit/29fdfd3668bf7ec89328c99967a30c826f379a94))
- Mark the tailnet peers phase 1 core as built ([`42ccd09`](https://github.com/pitwalls/pitwall/commit/42ccd09618ed73704acfe336f796f7b6e36b118d))
- Describe the in-app preview ([`c95453c`](https://github.com/pitwalls/pitwall/commit/c95453c3c78889d62770e39688d3b21938e198e9))
- Tailnet peers in the app as built ([`4e4f18f`](https://github.com/pitwalls/pitwall/commit/4e4f18f1ba667da09035488b4136f535ef69f204))
- The running app applies pitwall peers changes at once ([`5cb48d1`](https://github.com/pitwalls/pitwall/commit/5cb48d15de7f833362d212d53f393d27f7c05d14))
- Highlights for 0.3.0 ([`1601fc4`](https://github.com/pitwalls/pitwall/commit/1601fc4758872743570dcc5c77756f3e7f0a17b6))

### Tests

- **daemon:** Drop the time bound from the slow-client events test ([`54843a3`](https://github.com/pitwalls/pitwall/commit/54843a34c4811008836986064fa4136e7a93c1bb))
- **app:** Copy from the explorer's markdown preview ([`da4fb51`](https://github.com/pitwalls/pitwall/commit/da4fb5137a022ab67f6ea07f96c110c056b34a60))
- **app:** A laptop shows a studio's agents live on a fake tailnet ([`b27dd3f`](https://github.com/pitwalls/pitwall/commit/b27dd3f5a3bddc0d615fd33fee716878813dd9a2))
- **app:** Settings -> peers in a test window ([`03fd166`](https://github.com/pitwalls/pitwall/commit/03fd166f8cb50abac0dee2040fb6a1c147e21a2a))
- **app:** The host makes peers with both switches off ([`8b6f559`](https://github.com/pitwalls/pitwall/commit/8b6f5592459db277119863631d2e1ac09adb23df))

### CI/Build

- **deps:** Add pulldown-cmark for the markdown preview ([`c8ef7e9`](https://github.com/pitwalls/pitwall/commit/c8ef7e9b55ef5fc4bae578805103ba7ad4661dc9))
- **deps:** Add WebKit bindings and image for the in-app preview ([`001dcdc`](https://github.com/pitwalls/pitwall/commit/001dcdcb101e0e8e9cbd9a79e9117b84152aaa8c))
- **deps:** Add webview2-com for the Windows preview ([`9bcbd79`](https://github.com/pitwalls/pitwall/commit/9bcbd793c6973d4767a0192a56ba817ba056c7ac))


## [0.2.1](https://github.com/pitwalls/pitwall/releases/tag/v0.2.1) - 2026-10-10

### Highlights

- Drag a space tab out of the tab bar to open it in its own window, where you let go.
- With more than one window, ⌘P (quick open) and Review open in the window you're in; before, the file could open in another window and leave this one blank. ⌘P also works again after Esc closes a file.
- Liquid Glass: no more flicker of the whole window while agents work or a diff opens, and the floating sidebar and right panel have clean rounded corners.
- With Reduce motion on, dialogs fade in instead of flashing dark, and a click outside a dialog only closes it (it no longer reopens what was under it).
- The website's favicon is the Apex P, like the app icon.

### Features

- **app:** Drag a space tab out to open it in its own window ([`461ce70`](https://github.com/pitwalls/pitwall/commit/461ce7099cf893c3c711ad794b236bcca47e0bca))

### Fixes

- **website:** The favicon is the Apex P like the app icon ([`7cedd0f`](https://github.com/pitwalls/pitwall/commit/7cedd0f6f9071e937fac02489ced51f95d7ce2b8))
- **app:** Glass panels' background follows their rounded corners ([`a32087c`](https://github.com/pitwalls/pitwall/commit/a32087cb4d6f3f937beab2a36db28d8b1440fbf5))
- **app:** Quick open shows the file in its own window ([`c8d7b59`](https://github.com/pitwalls/pitwall/commit/c8d7b59849ac631477ec35d5ed1cd54999159f6a))
- **app:** Glass pieces stay put while the screen replays a frame ([`8ad8025`](https://github.com/pitwalls/pitwall/commit/8ad8025bf8623bf938b688c5f6adeebb144d4234))
- **app:** Dialogs fade in with Reduce motion instead of snapping ([`dd3512b`](https://github.com/pitwalls/pitwall/commit/dd3512b766002c07843c23efdb0b0a4d1175792e))
- **app:** A dialog's backdrop takes the click instead of passing it on ([`257184a`](https://github.com/pitwalls/pitwall/commit/257184ae7395a0004abdba9ecfb6930850d30c14))

### Documentation

- Highlights for 0.2.1 ([`5ff36cd`](https://github.com/pitwalls/pitwall/commit/5ff36cdd4205290649d5fbb32823c8cc8fa01046))

### Tests

- **app:** Quick open tests use the shortcut of the OS they run on ([`e6bbbd3`](https://github.com/pitwalls/pitwall/commit/e6bbbd3ca26e22e9ea8c715ac9dcae10db7e271c))
- **app:** Tests see default OS accessibility options ([`aa16cd9`](https://github.com/pitwalls/pitwall/commit/aa16cd9ec41c0fff6d1de42e0396b7b0023069f7))


## [0.2.0](https://github.com/pitwalls/pitwall/releases/tag/v0.2.0) - 2026-10-09

### Highlights

- Pitwall is now a native app. The web-view (Tauri) app is replaced by one drawn with GPUI in Rust: faster, lighter on memory, with native menus and keyboard handling on macOS, Windows and Linux.
- Same design and same data: it opens your existing agents, spaces, windows and settings from `~/.pitwall`, and agents left running by the previous version are picked up where they are. Install it over the old one: it keeps the name Pitwall and the same app identity.
- The Glass look uses the system material: Liquid Glass on recent macOS, vibrancy on older macOS, Mica on Windows 11 and a lighter painted glass elsewhere; Flat stays one click away.
- A new logo and app icon: the Apex P.
- A fraction of the CPU and less memory than the web-view app with the same agents.
- The Race Engineer: an optional agent of your choice (Claude Code, Codex, Gemini CLI, …) that knows Pitwall's CLI and agw, one click from the top bar or ⌘K. Anything risky waits for your approval.
- Settings is a sidebar of pages, and every setting can also be read and changed with `pitwall settings` or in `ui.json` (schema in `docs/settings.schema.json`).
- Opening never waits for a slow or unreachable machine: its agents connect in the background and retry.
- Full Disk Access is optional: per-folder access is the default.
- ⌘-click a file path in a terminal to open it; long pastes arrive whole, also after the app restarts.

### Features

- **website:** Glass look with a night-race sky ([`1ae34b4`](https://github.com/pitwalls/pitwall/commit/1ae34b41b250b621d6d4bfd9044566162315a946))
- **ui:** A Glass appearance with native window vibrancy ([`da2195c`](https://github.com/pitwalls/pitwall/commit/da2195cfe97b3e06bcabc527495892335b777dc0))
- **app:** Apex p app icon with a chequered finish ([`50a191d`](https://github.com/pitwalls/pitwall/commit/50a191d2da0abe1abcd900924f98834397049b72))
- **ui:** Apex p in the top bar wordmark ([`ecfbff1`](https://github.com/pitwalls/pitwall/commit/ecfbff11296c1ca27d6192bc4f6c5332b6126003))
- **website:** Apex p logo and racing motion ([`ff19566`](https://github.com/pitwalls/pitwall/commit/ff19566adddfe50a6d3d473b3f5f114f1ffe404f))
- **ui:** Demo bridge follows the site's theme ([`2786559`](https://github.com/pitwalls/pitwall/commit/2786559732862b72e8ce0e11905b7ec1ded6a155))
- **website:** The live app is the landing page's only demo ([`43e51f2`](https://github.com/pitwalls/pitwall/commit/43e51f2d8a3929e1374a8b3dc9716e2d253e5f36))
- **core:** Engine for the native app ([`2f5d1b6`](https://github.com/pitwalls/pitwall/commit/2f5d1b67d49e3188cda316d652650b4a9d334385))
- **app:** Native GPUI app replaces the Tauri shell ([`101f2ce`](https://github.com/pitwalls/pitwall/commit/101f2ce979960a23a61f41db4b9e09d59d6882ea))
- **ui:** Web demo keeps the native app's look ([`367e04b`](https://github.com/pitwalls/pitwall/commit/367e04b5ce9d60ac14efafe28ad2aebcbe6955cf))

### Fixes

- **website:** Keep text from showing through the header bar ([`7998616`](https://github.com/pitwalls/pitwall/commit/799861685124026f5f765fc0935df7bc9b54da0e))
- **website:** Neutral bezel around the app demo ([`8e57749`](https://github.com/pitwalls/pitwall/commit/8e577491ad296c6a8e0d6ee9b482c912662ff4f9))
- **ui:** Readable layout preset icons in Glass ([`339cf37`](https://github.com/pitwalls/pitwall/commit/339cf3756e1a355a0418f117d949331bd6793e8c))

### Performance

- **app:** Keep GPU memory of windows out of sight ([`baafe33`](https://github.com/pitwalls/pitwall/commit/baafe335532668f8ee8ce404287a915972fb0e9a))

### Documentation

- The native app in the readme, roadmap and specs ([`60b3597`](https://github.com/pitwalls/pitwall/commit/60b3597dd5289fb1b9bf9cf940f2217401b418bf))
- Highlights and roadmap for 0.2.0 ([`68ce8cb`](https://github.com/pitwalls/pitwall/commit/68ce8cbf2301844157974fff3c3c9c1ffb23d1dd))

### CI/Build

- **deps:** Vendor gpui 0.2.2 with a Metal memory patch ([`9f95234`](https://github.com/pitwalls/pitwall/commit/9f95234d1f70d14b55745763d3adec1c9dfa8450))
- **release:** Package and release the native app ([`89114ab`](https://github.com/pitwalls/pitwall/commit/89114ab9555324c4a904d2f4ad1d24cf6223665b))


## [0.1.1](https://github.com/pitwalls/pitwall/releases/tag/v0.1.1) - 2026-10-08

### Highlights

- Windows x64 builds (preview): an installer (`-setup.exe`, per user) and an `.msi`. Not code-signed yet, so SmartScreen asks on first run (More info → Run anyway).
- Fixed on Windows: terminals hung on start (the holder inherited its launcher's handles) and showed no output (ConPTY's cursor-position request went unanswered).

### Features

- **website:** Canonical, link previews, sitemap and robots ([`0bbc12f`](https://github.com/pitwalls/pitwall/commit/0bbc12fa7470eaf336fb2ceb12c08f2331914571))

### Fixes

- **release:** Create the sidecar folder before lipo on macOS ([`5a94436`](https://github.com/pitwalls/pitwall/commit/5a944367d33017410f74f627ebd00c2f899a4714))
- **hold:** Stop the Windows holder from hanging its launcher ([`b72941a`](https://github.com/pitwalls/pitwall/commit/b72941a5ea9aa931b9709903874430cbcb03beab))
- **daemon:** Keep the stop poke connected until the server takes it ([`c7e2371`](https://github.com/pitwalls/pitwall/commit/c7e237174405681585561f868f014128a9cef758))

### Documentation

- **website:** Say Windows is coming, not shipped ([`f24bbbe`](https://github.com/pitwalls/pitwall/commit/f24bbbeb6fe090c4e1fb30c7ab3802c78cb28984))
- Offer the Windows builds as a preview ([`70c394c`](https://github.com/pitwalls/pitwall/commit/70c394c9fbae3659338d1fdbb4e786e390d28925))

### Tests

- **hold:** Give Windows PowerShell time to start in holder tests ([`c4633dd`](https://github.com/pitwalls/pitwall/commit/c4633ddf7042f568d8d4ff2fb32c8b6f23ba1d25))
- **core:** Wait for the branch in the fake-agent worktree test ([`f7c3a7f`](https://github.com/pitwalls/pitwall/commit/f7c3a7f36eac3d01590c28054ed8cdf7795af7bc))
- **core:** Wait for exec in the Linux process-table test ([`80c79e7`](https://github.com/pitwalls/pitwall/commit/80c79e79a5c230df019a74e55b7aa59f27d0e2cf))

### CI/Build

- Require the daemon tests on Windows ([`d173022`](https://github.com/pitwalls/pitwall/commit/d173022bef2b88339ab8b313cd2dcb0e7fe0b02e))


## [0.1.0](https://github.com/pitwalls/pitwall/releases/tag/v0.1.0) - 2026-10-08

### Highlights

Pitwall's first public release. These highlights cover the work from before the
commit convention, which the entries generated from commits don't include.

#### Hosting and status

- Terminal agents in tiled spaces with status flags: needs you, done, working, idle, exited, stopped.
- Status from hooks, then screen rules, then activity. Screen rules for Claude Code, Codex, Gemini CLI, opencode, Cursor Agent, GitHub Copilot CLI, Qwen Code, Amp and Aider.
- Needs-you bar with <kbd>⌘J</kbd>, Dock badge, native notifications.
- Per-agent Next up queue with auto-send.
- Terminals live in `pitwall-hold` processes and survive <kbd>⌘Q</kbd>.

#### Screens

- Wall (<kbd>⌘E</kbd>): every terminal, view-only, grouped by project.
- Review (<kbd>⌘R</kbd>): per-task diffs, line comments sent as one prompt, commit & merge.
- First-launch read-only scan that resumes recent conversations.
- Density setting (Comfortable / Compact / Dense), presets up to 4×4 and Auto grid, spaces in separate windows.

#### Setup

- Rules via `rulesync`: library, rule sets, per-project and per-agent assignment.
- Worktrees through the agent's own `--worktree` flag; Pitwall creates no worktrees or branches of its own.

#### Terminals and machines

- <kbd>⌘T</kbd> opens a terminal in the focused agent's folder; an agent started in it is recognised, and Restart resumes it.
- Agents running in other terminal apps are listed under Elsewhere, with "Bring in".
- agw sessions on VMs: add or create them, live terminal, status, Next up, diffs and Review.
- `pitwall` CLI to list and add agents and sessions; changes to another machine wait for approval in the app.

#### Code and changes

- Read-only file explorer per agent: Files tab, full viewer, <kbd>⌘P</kbd> quick open and <kbd>⇧⌘F</kbd> search, on this computer or an agw machine.
- The Changes panel matches `git status` and shows the branch and folder; Review follows the current project.

#### Platforms and performance

- macOS (universal) and Linux (AppImage, .deb). Builds aren't code-signed yet. Windows follows in a later release.
- Git refreshes when files change instead of polling; Review's diff editor and the Wall are lighter on memory and CPU.

### Features

- **ui:** Refresh source control on open, with a refresh button ([`8201cf4`](https://github.com/pitwalls/pitwall/commit/8201cf4ffe32e57eb205eaab0fcfbe92e73b9631))
- **ui:** Show the branch and folder in the Changes panel ([`040cd0b`](https://github.com/pitwalls/pitwall/commit/040cd0be2b4c1d977e80ec58d5738855b4ac2ff6))
- **core:** List, read and search an agent's files ([`c3927d5`](https://github.com/pitwalls/pitwall/commit/c3927d5c5ab77f218aa92b22aabd343983f9d8c9))
- **app:** Explorer commands and a typed TS API ([`28b679a`](https://github.com/pitwalls/pitwall/commit/28b679a5f1f1bfc59fba202abbaacb6e76aa2459))
- **ui:** Scope Review to the current space ([`7279173`](https://github.com/pitwalls/pitwall/commit/72791733b78e304ed50f1f3669080f664bdb465c))
- **ui:** Browse an agent's files read-only ([`a9e76e3`](https://github.com/pitwalls/pitwall/commit/a9e76e30ecc5185aa92904a3a552c31efa68197e))
- **website:** Download options for macOS, Windows and Linux ([`a52902a`](https://github.com/pitwalls/pitwall/commit/a52902ac943cdab2778f726fd1eb52c2149027fa))

### Fixes

- **app:** Spawn tools with the login shell PATH ([`a62cc03`](https://github.com/pitwalls/pitwall/commit/a62cc03a0aead8c4ddbb805610860858f08eb3b4))
- **core:** Match git status in the Changes panel ([`1bb98e4`](https://github.com/pitwalls/pitwall/commit/1bb98e40a4c9ac1745e43016905ef368c2b5d63b))
- **ui:** Scope Review to the focused agent's project in All ([`b4d5be4`](https://github.com/pitwalls/pitwall/commit/b4d5be4348f203db241ae0281f9c5f1ac9fccde8))
- **core:** Show non-ASCII file names instead of octal escapes ([`40b0428`](https://github.com/pitwalls/pitwall/commit/40b0428a6fdaad9ff061ebee0ac18819ac9b6cfa))

### Performance

- **core:** Refresh git on file changes instead of polling ([`89c2869`](https://github.com/pitwalls/pitwall/commit/89c286945a79203f2cb235206df16c571be69c44))
- **detect:** Parse terminals with alacritty_terminal ([`0ffeb44`](https://github.com/pitwalls/pitwall/commit/0ffeb44af70bc24d5e5ddc83db01c86e516adc22))
- **ui:** Draw Wall tiles from the backend's screen copy ([`7d02bd7`](https://github.com/pitwalls/pitwall/commit/7d02bd7b05dc742b2cb8567d340927d5d4987c6f))
- **ui:** Render Review diffs with CodeMirror instead of Monaco ([`7a6abb0`](https://github.com/pitwalls/pitwall/commit/7a6abb032a5fec841009be78fd56feff3e31c2cc))

### Refactors

- **core:** Drop open-in-editor; list ignored, read large files ([`75220e0`](https://github.com/pitwalls/pitwall/commit/75220e023e316dd98b25c3be4aaaa75c6dea4272))

### Documentation

- Roadmap marks perf pass 1 done and lists pass 2 ([`ad4b7d8`](https://github.com/pitwalls/pitwall/commit/ad4b7d8dbe838e80da58da5bc6d1ff8592ae66d4))
- Add a public roadmap ([`5f15567`](https://github.com/pitwalls/pitwall/commit/5f15567c4f0a8cbe5927cbde1372923fc20c92bf))
- Drop the CLI expansion from the public roadmap ([`973df8a`](https://github.com/pitwalls/pitwall/commit/973df8a41e6f3549cc970cb714a3503ac0f5ba71))
- Describe and measure file-change git refresh ([`c37e7ee`](https://github.com/pitwalls/pitwall/commit/c37e7ee6b28f88f5d9cde67bea1f85ce11cdb53a))
- Record Review memory results for perf pass 2 ([`d7ad2b3`](https://github.com/pitwalls/pitwall/commit/d7ad2b360f1c7a19f44d104af5ef76db15482c87))
- Spec a read-only code explorer ([`f46d54f`](https://github.com/pitwalls/pitwall/commit/f46d54fc5563a3415e8bea7cc64c5107e476baf1))
- Roadmap and changelog highlights for 0.1.0 ([`b9aed04`](https://github.com/pitwalls/pitwall/commit/b9aed04e1ec3550d5cc80e79ca99eefb2b4602c7))
- Install instructions per platform in the README ([`47cf7bf`](https://github.com/pitwalls/pitwall/commit/47cf7bfb7935fd8cbf7db3cb279781a79603ae3f))

### CI/Build

- Adopt conventional commits with a commit-msg hook and git-cliff ([`70d0612`](https://github.com/pitwalls/pitwall/commit/70d0612219bf207aff0d0b3f4584ee7644197c93))
- **website:** Render the changelog and roadmap from Markdown ([`6c8a063`](https://github.com/pitwalls/pitwall/commit/6c8a063a10a2f8b7375ab9490996fd187768bb63))
- **release:** Ship macOS and Linux; Windows behind RELEASE_WINDOWS ([`2b2c0a0`](https://github.com/pitwalls/pitwall/commit/2b2c0a00b5dd1442a3c54b40731d14e9e67a4290))

### Chores

- Add a release script that prepends to CHANGELOG.md ([`a6a680c`](https://github.com/pitwalls/pitwall/commit/a6a680c02691ac8e34ae82cf61e20ef3c62a0c67))
- Trim trailing blank lines in the release script ([`0a115d4`](https://github.com/pitwalls/pitwall/commit/0a115d444549bcc817621f3d92e254e4f48f8044))

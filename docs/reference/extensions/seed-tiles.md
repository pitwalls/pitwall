# C4 diagrams, Notes, Agention and Terraform

**Preview.** Four extensions built on the public Tile SDK, with independently maintained sources: [C4 diagrams](https://github.com/pitwalls/pitwall-c4), [Notes](https://github.com/pitwalls/pitwall-notes), [Agention](https://github.com/pitwalls/pitwall-agention), and [Terraform Diagrams](https://github.com/pitwalls/pitwall-terraform-diagrams). Agention 4.1 requires Pitwall 0.9.2 or later; the other three require 0.9.0 or later. To build an extension from source, follow its repository’s README, then install its built folder with Settings → Extensions → Install from folder… or `pitwall extension install <folder>`. Find the published preview packages in Settings → Extensions → Browse, turning off **Verified only** to include previews; Pitwall checks the signed package and shows its permission requests before it runs.

## C4 diagrams: ask an agent to draw it

Ask an agent Pitwall started to draw something: "draw the containers of this repo as a C4 diagram and show it on the right". It writes the diagram in Mermaid and calls `c4__show`; the diagram opens right of its terminal, with no setup. Ask for a change ("add a cache") and the same diagram updates in place, wherever you moved the tile.

![A container diagram an agent showed, dark](images/seed-tiles/c4-drawn-dark.png) ![A container diagram an agent showed, light](images/seed-tiles/c4-drawn-light.png)

- **What it draws.** Mermaid `flowchart` (or `graph`) and `sequenceDiagram`. In a flowchart, a box's label is read as C4: `Name [Kind]<br/>what it does` (`Orders API [Container]`), a `subgraph` is a boundary, `class x external` (or `new`, `changed`) colours it. Parts it doesn't draw (styles, links, icons) are skipped and listed under "Not shown" in the footer.
- **Zoom.** The wheel or a pinch zooms, dragging pans; `+`, `-`, `F` (fit) and `0` do the same from the keyboard, the arrows move the selection, Enter opens it and `B` switches Now and Changes.
- **Click to zoom in.** A box another shown diagram details (a "Shop [Software System]" box, and a diagram of Shop's containers) has a magnifier; clicking it opens that diagram, and the path back is in the bar. When several diagrams detail it, a menu under the box asks which.
- **Changes since the last show.** When an agent updates a diagram, Now / Changes in the bar shows what it added (green), changed (amber) and removed (grey, dashed).

![The changes after an update: a cache added, the API changed, dark](images/seed-tiles/c4-changes-dark.png) ![The same, light](images/seed-tiles/c4-changes-light.png)

- **The list.** In a wide tile, the diagrams shown so far, by agent. Close one with its ×. They are kept across restarts, at most 50 a project; the oldest you haven't opened for a while makes room.

![Two diagrams detail Shop: the menu asks which, dark](images/seed-tiles/c4-box-menu-dark.png) ![The same, light](images/seed-tiles/c4-box-menu-light.png)

**Bad Mermaid changes nothing.** The agent is told each problem with its line and column, and fixes its call. You see a notice; Show the source shows the agent's text with each bad line marked as an error and what is wrong beside it.

![A call with a problem on line 4, dark](images/seed-tiles/c4-error-line-dark.png) ![The same, light](images/seed-tiles/c4-error-line-light.png)

With file access allowed, C4 also discovers Mermaid diagrams in matching project
Markdown files, follows edits and opens a diagram's source at its line.

## Notes: send a note to an agent

Notes keeps private plain-text notes beside your agents. **Send to an agent** (the arrow in a note's bar) lists your agents and puts the text you selected in the note, the note, or one section of it under a heading, in that agent's Next up, waiting for your Send. Notes asks for "See your agents" and "Put text in an agent's Next up" for this; without them, the rest of Notes works.

![Send to an agent, dark](images/seed-tiles/notes-send-dark.png) ![Send to an agent, light](images/seed-tiles/notes-send-light.png)

With text selected, Send offers the selection first.

![Send with a selection, dark](images/seed-tiles/notes-send-selection-dark.png) ![The same, light](images/seed-tiles/notes-send-selection-light.png)

A note longer than 4 000 characters is too long to send whole: select a part or pick a section. ⌘/ switches a note between Edit and Preview.

## Agention: answer your agents in one inbox

Agention 4.1.0 includes an **Agention 0.9.1 server with API 10** and can also
connect to an existing compatible server. Threads are
grouped by agent and session. Answer questions, decline, reply, start a thread,
or edit your own message. Sends have a five-second Undo window. Questions also
appear in Pitwall’s floating attention control; the toolbar shows their count.

![Agention inbox, dark](images/seed-tiles/agention-inbox-dark.png)
![Agention inbox, light](images/seed-tiles/agention-inbox-light.png)

Open **Set up** and choose the included local server or an existing server.
Local setup checks for Node.js 24 or later, asks for native HTTPS trust approval,
and starts the bundled server. First sign-in opens privately in your browser.
You do not install a server package or enter certificate paths. macOS user
Keychain and Windows current-user certificate setup are supported; Linux users
can connect to an existing HTTPS server. Unsupported browser stores leave the
local setup step visibly unfinished.

For either connection, create an operator API key in the signed-in web UI with
`threads:read`, `threads:write` and `sessions:read`. Select **Connect**, then
**Open inbox**. Pitwall keeps the key in its secure store and adds it to granted
requests by reference. The extension never reads its value. Missing scopes,
incompatible servers, expired keys and network refusals have actionable states.

![Agention Setup, dark](images/seed-tiles/agention-setup-dark.png)
![Agention Setup, light](images/seed-tiles/agention-setup-light.png)

After connecting, **Connect your agents** checks, installs or removes the pinned
0.9.1 plugins for Claude Code and Codex’s default profiles. Every native command
needs approval. Existing server connections and secure keys are kept separately
when choosing a local connection. Manage provides server controls and a native
action to remove its local HTTPS trust without deleting the database.

The inbox tools provide message search, saved views, tags, session groups and
registration approval with the appropriate API-key scopes. Project attachment upload and
new-file download use separate file permissions; transfers are limited to the
smaller of the server limit and 8 MiB. Passkeys, API keys, server drafts and
device notifications remain in Agention’s signed-in web UI.

**Updating from 3.0.0:** update the server and agent plugins to 0.9.1; the old
operator API has been removed upstream. Saved settings, the secure key and
local data are retained. Restart existing agents to load changed plugins and
environment, then approve their registrations. Named Pitwall profiles need
their own plugin setup. See the [Agention guide](https://github.com/pitwalls/pitwall-agention/blob/v4.1.0/README.md)
and [coverage matrix](https://github.com/pitwalls/pitwall-agention/blob/v4.1.0/docs/upstream-compatibility.md)
for the exact native workflows, scopes and platform limits.

## Terraform Diagrams: inspect infrastructure dependencies

Terraform Diagrams 0.2.0 groups resources inside module frames and draws arrows
from each resource to its dependencies. Zoom, pan, search and click a resource
to inspect its address, type, module and action. The diagram describes resource
dependencies; it does not describe network traffic. Resource types and module
boundaries have distinct icons. Selecting a resource highlights its dependencies
with solid links and the resources that require it with dashed links; the
inspector lists both directions, including indexed resource instances.

![Terraform resources and plan changes, dark](images/seed-tiles/terraform-diagram-dark.png)
![Terraform resources and plan changes, light](images/seed-tiles/terraform-diagram-light.png)

Choose **Load example** to try a diagram immediately. For a project, export the
default `terraform graph` output to a DOT file. Choose **Import**, enter its
project-relative path, and select **Import files**. File imports need **Read
project files**; an agent can present inline DOT without that permission.

An optional saved-plan JSON export from `terraform show -json saved.tfplan`
adds create, update, replace, destroy, read, import and forget labels. The
extension retains resource identities and action kinds, discarding plan
attribute values, variables and outputs. It does not run Terraform or contact
cloud services. Streaming `terraform plan -json` and operational graphs are
not supported inputs.

Ask an agent to show the project’s Terraform resource diagram beside its
terminal. Updating the same item updates that diagram; Undo restores the
previous presentation. Imports are limited to 512 KiB of DOT, 4 MiB of plan
JSON, 200 resource instances and 600 links. See the
[Terraform Diagrams guide](https://github.com/pitwalls/pitwall-terraform-diagrams/blob/v0.2.0/README.md)
for export examples and limits.

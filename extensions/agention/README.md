# Agention (3.0 preview)

Your agents’ threads and questions in one Pitwall tile. Threads are grouped
by agent and session. Pick suggested answers, write your own words, decline,
or reply to the thread; every send has a five second Undo window. Mark read
and Archive apply only through messages the tile has loaded.

The inbox connects to the server’s operator v1 API. Its operator API key needs
`threads:read`, `threads:write`, and `sessions:read`. Pitwall keeps the key in
its secure store and adds it to requests by reference; the tile never reads it.
A missing, revoked, expired or insufficiently scoped key shows a setup message.

Allow network access to your server and agent access for counts and questions
beside the matching agent. Matching uses the session’s stable agent ID, never
its display name. Allow the shortcut permission to open the inbox with ⌘⇧U.
The toolbar count shows open asks. One long poll follows the server cursor;
connection failures retry with backoff and rate limits respect `Retry-After`.
Failed message sends keep their original request IDs when retried.

The inbox, connection Setup and provider plugin controls implement plan items
8b1, 8b2 and 8b4. Server lifecycle and the bundled update follow in 8b3 and 8b5. The server address
and `apiKey` setting names remain stable for those integrations.

## Develop

This extension was generated fresh from the checkout root with
`pitwall extension new extensions/agention --template list --sdk . --no-skill`,
then implemented against the public SDK and
[Agention 0.8.0’s operator API](https://github.com/WayfarerLabs/agention/blob/v0.8.0/docs/operator-api.md).
No adapter or previous tile source was reused.

```sh
cargo test                         # neutral in-memory API; no real server
cargo build --release --target wasm32-wasip2
cp target/wasm32-wasip2/release/agention.wasm tile.wasm
pitwall extension check .           # offline manifest/component checks
```

`src/model.rs` holds the subset of the operator v1 schema used here;
`src/lib.rs` contains the inbox and request controller. `tests/fake/` models
the API’s authentication, message IDs, seen cursors and read/archive marks.
Tests use the public harness and virtual clock, with no sockets or keychain.

## Connect a server

Open **Set up** from the inbox. Enter your server address in the host-owned
Server address field. Network access must also be allowed in Permissions;
changing the address preserves an explicit refusal.

Use **Open server** to sign in in your browser (allow the separate browser-link
permission first), then open **Settings → API keys** and create an operator
key with `threads:read`, `threads:write` and `sessions:read`. Paste it into
the secure field. Pitwall saves it in the system secure store without sending
its value to this extension. **Check connection** checks the public operator
API versions, then authenticates to load the inbox. Setup shows Connected or
a reason to fix, including an unsupported server or a missing/revoked key.

Changing the address or replacing/removing the key invalidates old replies.
Removing a key clears the inbox’s questions and counts. Server installation
follows separately; agent plugin controls are described below.

`test/app.json` uses independent Setup cases against a neutral loopback fake.
The generic shipped-extension app test captures unset, saved and failing
states in dark and light with `PITWALL_TILE_SHOTS=<output-folder>`; it never
opens a visible app window or reads the real user’s server/keychain.

### Agent plugins

Setup checks Claude Code and Codex through their documented `plugin list --json`
commands. Install pins Agention's marketplace to **v0.8.0**, then installs
`agention@agention`. If the plugin is already detected, Install replaces that
marketplace first. **Replace marketplace and install** also handles a marketplace
left at another release without an installed plugin; it removes the marketplace's
installed plugins before adding the pinned source. Remove uninstalls the plugin
through its CLI. Every exact line needs Pitwall's Programs approval, and a denied
or failed line stops the sequence. No shell or provider configuration-file editing
is involved.

The plugin commands follow [Agention 0.8.0's operator guide](https://github.com/WayfarerLabs/agention/blob/v0.8.0/docs/operator-guide.md),
with plugin-list schemas from [Claude Code's command reference](https://code.claude.com/docs/en/plugins/cli-reference)
and [Codex's CLI implementation](https://github.com/openai/codex/blob/main/codex-rs/cli/src/plugin_cmd.rs).
An absent CLI or unsupported list format produces a useful state instead of
claiming the plugin is installed.

With **agent environment variables** allowed, newly started agents in enabled
projects receive `AGENTION_URL` from the server setting, `AGENTWORKS_AGENT` from
the project's folder name and `AGENTWORKS_SESSION` from their stable session ID.
The operator API key is never part of this environment. Existing sessions keep
their environment and loaded plugin until restarted. Plugin setup does not enable
agent queues or send prompts to agents.

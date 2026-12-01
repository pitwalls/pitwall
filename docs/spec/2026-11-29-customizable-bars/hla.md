# Architecture

A typed global `bars` layout in `ui.json` records ordered items and Top, Bottom
or Hidden placement. Missing entries use current defaults, including extension
`visibleByDefault` and the user’s existing toolbar choice. The first edit
materializes defaults so moving one item preserves its relative order.

The top bar and status strip share item rendering. Window controls and space
tabs remain fixed. Existing extension actions, badges and component lifetime
stay host-owned; bottom popovers open above their button and snap to the window.
Appearance settings and context menus update the shared UiStore, which persists
atomically through its existing debounce and refreshes every window.

Profile widgets hold a stable profile ID (or the default-logins choice), resolve
its current Claude/Codex account picks, and read AccountsModel’s existing
background UsageCache. Legacy provider/account widget identities remain valid
for saved layouts and CLI callers; discovery offers profile choices. Formatting retains source window labels, reset times and
freshness, and uses token totals only when no actual limit is available. The
renderer does not read credentials or invent percentages. Telemetry ingestion
belongs in the managed launch/local usage path, independent of bar layout.

Claude capture is explicitly opt-in and limited to local macOS/Linux launches.
The engine conveys the choice through a launch environment flag. The local
provider checks user, ancestor-project and on-disk managed settings without
executing their commands; configured status lines, invalid/unreadable settings,
custom settings flags and nonstandard commands skip capture. A per-launch
statusLine uses the existing local hook relay, keeping Claude configuration
files untouched. Each launched relay carries a host-assigned account tag; engine ingestion
requires that tag to match the current host account record before mapping agent id
to an account, preventing a late relay from a previous account from crossing over. It
retains only validated percentages/window/reset times, and writes an atomic
account-scoped snapshot under Pitwall’s data folder. AccountsModel merges it
into Usage; disabling capture stops new snapshots. Windows capture is skipped
until managed policy registry compatibility is supported.

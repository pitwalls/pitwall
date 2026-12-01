# Bars and attention

Keep your everyday controls where you need them, and review waiting requests
without switching away from your work.

## Arrange the bars

Open **Settings → Appearance → Top and bottom bars**, or right-click a bar
item and choose **Customize bars…**. Pick **Top**, **Bottom** or **Hidden**
for each item, then use the arrows to change its order within that bar.
Search, counts, agent status, Review, Wall, Settings, Race Engineer and extension
buttons can move. Window and space navigation stays at the top.

Shortcuts keep working when their button is hidden. At narrow widths, Search
keeps its icon and shows its shortcut on hover. The bottom bar’s Customize
bars button stays available even when every item is hidden. Choices apply across
windows and spaces and survive restarts. **Restore defaults** restores the usual
layout and each extension’s existing toolbar visibility choice.

![Bar customization in dark mode](images/bars/bars-editor-dark.png)
![Bar customization in light mode](images/bars/bars-editor-light.png)

Under **Add profile usage**, choose a profile to add its usage to the bottom
bar; it can then move to either bar. Each profile groups its Claude Code and
Codex logins with provider logos, labelled plan windows and progress meters.
Groups fit their labels and meters, then compact as the window narrows.
**Remove** removes the widget without changing the profile or its accounts.
A hidden widget stays in the editor so you can show it again. Hover for full
values, reset times and freshness; click to open the Accounts usage detail.

A shared-account indicator means groups use the same plan allowance.
Each provider keeps its own reported limits: their percentages are never added
or averaged. Without a reported limit, the widget shows recorded tokens and
a neutral unavailable state instead of a percentage. Existing account widgets
keep their placement, order and selected provider, with updated profile labels.

![Custom bars in dark mode](images/bars/bars-dark.png)
![Custom bars in light mode](images/bars/bars-light.png)

### Arrange bars with the CLI or Race Engineer

Ask Race Engineer to move, hide or reorder a control, or add a profile's usage.
It uses the same saved layout as this editor. You can use the commands directly:

```sh
pitwall bars list
pitwall bars set engineer --where bottom --before status
pitwall bars set counts --where hidden
pitwall bars add-usage usage:profile:default --where bottom
```

Use `items[].id` and `usageChoices[].id` returned by `list`; a usage choice
identifies a profile, with no credentials exposed. Named profile IDs have the
form `usage:profile:<profile-id>`; `usage:profile:default` shows the default tool
logins. Legacy `usage:<provider>[:<account-id>]` IDs remain accepted for existing
scripts and saved widgets. `--before`
or `--after` orders an item relative to another in the requested visible bar.
Without either, the item keeps its relative order. Hidden items stay in `list`.
`remove-usage <id>` removes only that widget, and `reset` restores defaults
without changing accounts or capture preferences. Invalid requests change nothing.
JSON positions count from zero within each bar; human output counts from one.

Commands need a running app with the `bars` capability; update/reopen an older
Pitwall first. Changes apply across windows and spaces and persist after restart.
Adding a usage widget does not enable Claude plan capture: that is still an
explicit opt-in below. See [CLI reference](cli.md#bars).

### Read usage correctly

Usage comes from the tool’s local records. Reported plan limits keep their
5-hour, weekly or other windows and reset times. Older observations have an amber freshness marker; hover identifies
**stale** values; after a reset passes, the widget waits for an updated report. Loading
and unavailable values have explicit labels. Token totals have separate 5-hour,
24-hour and 7-day labels; they are never a percentage of your plan allowance.

On macOS and Linux, **Enable capture** under **Claude plan limits** opts into
Claude’s documented status-line telemetry. Capture starts off. Enable it, restart
an existing local agent or start a new one, then wait for its first response.
Usage refreshes within a minute while the widget is shown. Pitwall records the
reported 5-hour and weekly limits for that agent’s account in its own data
folder, without signing in or calling a private endpoint. Disabling capture
stops new collection; previous observations may remain with their freshness label.

Pitwall leaves your Claude settings and existing status line intact, and never
runs a project’s configured status line. Capture is skipped when a custom status
line exists, settings cannot be safely read, or launch flags provide custom
settings. Limits stay unavailable until a compatible feed exists. Enabling
capture can hide some Claude footer hints. Windows currently shows Claude token
totals and Codex’s recorded limits without Claude plan capture. The source
contract is [Claude’s status-line rate-limit data](https://code.claude.com/docs/en/statusline#rate-limit-usage).

## Answer while working in another app

When Pitwall is in the background, a compact **Needs you** button shows how many
agents or extension questions are waiting. Hover to preview the oldest request;
click to expand it before answering. Appearing never takes the keyboard. Drag
the button to a convenient place; its position is remembered across displays
and restarts.

![Compact attention button in dark mode](images/attention/attention-collapsed-dark.png)
![Compact attention button in light mode](images/attention/attention-collapsed-light.png)

The expanded card names the agent, project and requested action above readable
native terminal text. **Accept** and **Reject** answer a plain yes/no prompt.
Pitwall rechecks the screen first: if the prompt changed, nothing is sent.
For yes/no prompts, **Enter** accepts and **Esc** rejects after the same recheck;
**←**/**→** move between requests. Other keys go to the open agent’s terminal.
Questions can be answered with the keyboard; extension questions keep their
suggestions, reply field and **Send**/**Decline** controls. Arrows move between
waiting requests. **Open in Pitwall** opens the complete terminal or inbox.

![Expanded approval in dark mode](images/attention/attention-approval-dark.png)
![Expanded approval in light mode](images/attention/attention-approval-light.png)

Use **More context** to show more terminal rows and **Less context** to return.
Resize an edge or corner, or pick a size preset; the card remembers its size
and position. Collapse it to return to the small indicator.

![Expanded question in dark mode](images/attention/attention-question-dark.png)
![Expanded question in light mode](images/attention/attention-question-light.png)

The control disappears when nothing is waiting or Pitwall comes forward.
Turn it off with **Floating prompts** in Settings → General
([`general.floatingPrompts`](settings.md#general-floatingprompts)).

# Accounts usage and API-equivalent cost

Settings → Accounts combines recorded Claude Code and Codex usage across the
local default login and configured accounts. Select a rolling 5-hour, 24-hour
or 7-day window. Refresh rereads changed logs in the background; normal reads
are cached for one minute. No credentials or provider billing APIs are read.

The total counts fresh input, output, cached input and cache creation. Each
model has the same breakdown. Canonical paths deduplicate shared folders;
Claude message/request IDs and Codex session/turn cumulative counters deduplicate
repeated replies and copied records. More complete streamed counts replace
partial counts. Future-dated records are excluded. Only current accounts enter
the combined report, even when parsed records remain cached.

The dollar amount estimates the Standard API token equivalent of recorded use,
not subscription charges, a bill or the cost of using a particular login.
Published rates are a checked-in snapshot in
`pitwall-core/src/usage/pricing.rs`, with the checked date and links shown in
the page. Sources:

- [OpenAI API pricing](https://developers.openai.com/api/docs/pricing)
- [Claude API pricing](https://platform.claude.com/docs/en/about-claude/pricing)
- [Historical Codex model rates](https://developers.openai.com/api/docs/models/gpt-5.2-codex)

Prices apply per recorded request before aggregation, including published
long-context thresholds and separate cache read/write rates. Explicit Claude
1-hour and OpenAI 12-hour cache writes use their retention rates; unspecified
writes use default retention. Codex cached input is subtracted from its total
input before fresh-input pricing. Reasoning tokens included in output are not
charged again.

Unknown model names, missing model metadata and unsupported token components
are unpriced, never assumed free. Their tokens still appear in totals and the
page identifies excluded tokens; a partial estimate says “At least”, and an
entirely unpriced window says “Unpriced”. Dated snapshots use an exact known
base model; unknown model families do not inherit a guessed rate.

This estimate excludes tool fees, taxes, regional pricing, speed tiers and
other adjustments. It reflects available local logs and current snapshot rates,
not historical invoices. Removed or unavailable logs cannot contribute usage.

## Profile view

The report shows profile cards containing Claude/Codex logos, readable model
names, token totals, cache breakdowns and API estimates. Each model's bar is
explicitly its share of that profile's tokens, not a plan quota or provider
limit. The combined totals above the cards still count each reply once.

Attribution follows the current project/profile configuration. When a log
records its working folder (Claude assistant records and Codex session/turn
metadata), the longest matching configured project path determines its
profile. Nested projects without a profile appear under “No profile”. Path
components are matched, so a sibling folder cannot inherit an unrelated
project's profile.

Without matching project metadata, the report uses profiles' current tool
account picks. An omitted, Default or invalid pick means the tool's default
login. A record belonging to several profile account aliases appears once in
“Shared profiles”, labelled with those profiles; unmatched accounts appear
under “No profile”. Shared folders and copied reply IDs are deduplicated before
attribution. Profile amounts therefore add up to the combined totals without
assigning ambiguous shared activity to an arbitrary profile.

This is current attribution of available logs, not a historical audit of which
profile was selected at the time. Changing project assignments or profile
account picks changes the grouping after refresh.

# Customizable bars

Users can add, place, hide and order items in Pitwall’s top and bottom bars.
Choices belong to the user, across spaces and windows. Existing useful controls
and extension visibility remain the default. Window and space navigation stays
at the top. Settings → Appearance and item context menus expose native controls;
no drag gesture is required.

Optional account usage items identify a provider and account. Usage comes from
existing local records: each recorded limit keeps its own window, percentage,
reset and freshness; token totals never imply a plan allowance. Loading,
unavailable and stale data are explicit. No authentication changes or external
account probes are introduced.

Claude’s documented status line can report actual plan limits separately from
tokens: `rate_limits.five_hour` and `rate_limits.seven_day`, with
`used_percentage` and `resets_at`, independently optional after the first reply.
See [Claude status line rate limits](https://code.claude.com/docs/en/statusline#rate-limit-usage).
Capturing this feed must preserve custom status lines and user configuration;
until an account has real captured telemetry its plan limits are unavailable.

# Supervised local HTTPS (implementation draft)

This additive host API is for the release after 0.9.1. A guest using it must pin
that public SDK/host commit and declare its real minimum host version. Older
components keep working; signed Agention4.0 and Windows0.9.1 are unchanged.

## Ownership and flow

`settings.open-permission(name)` focuses a native review for one declared,
available permission. It never grants access. Allow/Refuse/Cancel are host-owned.
The usual update restart policy lives under Manage; active stale-agent warnings
remain visible above Setup.

`programs.prepare-local-https(name, port, origin-setting, listen-setting)`
starts host-owned preparation. Observe `programs.local-https-status(name)` after
`programs.is-local-https-event` identifies the reserved ProgramChanged marker.
There is no new Event variant, preserving existing component layouts. Status
contains phase, canonical localhost origin/listener, public CA fingerprint and
a bounded human-readable error, never private keys or browser credentials. The host validates the
program name, loopback port, declared URL/text setting schemas, extension state
and Programs grant. A native approval binds the extension, process name, port,
public CA fingerprint, exact trust action, and proposed connection changes.

When switching from an existing server, create/select a separate local connection:
retain the old server and its secure key; do not send that key to a fresh server.
Do not let a component directly set grant-bearing URL/listener settings. Browser
first-sign-in and API-key creation still use upstream authentication, without
cookie transfer, passkey bypass or credential database inspection.

## Keys and process lifecycle

Each extension gets its own fresh local CA and distinct localhost leaf key.
Host-owned `extension-data/<id>/server-tls/` contains `ca.pem`, `ca-key.pem`,
`cert.pem`, `key.pem` and a versioned receipt. It is outside `files/Root::Data`.
Private keys never enter WIT, component memory, Debug, logs or saved tile state.
The included server receives only fixed `{data}/server-tls/cert.pem` and
`{data}/server-tls/key.pem` argv references through its approved native command.

Certificate preparation must reject symlinks, bound reads, validate the receipt,
use a private temporary directory and atomic promotion, and preserve the database.
Generation/renewal must never overwrite identity while a process uses it. The
host rechecks current/prior supervisor settlement after native consent and blocks
new or previously approved native starts until mutation and UI publication finish.
Stop stays available. Command binding uses the same canonical data/argv expansion
as Programs, including Windows separators. A
partial, expired or changed identity produces a repair step rather than silently
trusting new bytes. Removing trust must use the exact recorded CA fingerprint.

## Request trust

HttpFetcher authority is host-only, tied to the extension's approved program,
exact `https://localhost:<port>` origin and currently owned supervised process.
An occupied external listener gets no authority. Every send/redirect rechecks
live reach. Stopping/revoking/removing the process removes active authority.

Use rustls chain, validity and hostname checks, adding this public CA only for
that exact origin. Public internet requests retain normal Mozilla roots. No
accept-invalid switch, global root replacement, custom wildcard verifier, HTTP
downgrade or arbitrary component-supplied CA path is allowed. Browser X.509 trust
cannot encode a TCP port; the exact-port restriction is enforced by HttpFetcher.

## Agent and browser trust

Upstream Agention0.9's bridge is Node, not Python. Its pinned plugin explicitly
forwards `NODE_EXTRA_CA_CERTS`, and its TLS tests exercise that public-CA path:
[general-api](https://github.com/WayfarerLabs/agention/blob/v0.9.0/apps/bridge/src/general-api.ts),
[stdio tests](https://github.com/WayfarerLabs/agention/blob/v0.9.0/apps/bridge/src/stdio.test.ts),
[plugin](https://github.com/WayfarerLabs/agention/blob/v0.9.0/out/codex-plugin/.mcp.json).

`NODE_EXTRA_CA_CERTS` remains reserved from manifest/WASM env writes. Only the
native approved setup can add a public-CA path to new agents, after agents.env
permission, project selection and matching origin checks. Existing agents need
an explicit restart after changing this environment. Preserve inherited extra
roots rather than silently replacing an operator's existing CA bundle. Only
validated public certificate blocks are copied into the host-owned cache; private
PEM blocks are not copied. Remote agent processes receive no host-local CA path.
A changed CA fingerprint makes the affected local agent setup stale.

Native consent is recorded before the OS operation, so even a partial failure
remains reviewable/removable in Manage without a selected local connection. A
saved approval receipt alone is insufficient on restart: the native backend
independently verifies current user-store trust before resuming. Denied, removed
or expired trust requires visible review again. Every resumed HTTP authority
still starts inactive until an owned process runs with the reviewed TLS argv.

Browser trust needs a separate, explicit operator decision. macOS has user
Keychain trust settings ([Apple implementation](https://github.com/apple-oss-distributions/Security/blob/main/SecurityTool/macOS/security.c));
Windows uses the current-user Root store through CryptoAPI, with an exact DER
comparison before adding and normal SSL/localhost chain-policy verification.
It does not invoke certutil.
Do not use system-wide/admin stores or sudo as a default. Linux browser/NSS
support must be detected and verified; system trust alone cannot imply every
browser trusts the CA ([Firefox documentation](https://support.mozilla.org/en-US/kb/setting-certificate-authorities-firefox)).
Unsupported or unfinished trust stays a visible wizard step, with an existing
public-HTTPS alternative. No development test changes trust on the operator's OS.

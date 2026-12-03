# Program downloads: core installer

Part of plan item 8a a5 and [Programs](services.md#132-a-programs-the-component-starts).
The core installer exists independently of the WIT and app wiring. It does not
run a program or grant permission; the host supplies those boundaries.

`pitwall_core::extensions::downloads` exposes `Request`, `Unpack`, `Installed`,
`Fetcher`, `check_pattern`, `permits` and `download`.

- `programs.downloads` patterns name an exact HTTPS origin; `*` is allowed only
  in the path or query. URL parsing normalizes the origin, including ports.
  User/password URLs, fragments and backslashes are refused.
- The host checks the live programs grant, limits concurrent tasks, and supplies
  a bounded HTTP client without credentials, cookies or proxy settings. Every
  redirect target must also match a declared pattern. A download from a release
  host that redirects to a CDN therefore needs both patterns.
- The component supplies a SHA-256 pinned in its code. The hash is checked before
  any staging or destination is created. The preview limit is 50 MiB downloaded,
  50 MiB unpacked for multi-file archives, and 5,000 files. A hash-pinned single gzip executable may expand to 128 MiB for private native runtimes.
- `none` and `gzip` install one file and mark it executable. `zip` and `tar-gz`
  install a directory, preserving executable bits but no ownership, set-id bits
  or other archive modes. The strict ZIP reader is shared with tile packages;
  the bounded tar reader is shared with npm installs, without npm's prefix or
  skipped source folders. ZIP64, encrypted ZIPs and unsupported archive forms
  remain refused.
- The destination is a new path relative to the extension's private data folder.
  Existing paths, symbolic-link parents, traversal, absolute paths, links,
  devices, pipes, duplicate files and ambiguous Windows names are refused.
  Downloads never replace existing data: an update should choose a new version's
  path and use the program lifecycle/update flow.
- The installer stages privately and publishes with an atomic rename that
  refuses replacement on macOS, Linux and Windows. A hash mismatch or archive
  failure leaves no destination. The host serializes installers per extension.
- `Fetcher::still_allowed` is checked before and after fetching, after unpacking
  and before publication. Turning off or revoking the extension can cancel a
  late download without publishing its staged files. The host also rechecks
  permission before any later program execution.

Tests live in `extensions/downloads/tests.rs`: exact-origin patterns, wrong
hash/unlisted URL with no installation, all four formats, path traversal,
links/special files, duplicate names, damaged gzip trailers, decompression
limits, symlink parents, executable bits and cancellation before publication.
`platform::publish` separately tests atomic refusal to replace files and folders.
Existing npm and package tests cover the shared readers as well.

WIT tasks/events, the real HTTP adapter, the harness facade, Activity and public
SDK docs are completed with Programs; this core helper alone does not finish a5.

# Pitwall extensions

The list of tiles Pitwall's Settings → Extensions → Browse shows. Each
extension is one file in `extensions/`, changed by pull request. Packages
stay on their authors' GitHub releases; this repository pins each by its
SHA-256 and the author's signature.

Listing is not endorsement. **Verified** means a maintainer read that
version's source, rebuilt it to the same component and signed a review.

## Signing keys

An operator creates encrypted Pitwall keys with
`pitwall catalog setup --directory <new-private-directory>` outside this repository.
The command prompts for a password twice; headless use requires
`PITWALL_SIGN_PASSWORD`. Keep `.key` files and their password private. Public
`.pub` files contain the publisher, current/next catalog and review trust keys.

Use `publisher.key` with `pitwall extension sign --key`. The publish workflow
uses `index-current.key` as `INDEX_KEY` and its password as `INDEX_KEY_PASSWORD`;
keep `index-next.key` separate for rotation. Maintainers sign reviews with
`review.key`. `pitwall-index` accepts the existing role-specific password
variables, with `PITWALL_SIGN_PASSWORD` as fallback.

## Submitting

1. Release your tile on GitHub: the `.pwtile` (`pitwall extension pack`)
   and its `.pwsig` (`pitwall extension sign`) as assets.
2. Run `pitwall extension publish <file>.pwtile --repository <url> --author <handle> --github <login> --category <id>`.
   It writes `extensions/<id>.toml` (and `authors/<handle>.toml` the first
   time) and prints a link that opens a pull request here with them.
3. The `check` workflow downloads your release and checks it: the
   SHA-256, your signature, the package rules, a licence, and that each
   tile starts headless with no permissions. Fix what it reports.
4. A maintainer merges a new extension after a light look (the name isn't
   misleading or someone else's, a licence is there). An update by you
   that changes no permission, host or key is merged by the bot.

## Withdrawing and reporting

- Set `yanked = true` on a version to withdraw it: it isn't offered for
  new installs or updates; installed copies keep working.
- To report a problem with an extension, use "Report a problem" on its
  page in Pitwall, or open a "Report an extension" issue here. Security
  problems: see SECURITY.md.

## Files

- `extensions/<id>.toml`: id, author, repository, categories, licence,
  `[[versions]]` (version, url, sha256, commit, world, pitwall, yanked).
- `authors/<handle>.toml`: handle, GitHub login, public keys, contact.
- `maintainers.toml`: who reviews, with their review keys.
- `categories.toml`: the fixed list (it changes with Pitwall).
- `blocked.toml`: takedowns, by maintainers.
- `dist/v1/`: built and signed by the `publish` workflow. Never edited by
  hand.

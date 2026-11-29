# Catalog signing handoff

The 0.9 candidate has unsigned extension packages. Publishing is a separate
step: the catalog needs trusted public keys in Pitwall and a signing key in
its protected publishing environment. At this checkpoint neither is configured.

These commands are for the operator to run. The
[extension-authoring skill](../../../sdk/pitwall-extension/skills/pitwall-extension-authoring/SKILL.md)
reserves production signing and private-key access to the operator. The agent
may handle public keys, signed packages and signatures. No private key belongs
in this repository or a chat message.

## Create the identities

Install Minisign from its [official project](https://jedisct1.github.io/minisign/).
Generate the keys offline after installing the tool. Minisign prompts for a passphrase and
writes separate public and encrypted secret files. Keep backups; retain the
next catalog key offline. The maintainer review key stays outside CI.

```sh
signing_dir="$HOME/.config/pitwall-signing"
install -d -m 700 "$signing_dir"
minisign -G -p "$signing_dir/publisher.pub" -s "$signing_dir/publisher.key"
minisign -G -p "$signing_dir/index-current.pub" -s "$signing_dir/index-current.key"
minisign -G -p "$signing_dir/index-next.pub" -s "$signing_dir/index-next.key"
minisign -G -p "$signing_dir/review.pub" -s "$signing_dir/review.key"
```

The publisher signs extension packages. The current catalog key signs the
published index; the next key supports rotation. A review key signs individual
Verified statements only after the review and reproducible-component check.
The keys have separate roles and custody. Existing platform app-signing
material does not configure this catalog.

Provide the four `.pub` files or their second lines to pin the public keys:

- Catalog current/next: `OFFICIAL_INDEX_KEYS` in
  `crates/pitwall-core/src/extensions/index.rs`.
- Review: `OFFICIAL_REVIEW_KEYS` there and `maintainers.toml` in the index.
- Publisher: `authors/pitwalls.toml` in the index, created with the first
  `pitwall extension publish` entry.

## Configure catalog publication

Restrict the `pitwalls/pitwall-extensions` repository's `index` environment to
the `main` branch before storing its current signing key. The operator can
then upload the encrypted key without copying its contents into a command:

```sh
gh secret set INDEX_KEY --repo pitwalls/pitwall-extensions --env index \
  < "$signing_dir/index-current.key"
gh secret set INDEX_KEY_PASSWORD --repo pitwalls/pitwall-extensions --env index
```

The second command prompts for the passphrase. Keep publisher, next and review
private keys out of CI. Pin the workflows' `pitwall-index` tool to the final
matching runtime commit, then dispatch `publish`. Verify the signed files at
`https://pitwalls.github.io/pitwall-extensions/v1/` with a candidate that has
the public catalog keys pinned. An empty index is a valid first deployment.

## Sign the checked packages

Use the exact 0.9 candidate CLI and the final package directory supplied with
its commit and SHA-256 manifest. From that directory:

```sh
pitwall extension sign c4-0.1.0.pwtile --key "$signing_dir/publisher.key"
pitwall extension sign notes-0.1.0.pwtile --key "$signing_dir/publisher.key"
pitwall extension sign agention-3.0.0.pwtile --key "$signing_dir/publisher.key"
```

Return the `.minisig` files with their matching packages. Release URLs and
index entries can then be prepared and checked. Do not announce a production
catalog install until the real signed deployment and matching released host
have been exercised. Local fixtures and unsigned installs are separate evidence.

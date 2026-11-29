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

Use the matching 0.9 candidate CLI. No separate signing tool is required.
The destination must be a new directory outside every repository:

```sh
signing_dir="$HOME/.config/pitwall-signing"
pitwall catalog setup --directory "$signing_dir"
```

Pitwall prompts for a nonempty password and confirmation, then creates four
encrypted `.key` files and four `.pub` files. Back them up securely. Keep
the next catalog key and review key outside CI. For unattended operation,
`PITWALL_SIGN_PASSWORD` supplies the password through your secret store.

The publisher signs extension packages. The current catalog key signs the
published index; the next key supports rotation. A review key signs individual
Verified statements only after the review and reproducible-component check.
The keys have separate roles and custody. Existing platform app-signing
material does not configure this catalog.

Provide the four `.pub` files or their `pwp1:` public key strings to pin the public keys:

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

Return the `.pwsig` files with their matching packages. Release URLs and
index entries can then be prepared and checked. Do not announce a production
catalog install until the real signed deployment and matching released host
have been exercised. Local fixtures and unsigned installs are separate evidence.

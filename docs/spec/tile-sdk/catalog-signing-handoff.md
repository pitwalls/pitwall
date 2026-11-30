# Catalog signing handoff

The 0.9 candidate has publisher-signed first-party packages staged in draft
releases. Publishing is a separate step: the catalog needs trusted public keys in Pitwall and a signing key in
its protected publishing environment. The operator has provisioned the public
identities below. The protected environment is configured and the first empty
signed catalog deployment is verified; activation still requires public package
releases and a matching released host exercised through Browse.

## Provisioned public identities

These are SHA-256 fingerprints of the 32-byte public keys, provisioned on
2026-11-30. Only public material is recorded here. The runtime pins the two
catalog roots and the independent review root; the catalog repository records
the publisher and review identities under the `pitwalls` handle.

| Role | Public-key fingerprint |
| --- | --- |
| Publisher | `79f13a6936a890901c662abe9a8f5645e988e3f387aeb5ad3d6b2c7018035748` |
| Catalog current | `d16133079ce1d5d184268472edab68bac79685fe01c15f177d9746e3483ce00b` |
| Catalog next | `9e29fd99272049b3123793b6ae85d6434cbdd88cad5498a33adac4fe7be31843` |
| Review | `97f20024f98623936887e49840af997d52407b2a5e63e1912fb4d7ccd2a7b4d4` |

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

## First deployment receipt

[Catalog identities PR #3](https://github.com/pitwalls/pitwall-extensions/pull/3)
merged at `9d072d640d666f41f2bcefc1a5a09a866b0adb14`.
[Publishing run 46396923269](https://github.com/pitwalls/pitwall-extensions/actions/runs/46396923269)
succeeded using the current catalog identity in the protected, main-only `index`
environment. The downloaded `index.json` and `blocked.json` both pass the runtime's
signature verification against current fingerprint
`d16133079ce1d5d184268472edab68bac79685fe01c15f177d9746e3483ce00b`.
The strict parsers accept both payloads; the index contains zero extensions.
[Release verification](release-verification.md#catalog-activation-evidence-2026-11-30)
records all four downloaded public-artifact hashes and the exact verifier source.
The operator has since signed all three first-party packages; their signatures
and staged draft assets pass the publisher and SHA-256 checks. This receipt does
not claim a released-host Browse/install check or public first-party listings.

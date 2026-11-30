# Built-in extension and catalog signing

Owner decision, 2026-11-30: replace the external Minisign setup and its
libraries/format with signing built into Pitwall. This revises packaging
6.2 and marketplace 7.1 before activation of the production catalog. Track
implementation only in [plan.md](plan.md), item 8s.

## User behavior

`pitwall catalog setup --directory <new-directory>` creates publisher,
current-index, next-index and review identities locally. It requires a new
directory outside the repository, never overwrites an identity, and prompts
for a nonempty password twice. `PITWALL_SIGN_PASSWORD` supports unattended
operation. Output contains paths, public keys/fingerprints and next commands;
it never contains private keys or passwords. All key pairs are staged in a
private directory before exclusive publication; failure removes the stage.

`pitwall extension sign <package> --key <publisher.key>` signs a checked
package; `PITWALL_SIGN_KEY` is the explicit environment alternative. There
is no implicit search for production private keys. It writes `<package>.pwsig`.
`pitwall-index build` and `review` use the same encrypted-key reader and
signature implementation. Existing index/review password environment names
remain supported by the index tool.

Only the operator creates or handles production private keys. Agent tests
use temporary fixture identities. Current-index private material may be
uploaded to the protected `index` environment; publisher, next and review
private keys remain outside CI. Public keys are safe to commit and pin.

## Architecture and trust

`pitwall-core::extensions::signing` owns cryptography and strict formats;
the CLI owns prompts and keyset creation; the index tool owns publication.
Use `ring`'s standard Ed25519 implementation, already in the dependency
tree. Do not implement cryptographic primitives. Keep private-key data out
of `Debug` and normal serialization and clear transient secret buffers.

Public keys are version-prefixed `pwp1:` strings containing canonical
base64 of the 32-byte Ed25519 public key. Fingerprints use SHA-256 of the
public key. Signature envelopes are bounded, strict versioned JSON with
the public key, purpose and signature. Unknown fields/versions, invalid
encodings/lengths and noncanonical key strings are refused.

Signing covers an unambiguous versioned context, purpose and exact payload
bytes. The four purposes are package, index, blocked and review. Each
verifier supplies the expected purpose; the envelope cannot choose it.
The implementation's typed envelope and context construction define the
wire encoding and must remain covered by fixed-format tests.

Package verification can return an embedded key to show on first install;
this does not establish trust. Updates still compare the complete public
key with the installed publisher. Catalog, blocked-list and review
verification require explicitly trusted public keys. An embedded key can
never expand that trusted set. Existing size limits, freshness and
anti-rollback checks remain in force.

Private-key envelopes contain encrypted Ed25519 PKCS#8 material. Derive a
256-bit encryption key using PBKDF2-HMAC-SHA256 with 600,000 iterations and
a fresh random 16-byte salt. Encrypt with AES-256-GCM and a fresh random
12-byte nonce; authenticate the envelope's fixed format/context. Fix and
validate the algorithm/version and KDF parameters before doing work;
malformed data cannot request arbitrary resource use. Enforce bounded
input/password lengths. Empty passwords, failed authentication, invalid
PKCS#8 and mismatched public keys are errors. Use OS randomness and
restrict key-directory/file access through platform helpers.

## Transition and verification

The official catalog's public roots are provisioned in the runtime and the
[signing handoff](catalog-signing-handoff.md). This alone does not activate
the catalog or verify a production installation. Switch all package readers/writers, catalog downloads,
fixtures, workflows and docs together. Old preview `.minisig` files and
Minisign public keys are not the new format; authors sign their packages
again with Pitwall. Do not silently downgrade to unsigned installation.
This change covers extension/catalog signing; desktop installer/update
signing is a separate release mechanism.

Acceptance requires successful package signing/install/update and index
build/fetch/review using fixture identities, plus rejection of changed
payloads, wrong or untrusted keys, swapped purposes, wrong passwords,
modified encrypted envelopes, unsupported versions/algorithms and
oversized/malformed input. Keyset setup must refuse existing paths and
symlinks, avoid partial keysets on failure, and preserve private access.
Use an independent Ed25519 reference vector alongside round-trip tests.
Remove Minisign dependencies from the extension path, regenerate CLI
reference docs, and pass public website builds/link checks.

The operator's identities and protected publishing environment are provisioned,
and the first empty signed catalog deployment passes runtime signature and parser
checks; see [release verification](release-verification.md#catalog-activation-evidence-2026-11-30).
Production activation still requires public signed packages, pinned public keys in a
matching released runtime and a clean-profile Browse/install check.

## Implementation references

- [RFC 8032 test vectors](https://www.rfc-editor.org/rfc/rfc8032#section-7.1), including the public test seed used for the fixed framed-envelope regression.
- [`ring` Ed25519 key pairs](https://docs.rs/ring/0.17.14/ring/signature/struct.Ed25519KeyPair.html), [PBKDF2](https://docs.rs/ring/0.17.14/ring/pbkdf2/index.html), and [AEAD](https://docs.rs/ring/0.17.14/ring/aead/struct.LessSafeKey.html).
- [Windows owner and DACL updates](https://learn.microsoft.com/en-us/windows/win32/api/aclapi/nf-aclapi-setnamedsecurityinfow).
- [Apple filesystem permissions and ACLs](https://developer.apple.com/library/archive/documentation/FileManagement/Conceptual/FileSystemProgrammingGuide/FileSystemDetails/FileSystemDetails.html): inherited allow rules require clearing ACLs before creating key files; mode bits alone are insufficient. macOS setup also rejects volumes that ignore ownership.

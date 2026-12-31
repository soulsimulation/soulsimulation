# Auth

Signed-in actions (creating a world, owning Souls, approving an agent, god pairing) use [Clerk](https://clerk.com).
Viewing a world never needs an account. Locally, and on the loopback-only `staging` stage, worlds use dev auth
(local names, no provider).

## Clerk setup

Use a Clerk **production** instance whose Frontend API is served from your own domain; the server refuses test keys.
From the Clerk dashboard you need three public values and no secret key:

| Setting | Value |
|---|---|
| `CLERK_PUBLISHABLE_KEY` | The instance's `pk_live_...` key |
| `CLERK_ISSUER_URL` | The Frontend API origin, `https://<clerk domain>`, with no path |
| `CLERK_AUTHORIZED_PARTIES` | Comma-separated origins allowed to use sessions, e.g. `https://soul.game` |

Add the site's origin to the instance's allowed origins in the dashboard. Put the three lines in an env file on the
production host, root:simworlds 0640 (the stages read `/etc/sim-worlds/production-auth.env`, named by `--auth-env` in
each stage's settings file). Never commit it or print it in logs. The new engine's directory and origin take the same
public values in their own settings ([install](../../v2/docs/runbook/install.md#after-the-install-the-owners-steps)).

## How the stages use it

The world launcher takes the file with `--auth-env <file>` (or `SIM_AUTH_ENV_FILE`) and `--public-origin <origin>`,
which must be one of the authorized parties. The launcher itself reads only the publishable key and issuer. The check of a
person's session runs in a child process that loads the file by path (`node --env-file`).

Without `--auth-env` the launcher uses dev auth. With Clerk, `POST /__sim/worlds` needs the creator's session token,
dev tokens are refused, and the new world is owned by that account from birth.

## Session checks

The launcher's session check (`verify-session.mjs`, with `clerk-session.mjs`) refuses Clerk mode unless:

- `CLERK_ISSUER_URL` is an `https` origin and the publishable key is `pk_live_` and encodes that same host;
- `ACCOUNT_REGISTRY_PATH` is absolute;
- `CLERK_AUTHORIZED_PARTIES` is non-empty, holds only bare origins (`http` only for localhost), and includes the
  origin of `PUBLIC_URL`.

Each session token is verified against the issuer's JWKS (`<issuer>/.well-known/jwks.json`): RS256 only, the
configured issuer, the claims `sub`, `exp`, `iat`, `nbf`, `sid` and `azp` all present, and `azp` one of the authorized
parties. An email address or provider subject sent by a caller is never enough on its own. New accounts have ordinary
rights; there is no email-based admin role and no merging of accounts across providers.

The launcher checks a creator's session in a child process per check (`creator-auth.mjs`), with the auth env file by
path and the token on stdin. That child is `verify-session.mjs`, which runs the checks above and the registry binding
with the launcher's own code (`clerk-session.mjs`). A JWKS it cannot
fetch or read refuses every token.

## The account registry

There are two, each a SQLite file that maps an exact `(issuer, subject)` pair to a random `acct_<uuid>` id. Provider ids
never become world owner ids.

- **The directory's** (`/var/lib/souls/directory/accounts.sqlite`, `v2/crates/directoryd/src/accounts/store.rs`) holds
  the accounts that own the new engine's worlds and Souls. One program owns it and holds its lock; worlds see only an
  account's random principal id. Its backup and restore: [restore the stores](../../v2/docs/runbook/restore-stores.md).
- **The launcher's** (`<data>/accounts.sqlite`) is the one its own session check binds to. `BEGIN IMMEDIATE`, a unique
  binding and WAL with `synchronous=FULL` serialise writes. A sign-in for an existing account is a plain read and takes no
  write lock.

Back a registry up with SQLite's online backup API (both backups do), never by copying only the live main
file. Keep it through every release and rollback: losing or replacing it orphans every account's worlds and Souls.

## In the browser

The page reads the auth settings from the world's `/v1/config`. `authenticationOrigin` is the origin of the configured
`PUBLIC_URL`; only that exact origin mounts Clerk. Any other host (a preview, loopback) gets unsigned viewing of the
same world, and account actions link to the canonical world URL. Once signed in, the page exchanges the Clerk session
token at `/v1/account/session` for the opaque account id and checks that the returned issuer and subject match the
current Clerk session.

An anonymous visitor never loads Clerk: one page load and no request to the provider. A world page loads Clerk only when
`worldClerkNow` in `apps/web/src/account/auth-ui.ts` says so: Clerk's own redirect parameters are in the address, the fragment is
a sign-in step (`#approve/…`, `#godpair/…`, `#join`, `#pair/…` or any tab but watching or a Soul link), the
`__client_uat` cookie is above 0, or the person asked to sign in on this tab in the last ten minutes. The inline script
`clerk-presync` in `apps/web/index.html` is the same rule in plain JavaScript, and `clerk-presync.test.ts` checks that the
two agree.

soul.game is the Clerk primary (`clerk.soul.game`). The launcher and the page can still run as a Clerk satellite of
another primary (`--clerk-satellite`, `--clerk-sign-in-url`, `--clerk-legacy-satellites`); soul.game sets none of them.
Never replace the issuer with a satellite's Frontend API host name: account identities are bound to the issuer and
subject.

## Site owners

The health page `/__sim/health` shows its data to loopback requests and to signed-in accounts listed in
`SIM_SITE_OWNERS` (comma-separated account ids) in the launcher's environment.

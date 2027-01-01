# Read-only OAuth and personal access tokens

Use https://wfsim.app as the origin. Send `Authorization: Bearer <token>`
on every API read. Session cookies are ignored. Public OAuth and v1 routes
allow CORS from any origin with `authorization, content-type` and return
`Cache-Control: no-store`. Use fetch with credentials omitted.

| Scope | GET | Owner data |
| --- | --- | --- |
| `identity:read` | `/api/v1/me` | Pairwise `sub`, username, display name, named status, profile ID only when named, contributor rank and developer honors |
| `contribution:read` | `/api/v1/contribution` | Summary, ranks and devices including labels and six-character IDs |
| `contribution:read` | `/api/v1/contribution/ledger` | Hourly points within ownership intervals, with the account ledger’s optional UTC `from=YYYY-MM-DDTHH` or `from=` for all history |

Invalid, expired or revoked credentials return 401. Missing scope returns
403 with `reason: insufficient_scope`. The ledger requires the library (503
when unavailable). There are no write scopes. The subject derives from an
HMAC over the client ID and account, with a shared namespace for personal
tokens. Keep the data private even when the owner has a public profile.
Email, login subjects, internal account IDs and billing secrets stay private.

## Authorization code with PKCE

1. Generate a fresh verifier (43–128 unreserved ASCII characters) and random
   state. Listen on a local port or use a registered callback URL. Open
   `/oauth/authorize` in the browser with URL-encoded `response_type=code`,
   `client_id`, `redirect_uri`, space-separated `scope`, `state`,
   `code_challenge_method=S256` and `code_challenge` (unpadded base64url of
   the verifier’s SHA-256 digest). The registered clients `simfleet` and
   `sim_dcstat` accept HTTP loopback callbacks on 127.0.0.1 or localhost with
   an explicit port and no fragment; `sim_dcstat` also accepts the exact
   callback `https://dc.jiuuvd.cn/contributors`.
2. WFSim handles sign-in and consent. Validate returned state before using
   the code. Cancellation returns `error=access_denied`.
3. Within 60 seconds POST `grant_type=authorization_code`, `code`,
   `code_verifier`, `client_id` and the identical `redirect_uri` to
   `/api/oauth/token` as JSON or form-urlencoded data. Each code works once.
   The response includes `access_token`, `token_type`, `expires_in` (seconds)
   and `scope`. Tokens last 30 days. Repeat consent to obtain another.
4. POST the token as `token` or Bearer authorization to `/api/oauth/revoke`
   to disconnect that token. Revocation is idempotent.

For verification, submit the project homepage, description, requested scopes
and exact callbacks or loopback requirement for maintainer review. Maintainers
assign a unique client ID in `OAUTH_CLIENTS` in `worker/oauth.js`. Public
client IDs identify registrations. Only approve flows you started yourself.

## Personal access tokens

In [/account](https://wfsim.app/account#oauth-access), name the token, select
the minimum scopes and choose an expiry. Copy it once into secure storage.
The limit is 20 active tokens per account, with 1–365 days of validity
(default 90). Never put a token in URLs or logs.

Account settings and downloads expose active grant and personal token
metadata. Grant scopes combine approvals, while each token carries only
its approved scopes. Revoking an app invalidates all its tokens and pending
codes. WFSim stores only hashes of credentials. Account deletion cascades
to grants, tokens and codes.

## Public feeds (no authorization required)

Third-party statistics, monitoring and board tools can read WFSim’s public
CDN feeds directly with `Access-Control-Allow-Origin: *` and no token:

| URL | Contents |
| --- | --- |
| `https://cdn.wfsim.app/stats/contributors.json` | Ten-minute snapshot of all contributors with >= 1 point across `all`, `recent`, `week` and `last_week` rankings, named profiles, daily-rotating anonymous keys, ranks, merit and pool totals |
| `https://cdn.wfsim.app/stats/tally.json` | Minute-level volunteer vs official score totals, hourly throughput and active computing device count |
| `https://cdn.wfsim.app/demand.json` | Live compute queue, category demand and starvation signal |
| `https://cdn.wfsim.app/work.json` | Public volunteer work availability signal |
| `https://cdn.wfsim.app/board.meta.json` | Published leaderboard index (`board/<weapon>.json` for each weapon) |
| `https://wfsim.app/release.json` | Current site and engine release metadata |

Follow the public statistics boundaries in [ACCOUNTS.md](ACCOUNTS.md): never
stitch anonymous rows across UTC days, and stop updating/hide personal curves
when a contributor switches back to anonymous.

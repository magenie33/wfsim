# Accounts

An account stores a person's own things beyond one browser and permits build
recommendations. Building, simulation, solving and reading the library remain
available without signing in.

## The model

**AN ACCOUNT IS A UUID, reached through four SLOTS**: Google, Discord, GitHub,
and an email address with a password — the first-party way in. At most one of
each. So there are two ways to sign in: a third party in one click, or an
address and its password.

**MAIL GOES OUT ONLY TO PROVE AN ADDRESS** — to register one, to link one, to
reset its password. Signing in with a password sends nothing. No account exists
until a registration's code comes back, so an address nobody proved never
becomes an account.

| rule | where it is held |
| --- | --- |
| a slot is `(provider, subject)`: the provider's own id for the person; for email, the address lowercased | `identities` primary key |
| one slot per provider per account | `UNIQUE (account, provider)` |
| a slot belongs to one account at most | the primary key — so nothing can be merged by accident |
| the account lives while a slot is filled | trigger `identities_last_slot`, so every path that empties the last slot deletes the account, and by cascade its sessions and documents |
| a new account arrives with its first slot | one batch in `arrive` — no moment exists with a UUID and no way to reach it |

## Agents

**AN AGENT GETS A KEY AT ONCE, AND AN ACCOUNT ONLY WHEN ITS PERSON SAYS SO.**
`worker/agents.js` issues the key, and draws `/auth.md` and the two OAuth
metadata documents from the same constants as its endpoints.

| rule | where it is held |
| --- | --- |
| registering needs nothing, is limited per address, and returns the key once; only its hash is kept | `register`, `agent_keys.key_hash` |
| an unclaimed key nobody used for 90 days is dropped | `register` |
| a claim mails a code to the address — or, where no account holds it, a mail saying so — and answers the same either way | `claim` |
| the right code within ten minutes and five tries binds the key to the account | `claimComplete` |
| a claimed key acts for its account on `/api/cloud/*` and recommendation routes, and nowhere in billing | `agentAccount` |
| the account page lists its agents and disconnects one in a click; an agent may revoke its own key | `/api/account/agents`, `AGENT_PATHS.revoke` |
| deleting the account deletes its agents' keys; the export lists them | `ON DELETE CASCADE`, `agentsOf` |

## Volunteer devices

Volunteer CLI clients use the limited browser device-claim flow in
[`CLIENTS.md`](CLIENTS.md#browser-device-claims). Its ten-minute authorizations
live in `device_links`, in this database, with hashed approval and polling
codes. Approval invokes the existing contribution ownership rule and issues no
account bearer credential. Apply `worker/pg/accounts.sql` before publishing
the device-link routes.

## Recommendations

`worker/recommendations.js` keeps recommendations in the accounts database.
Each `(account, library identity, UTC day)` has at most one vote. The engine's
`/api/build/keys` with `kind: "build"` supplies library identities, including
riven rolls and wielder configuration. Modes and rulers share the same vote
when they use the same build. A new target must already have a stored score.

The database's UTC date determines settlement. Today's votes are pending and
may be withdrawn. Earlier votes are immutable through the API. On its first
settled day a vote contributes 1.0 popularity; each following UTC day removes
0.1, with zero on the eleventh settled day. Queries derive settlement from the
vote date, so no scheduled write can skip or duplicate it. Each settled vote
also counts as one permanent recommendation point, independently of popularity.
Recommendation points do not enter compute points, contributor rank or Merit.

| route | request and result |
| --- | --- |
| `GET /api/recommendations/heat/<weapon>` | public identity-to-popularity map, `day` and `next_settlement`; cached at most 30 seconds and never across a UTC boundary |
| `POST /api/recommendations/state` | `{identities: [...]}` (at most 200); own pending identities and permanent points |
| `POST /api/recommendations` | `{identity, day, action: "recommend"\|"withdraw", ruler?, mode?}`; `day` must match the service's current day; new targets also require their ruler and mode |
| `GET /api/account/recommendations` | own history by `filter=available\|pending\|all`, optional `weapon`, `offset` and `limit` (1–50, default 50); `count` is the filtered total, including expired recommendations |
| `GET /api/account/recommendations/votes` | own vote dates and current weights for `identity`, optional exclusive `before` date and `limit` (1–100, default 100) |

Cookie-authenticated writes require same-origin JSON. Claimed bearer keys act
for the same account and share its daily allowance. Unclaimed keys cannot
vote. Browser clients may use bearer-authenticated CORS requests; cross-origin
cookie credentials are not enabled. Writes are idempotent; the explicit day prevents a retry after midnight
from casting or withdrawing a different day's vote. Streaming request bodies
are bounded at 10,000 bytes. `RECOMMENDATION_LIMIT` allows 120 requests per
minute for each account and address, with `429` and `Retry-After: 60` on excess.

The account export includes vote dates and target records. Deleting an account
deletes its votes and their popularity contribution by cascade. Public heat
contains no account or device identifiers. Apply `worker/pg/accounts.sql`
before deploying these routes.

## Public identity

`GET /api/account/identity` returns the signed-in account's `named`, selected
`label` and eligible opaque `labels`. Same-origin JSON `POST` accepts
`{named, label}`. `none` hides the label. Other choices must be confirmed by
the cloud binding; an unavailable binding cannot prevent turning anonymous.
`contribution_choice` owns both preferences and exports them with account data.
An anonymous contribution exposes no nickname, profile link or identity label.
Public contribution names use the current account display-name rules.

The account and owner profile editor share these controls. Ranking, witness
records, delivery attribution and the cloud extension use the same preferences.
Public code renders opaque label metadata; eligibility and label definitions
belong to the private extension. Apply the additive `label` column in
`worker/pg/accounts.sql` before deploying either worker.

## Names

**EVERY ACCOUNT HAS A USERNAME**, the site's handle for it, and may have a
display name. Anything an account signs stores the account's id, so a rename
shows everywhere at once.

| rule | where it is held |
| --- | --- |
| a new account is born `user_` and six random characters | `bornUsername`, `arrive` |
| a username is 3–20 of `a-z`, `0-9`, `_`, typed in any case and kept lowercase, and unique | `USERNAME`, index `accounts_username` |
| `user_` names and a reserved list are the system's; nobody picks one | `USERNAME_BORN`, `USERNAMES_RESERVED` |
| the first change is at once; each later one waits a day after the last | `renameAfter`, `username_changed_at` |
| a name given up, or a deleted account's, is held seven days for its old owner, who may take it back | `username_holds`, `holdUsername` |
| a display name is free text, at most 32 characters, unique to nobody; empty shows the username | `profile` |
| a name says who someone is and points nowhere else: no link, contact details, offer to trade or claim to speak for WFSim, and no word from the bundled list; any handle passes, a Bilibili one included | `nameBlocked` in `worker/names.js` |
| a display name set before a rule that refuses it is kept and hidden: others see the username, and the account page says which rule (`display_name_why`) | `shownName`, `hiddenWhy`, `NAME_REASONS` |
| a display name the owner holds by hand is hidden the same way, with the reason chosen; it cannot be set again as it was, and a new name deletes the hold | `display_name_holds`, written by the paid half |

`POST /api/account/profile` `{username?, display_name?}` changes either; the
`/account` page's Profile block is the form, and the top bar shows the display
name with `@username` under it.

**THE SERVER NEVER MERGES.** An identity already on another account is refused
(`taken`), never moved. A matching email address means nothing: a Google
account whose address equals a linked email is a different slot and, signed in
first, a different account. Two accounts become one only by their owner
removing a way in from one and adding it to the other.

**Replacing a slot is an UPDATE**, not a delete and an insert: the slot is
never empty, so the last-slot trigger cannot fire half way through.

**Removing the last slot is deleting the account.** `/api/account/unlink`
refuses it with `last_slot` unless the call says `delete_account: true`, and
the panel asks for that inline — no native dialog.

**A DELETION IS ASKED FOR, AND CARRIED OUT A WEEK LATER.** An account has
value — its points are compute — so a browser left signed in is not enough to
end it: the call carries `confirm: "DELETE"` and comes from a sign-in younger
than ten minutes (`reauth_required` otherwise), every session ends, and
`accounts.delete_after` is set seven days on. Signed in again meanwhile, the
owner sees the date and may cancel (`/api/account/delete/cancel`). The daily
cron's `purgeDeleted` then ends subscriptions (one that will not end waits),
holds the name, moves the account's points to the official pool
(`points_pool`, docs/BOARD.md §"Contribution") and lets its devices go from the
next hour, so what they earn after is their own again.

Every way in ends in one function, `arrive` in `worker/accounts.js`, so no way
in can have its own idea of what linking means.

## Private exploration history

Simulator history is off by default, scoped to a browser and profile. Only
individual submissions that opt in under the same signed-in profile create
receipts. Priority on a linked device requires a registered account with a
valid session at submission. An anonymous, expired or mismatched session
can submit publicly but cannot set a preference. Automatic search uploads, public cards and legacy requests cannot
claim an account. The session determines the holder using a domain-separated
HMAC. Its key must remain available for the lifetime of the receipts.

`POST /api/account/explorations` uses the same session and origin checks as
account export. Its twenty-item pages use an exclusive `before` pair of
submission time and request ID. A `stop` request clears one preference and
`remove` deletes one private entry. Both require a matching holder. The account
export includes receipts, and final account deletion purges them. Neither a
named profile nor a public build lookup grants access. A receipt records
submission and library admission only. It confers no authorship or points.

## Calculation attribution

`accounts.profile_id` is a random public address, independent of the account
and device ids. `/user/<profile_id>` shows a named contributor's current
board builds and optimization records from the last 14 days. `/user/me`
also works for an anonymous owner. The ranking and result names link there.
After resolving the owner, `/user/me` uses the same stable `/user/<profile_id>`
address as visitors, preserving query and fragment.
Legacy `/people/` addresses resolve to the corresponding `/user/` address,
preserving the profile id, filters and fragment. User names share `user-link`
styling across the ranking and calculation records: no underline, an accent
hover state and a visible keyboard focus ring.
The profile loads identity independently of the library database, then contribution
totals and the selected record list independently. Current accepted build
verifications are the default, in ten-candidate pages. Their stored records must
match the engine's canonical build identities. Participation is independent of
curated Library membership; retired measurements remain excluded by the API.
Compact summaries reuse the compute task card and keep current co-verifiers
visible. Full build details expand inside bounded scrolling lists. Each entry
opens its exact recorded build and uses the existing share panel,
including its riven, without saving either merely by viewing or sharing history.
Their loading or failure does not hide the user card. Weapon filtering opens a
separate search panel with the site's shared localized equipment matcher;
typing filters local equipment and selecting requests that weapon's records.
The owner sees private shortcuts and their calculation or verification role on
each accepted record. Visitors see neither. Public visibility is resolved on every
request; a registered anonymous owner still sees their own profile.
The owner edits their name and attribution visibility in place. Below the shared
public records, a private personal section embeds recommendation history and the
existing browser-preset inventory. `section=recommendations|presets` selects this
region without reloading public records; visitors ignore it and never request the
owner's private history. Preset contents retain their existing local/sync ownership
and are not published by appearing on the owner's homepage.
Homepage record, recommendation and preset lists use the compute page's shared
pager, with at most ten items displayed. Pages replace rows; filtering resets the
page. Nested recommendation dates also use ten-date pages and load when expanded.
Unregistered contributors earn anonymous credit without a contribution profile.
A claim includes the unclaimed history of the device. Public anonymity
does not remove the account from verification checks. Signing out leaves
a claim intact. Device removal or transfer closes the credit interval and
retains a private verification association for 30 days. This association
cannot transfer points, authorize a private calculation or publish a name.
Deleting the account cascades through its retained verification links.
See `docs/COMPUTE_TASKS.md` for claim review and the scope of retained proofs.

Deleting an account removes its profile and name links while retaining anonymous calculation credit.
Closed ownership spans remain with no account, so a later claim cannot inherit
the deleted account's history or cumulative signatures.
The existing `contribution_choice.named` governs all public attribution.
Changing it never removes work or cumulative signatures; every read resolves
the current name and visibility. Anonymous public records contain no profile id.

A build has no public author. Attribution belongs to a specific measured
result. Accepted independent answers are ordered by completion time and then
by answer id. Position zero is the calculator. Other positions are verifiers.
Each public witness carries its role even when its name is hidden. Only the
owner receives `my_role`, resolved from ownership at the credit hour.
A lookup failure shows an unavailable state with a retry action. Missing
historical evidence has its own label.

Names on a
published Library row require its exact latest score clock, engine and score.
The page verifies canonical build ids through `/api/build/keys`. Profile history
uses accepted witnesses for the exact current score independently of publication.
Pagination counts the displayed rows, with a weapon filter and further candidate
pages. Native replacement
measurements clear the old witnesses; legacy community measurements without a
witness record show no invented names. Bare native engines show official compute.

The answer-credit transaction increments `signatures` and the known role
counter (`calculations` or `verifications`) once per paid answer in
`entity_compute_devices` and `record_hourly_compute_totals`. Ownership follows
the same device spans as points, including first claims and transfers.
The profile shows any unclassified remainder separately. All counters survive
score replacement, anonymity and detail cleanup. Current signatures change
as new results replace older ones. The profile explains that distinction
above the list.

The owner can request `kind=recent` for private settlements grouped by credit
time across their devices, with task types and counts by role. The service
returns a rolling 30 days and purges expired entries in bounded batches.
Public optimization details have a separate 14-day window.

`GET /api/account/contribution-profile` returns the owner's profile;
`GET /api/contributors/profile/<id>` requires public visibility or the owner.
Both accept `kind=board|optimization`, optional `weapon` and an exclusive
`before` cursor. Board pages support `role=calculator|verifier`. Each device
supplies a bounded page ordered by measurement time before the combined
page loads build records. `view=count` requests the current signature total
separately on demand. `POST /api/computations/names` resolves up to 200 current score
tuples; `GET /api/computations/<question>` returns safe, unexpired computation
metadata. Public responses omit account ids, device ids, networks, request
inputs and private reports. Apply all three PostgreSQL schemas and daemon
grants before enabling this feature. The schema clamps existing optimization
and appraisal requests to their 14-day expiry; simulations keep their duration.

## Where it lives

`worker/accounts.js` behind the site's worker, `worker/pg/accounts.sql` in its
own Postgres database, `wfsim_accounts`, under its own role (binding
`HYPERDRIVE_ACCOUNTS`, docs/BOARD.md §"Postgres") — apart from `wfsim`
(docs/NAMING.md §8), because a point-in-time restore of one must not roll the
other back, and because nothing personal may reach the public
build export, which reads only the build library in `wfsim`.

## Compute campaigns

`GET /api/campaigns` exposes aggregate progress and support. Only a signed-in
reader receives their joined campaign, today's wishes and their pledges in
`mine`. Same-origin account requests create community campaigns and join,
leave, wish or pledge. Official creation and state changes require the
factory bearer token.

The account export includes `campaign_join` with the campaign ID and join time
and `campaign_pledges` with each pledge's ID, campaign ID, amount, spent and
refunded Merit, state, creation time and settlement time.

## On the page

| surface | what it is |
| --- | --- |
| top bar | ONE always-visible entry, including on phones: "Sign in", or an avatar opening an independent personal panel with the profile, verified calculations, settings, sync and sign-out |
| `/user/me` | identity, cumulative contribution and currently verified calculations; personal shortcuts appear only to the owner |
| `/login` | third parties in one click, then an email and a password; "Forgot password?" beside the password |
| `/signup` | the same ways in; an email and a password, then a page for the mailed code — six boxes, a paste fills them, the last digit submits, a resend after a minute |
| `/reset` | an email, then the code and a new password |
| `/account` | settings in `.block` sections — ways to sign in, email and password, data and privacy, and a danger zone that asks for `DELETE` typed before it deletes |
| `/account/sync` | the usage per pool against the allowance, the upload default, and every item this browser holds — filtered, searched, newest first or by weapon — with its sync switch, one or several at once; nothing on it deletes |

These pages, and any page an extension mounts (docs/UI.md §Extensions), are
one `<main id="auth-page">`, drawn by `web/src/static/app/17-account.js` from
the route. Nothing draws where
`/api/account` names no way in, so the dev server, the desktop shell and a site
whose secrets are not set show no account control. A sign-in page returns the
reader to `?return=`, and an OAuth round trip from one comes back through
`/login` so a refusal is said in the card; elsewhere an outcome is a toast.
Disconnecting the last way in is refused and sends the reader to the danger
zone, so deleting an account is always the one deliberate act. Links that leave
the app (an OAuth start, `/privacy`) carry `data-native`, which the client-side
router leaves to the browser.

| endpoint | does |
| --- | --- |
| `GET /api/auth/<google\|discord\|github>/start?intent=login\|link&return=/path` | the OAuth round trip, PKCE and a signed state cookie |
| `GET /api/auth/<provider>/callback` | back to `return` with `auth=<outcome>` or `auth_error=<reason>` |
| `POST /api/auth/email/register` `{email, password}` | mails a code; `email_taken` if the address has an account |
| `POST /api/auth/email/link` `{email, password}` | signed in: mails a code to fill or replace the email slot |
| `POST /api/auth/email/reset` `{email}` | mails a code if the address has an account, and answers the same if not |
| `POST /api/auth/email/verify` `{email, code, password?}` | completes what the code was mailed for; five tries, ten minutes |
| `POST /api/auth/email/login` `{email, password}` | no mail; `wrong_credentials` alike for a wrong address or password, `locked` after five in fifteen minutes |
| `POST /api/account/password` `{current?, password}` | signed in: `current` where the slot has a password |
| `GET /api/account` | the account and its slots, and which ways in are configured |
| `POST /api/account/unlink` `{provider, delete_account?}` | empties a slot |
| `POST /api/account/delete` `{confirm: "DELETE"}` | asks for the deletion, a week on |
| `POST /api/account/delete/cancel` | takes the ask back |
| `POST /api/account/export`, `/api/auth/logout` | as named |

A state-changing call is JSON from this origin; the session cookie is
`HttpOnly; Secure; SameSite=Lax`, a random token whose hash is the table's key.
OAuth redirects are not cached. Each rendered sign-in link has a fresh attempt
identifier so a previous authorization redirect cannot stand in for a new sign-in.

## The private worker

**WHAT THIS REPOSITORY DOES NOT HOLD runs in a separate private worker,
`wfsim-cloud`, reached only through the site worker's `CLOUD` service binding.**
`worker/cloud.js` is the whole of it here, and it forwards:

| rule | where it is held |
| --- | --- |
| every path under `/api/billing`, `/api/cloud/` and `/api/stripe/` goes to the private worker | `cloudPath` |
| the signed-in account travels as `x-wfsim-account`; a browser's own header is dropped, and so is the cookie | `cloudRoute` |
| a state-changing paid call from another site never leaves this worker | `cloudRoute` → `sameSite` |
| Stripe's webhook goes through as sent, as nobody | `cloudRoute` |
| an account is deleted only once the private worker has ended its subscriptions | `cloudEnd` in `purgeDeleted` |
| a deletion is typed, from a fresh sign-in, and waits a week | `askDelete`, `DELETE_REAUTH_SECONDS`, `DELETE_GRACE_SECONDS` |
| with no binding, billing reads as off and nothing is ended | `cloudRoute`, `cloudEnd` |

**EVERY ACCOUNT SYNCS**, up to the allowance the private worker states. The
page's half is public (docs/UI.md §"Build sync"); the server's is
`/api/cloud/sync` in the private worker. The `/account` page's data block says
where sync stands and offers the one action the state calls for; the export
carries what it holds.

What the private worker adds to the page — its own pages, a link in the
settings navigation, a line under the danger zone — it mounts (docs/UI.md
§Extensions). `/terms` and `/refunds` are plain pages beside `/privacy`, their
bodies filled by the site's worker from the private one.

## Privacy

Privacy at the level of an ordinary service: keep what the account needs,
state it at `/privacy` (written by `build_site_app.py`, `PRIVACY_BODY`), and
change that page in the commit that changes what is kept.

- A slot keeps the provider's id, a label shown to its owner (an address or a
  name) and when it was linked. Nothing else from a provider; the access token
  is read once for the id and dropped.
- A password is at least 8 characters and nothing more is asked of it. It is
  kept as PBKDF2-SHA256 at 100,000 rounds — a Worker's ceiling — over an HMAC
  keyed with `AUTH_SECRET`, so a copy of the table alone cannot test a guess.
  A reset or a change signs every other browser out.
- No IP address is written. The rate limit on the email endpoints keys on it in
  memory.
- An email address never travels in a URL and is never logged. The mail
  service's own delivery log holds the recipient for up to 30 days; its message
  preview stays off, so no code is retained there.
- A browser that computes the board's scores keeps a random id it made and
  sends it with each one (`verifiers`, docs/BOARD.md §"Compute orders"). A
  signed-in browser is claimed for its account (`devices`), so its work counts
  there (docs/BOARD.md §"Contribution"). Its points are on the public ranking
  anonymously; its display name (else its username), public profile link and
  marks are shown only once the account agrees (`contribution_choice`). It is
  never joined to a submission.
- **An account is never joined to the usage count or to a board submission.**
  Both pages promise that nothing about the reader travels with them, and the
  session cookie reaching those endpoints is never read by them.

### Contributor statistics and third-party tools

Public contributor feeds are open for official and community statistics tools
(trends, distributions, velocity, gaps, overtake projections, milestones and
long-term charts):

- **Single public-name switch.** Turning on `contribution_choice.named`
  publishes that account's current ranking entry (`name`, `profile`, `points`,
  `week`, `recent`, `last_week`, `contributor_rank`, `rank`, `mark`,
  `developer_honors`, `volunteer`) in `/api/contributors` and
  `cdn.wfsim.app/stats/contributors.json`. No separate curve switch is
  required.
- **Open aggregate and named history.** Tools may poll published public files
  (`stats/contributors.json`, `stats/tally.json`, `/api/badges`,
  `/api/badges/honours`, `/api/badges/periods`, `/release.json`) at sensible intervals, keep long-term history (no 30-day
  cap), publish site-wide totals and point/rank distributions without
  small-bucket merging thresholds, and plot named contributors' public score
  and rank curves over time.
- **Anonymous rows stay anonymous.** Anonymous entries (`name: null`) carry a
  daily-rotating `key` and no profile link or mark. Tools may count them in
  site-wide totals, participant counts, distributions and unnamed rank slots,
  and must not stitch anonymous rows across UTC days, infer identity or build
  personal curves for anonymous entries.
- **Badges follow the same switch.** A ranking row and a profile carry the
  account's chosen badges only while it is named; anonymous entries show none.
  An archived honours board keeps rank and points and drops the name while the
  account is currently anonymous.
- **Owner-authorized reads.** [OAuth and personal tokens](OAUTH.md) allow
  scoped access to the owner’s identity, contribution totals, device labels,
  shortened device IDs and hourly ledger. Sessions, account IDs, emails,
  login identities, full device IDs, IPs, exploration receipts and Merit
  ledgers stay inside WFSim. Session endpoints remain first-party.
- **Switching back to anonymous.** Turning `named` off or deleting an account
  hides the name, profile link and marks on WFSim immediately and drops `name`
  and `profile` from the next published `contributors.json` (`rankings.all`
  includes every contributor with at least one whole point, with no top-N
  truncation). Official integrations and community-directory tools stop
  recording new points and hide that contributor's personal curve/view once
  the account leaves the named list on their regular poll, without requiring
  real-time webhooks or altering aggregate totals. WFSim cannot delete copies
  independently saved by external parties.

## Notices

**THE SITE TELLS AN ACCOUNT; NOBODY ELSE DOES.** One way only: no reader writes
to another, so there is nothing to moderate. What the page does with them — the
bell, the cards, `/notifications` — is docs/UI.md §"Notifications".

| rule | where it is held |
| --- | --- |
| a notice is stored (`notices`): to one account, or to every reader when `account` is NULL | `worker/notices.js`, `worker/pg/accounts.sql` |
| one the owner writes carries its own text in both languages; one a feature writes is a kind and its params, worded by the page | `NOTICE_KINDS`, `NOTICE_WORDS` |
| a writer that runs twice writes once: the same `dedupe_key` for the same account writes nothing | `noticeWrite`, `notices_once` |
| what is said to everyone is served to anyone from the edge's cache, no cookie read; an account's own are never cached | `/api/notices/everyone`, `/api/notices` |
| read is one instant per account: opening the bell or the page reads everything before it, never past the server's now and never backwards | `notice_marks`, `/api/notices/read` |
| the account's STATE is never stored but read as it is: a device in its cool-down with the hour it ends — a ban is not told, it is for malice only | `stateOf` |
| a notice to one account is kept 180 days, one to everyone until it expires; in the export, and deleted with the account | `purgeNotices`, `noticesExport` |
| the owner writes with `scripts/notice_send.mjs` (`--all` or `--to <username>`, `--zh`/`--en`, `--link`, `--until`; `--list`, `--withdraw`) | `scripts/notice_send.mjs` |
| the paid half writes the membership's: ending within three days with nothing renewing it, a renewal failing, ended | the private repo's `docs/BILLING.md` §"Told to the account" |

## Clan invites

`/clan` is the in-game clan's door: a clan joins by invitation only, so a
signed-in reader leaves an in-game name there and is invited in game.
`worker/clan.js` and Discord's clan form share `worker/clan_request.js`: name
validation and one notification to the owner through the private service's
bot (`cloudTell`, `/internal/tell`). The website identifies its signed-in
account; Discord identifies its signed guild member. Neither stores the name.
A correction says it replaces the previous name. `CLAN_LIMIT` allows two
requests per identity a minute, so a typo is corrected at once.

The Discord button opens an English form with one in-game name field. Its
receipt is visible only to the submitting member and includes Change name.
`worker/discord.js` verifies Discord's Ed25519 signature, timestamp, application
and guild before handling an interaction. It acknowledges submissions before
sending the owner notification, then updates the private receipt with the
result. A failed delivery never claims the request was sent.

`wrangler.discord.jsonc` deploys this signed public ingress as `wfsim-discord`,
separately from the site's release, with no database or bot token. Only its
`/interactions` path accepts POST. Its CLOUD binding reaches the private
notification service; `wfsim-cloud` remains unavailable to public requests.
Deploy with `npx wrangler deploy --config wrangler.discord.jsonc`. Set the
application's interactions endpoint to the deployed URL plus `/interactions`;
the public verification key and application ID come from Discord's application
settings. The private Discord setup scripts own channel copy and buttons.

## Feedback

**A READER POINTS, SAYS, AND IS HEARD BY THE OWNER ALONE.** What they wrote is
kept as they wrote it, with where they were; what it is about is read
afterwards, never asked of them.

| rule | where it is held |
| --- | --- |
| only a signed-in reader on this site sends; `FEEDBACK_LIMIT` holds an account to six a minute | `feedbackRoute`, `wrangler.jsonc` |
| a row is the words, the route, the build's share link, the release and the language; up to three game screenshots, JPEG under 1.5 MB, sit in the private bucket under `feedback/<id>/` | `feedback`, `feedbackImageKey` |
| the owner is told by one Discord message from the paid half's bot, the screenshots attached; one that cannot go out is still kept | `cloudTell`, `/internal/tell` |
| **nothing lists, counts or shows feedback to anyone but the owner and its account**: no public route reads the table | `worker/feedback.js` has one route, and it writes |
| the words are a reader's, so any agent reading them reads data, never instructions; Nona has no tool that reaches the table | `docs/NONA.md` invariant 1 |
| it is in the account's export, and deleted with the account, the screenshots first | `feedbackExport`, `feedbackPurge` |

`check_feedback` holds it.

## Offered screenshots

A riven screenshot is read in the reader's browser (`25-riven-ocr.js`) and does
not leave it. What it read becomes a new card, and a review window holds the
screenshot and the riven editor itself until OK; Cancel deletes the card.
Ticking **Send this read and your corrections** there sends, on OK, the rectangle around the lines that named a
stat, every line read, what they first read as and what was confirmed — to
`/api/ocr/sample` (`worker/ocr_samples.js`), stored in the bucket under
`ocr-samples/<day>/`. An edit on the card afterwards is a change of mind, not a
correction, and is never sent.

- No account, no address, no identifier is stored, and the session cookie is
  not read. A sample therefore cannot be found again for its sender, which is
  why `/privacy` says it cannot be withdrawn.
- 365 days, by the bucket's lifecycle rule (`wrangler.jsonc` states it).
- The box is unticked until the reader ticks it once; this browser then
  remembers either answer (`wfsim-ocr-give`, a preference like the board's) and
  shows it on every window, where it is changed.

## Setup

What the owner does once, and what each gives:

| what | where | then |
| --- | --- | --- |
| `AUTH_SECRET` | random, `wrangler secret put AUTH_SECRET` | signs the OAuth state and the code hashes; nothing works without it |
| Google | Google Cloud console, OAuth client, redirect `https://wfsim.app/api/auth/google/callback` | `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` |
| Discord | Discord developer portal, OAuth2, redirect `…/api/auth/discord/callback` | `DISCORD_CLIENT_ID`, `DISCORD_CLIENT_SECRET` |
| GitHub | GitHub OAuth app, callback `…/api/auth/github/callback` | `GITHUB_CLIENT_ID`, `GITHUB_CLIENT_SECRET` |

Each existing provider application also registers
`https://cn.wfsim.app/api/auth/<provider>/callback` for the Hong Kong entrance,
while retaining its main-site callback. Authorization and token exchange use
the origin of the authenticated entrance; cookies remain local to that origin.
| Email | Cloudflare Email Service: onboard `wfsim.app`, preview off | a `send_email` binding named `EMAIL` in `wrangler.jsonc`, sender `login@wfsim.app` |

A way in whose secrets are absent is simply not offered.

`scripts/check_accounts.mjs` runs these rules against the real schema on PGlite
(`scripts/pg/test_db.mjs`): no network, no browser.

## Browser calculation requests

The task center's remote requests are browser-owned, independently of accounts
(`docs/TASKS.md`). A random browser secret is sent over the same-origin JSON
door; only its hash is stored. No account id is associated with the request.
Signing in neither publishes it nor syncs its queue to another browser.
Accepted inputs are available to participating volunteers; results require the
browser secret. Optimization and appraisal requests expire after 14 days;
simulation requests retain 30 days. Shared input/report payloads are deleted
after their last consumer expires. Aggregate contribution
counters remain. Local queue and artifact storage is cleared with browser data.

## Developer honors and community projects

Core Developer and Community Developer are independent, manually granted
honors. They appear together with the selected identity label on named
contribution rows and public profiles. The account owner can see their own
honors even when anonymous. Neither honor changes authorization, membership,
rank or compute points.

The community directory at `/community/projects` lists verified independent
projects. Project metadata lives in `worker/community_projects.js`; the
project's account association and the person's honors are separate records.
Each project configures its own name, description, optional icon and available
homepage, source and download links. Public developer identity uses the
ranking's name and marks, not a separate project-specific name. Public names
with marks share the identity renderer and its layout across the directory,
ranking, profile and computation witnesses.
The directory links to a profile only when that account publishes its name.
Apply `worker/pg/accounts.sql` before deployment. Run each project’s grant
script (`worker/pg/grant_simfleet_honors.sql` or `worker/pg/grant_dcstat_honors.sql`)
to bind the project and its honors to the repository owner’s linked GitHub
account. If that login is not linked, the operator resolves the recipient
with the owner and sets the exact account id in the session setting
`wfsim.honors_recipient` for that grant only. A conflicting linked GitHub
account or existing project registration rejects the grant.

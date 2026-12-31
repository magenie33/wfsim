# Secondary Irradiate

`rules::perks::secondary_irradiate` implements the Secondary Irradiate hit-count
state machine. `DamageData::GetNumHits()` tracks an independent unsigned hit
count: construction sets one, assignment preserves it, a fresh derived packet
resets it, and compatible queued notifications add it with 32-bit wrapping. The
count-only merge API takes a caller-supplied compatibility verdict.

State is keyed per owner and victim: victim ids index separate hit counters,
while weapon type and charge state are shared by the source owner. The
OnDamaged listener belongs to the victim and services multiple owners.

The activation and collection gates both require source proc 33
(no proc). Slot 30 is Sleep and fails both gates, as do the other
proc sources (`RadialDamageOnMaxRadStackHit.lua`, P3 and P4).

Activation requires ten Radiation stacks, a valid weapon, and an ordinary hit
that is not the arcane's intermediate echo. It retains any accumulated count,
updates the owner weapon type, resets shared charge to nil, registers the
listener, and returns a pending job with the original query context. The
collector checks source validity, intermediate exclusion and `IsA(stored_type)`
independently. Below ten Radiation it clears that victim's count before
changing charge state; otherwise it sets charge and adds `NumHits`.

The caller supplies the resumption boundary and original source/victim validity.
An invalid context returns before query and consumption. A valid context queries
the original damage data using current shared charge, reads the count, and
clears it before testing the multiplied coefficient. Only the first resumed job
can spend a given accumulated count.

## Scene binding

`fight::irradiate` uses this state machine for the scene's emitted direct-hit
submissions: aimed hits, chains, tendrils, ricochets, contact and punch through.
Each submission supplies one hit. Q83 P3/P4 and Q85's conditional slot
permit one victim per owner until the next simulation frame. The first
qualifying victim holds the slot, including across chain hops and separate
shots in that frame. Further hits on that victim add to the counter. At the
next frame boundary the job consumes it once using the original packet and
discards a result whose victim generation changed. A staggered arrival after
resumption can activate on another victim. Echoes originate from the actual struck body, exclude that body,
and can reach the aimed body when another body triggered them. An echo cannot
trigger itself. The scene invalidates its listener projection on
body-generation changes.

In a posed scene the echo originates at the victim's root and checks the
declared radius against each physical actor's overlap shape. Each accepted
recipient uses the existing full-strength echo settlement. The originating
victim is excluded before the overlap.

## Damage and propagation

[Secondary Irradiate](https://wiki.warframe.com/w/Secondary_Irradiate)
uses a body hit with an independent critical roll per recipient. The weapon
query precedes the source's location multiplier, critical tier, beam ramp
and merged multishot. Each recipient supplies its own faction and defence.
Galvanized Shot does not contribute a conditional damage bonus to the echo.
The recipient's tier applies to both damage and status seeds.

For a continuous beam, one full direct seed supplies the echo. Multishot
still increases status opportunities. The model gives a qualifying primary
contact priority for status propagation within that beam. Linked contacts
keep their direct damage and can still emit damage. If only a linked contact
qualifies, its echo can propagate status. No global cooldown applies.

A single emission shares the status draw among equivalent recipients.
Different proc handlers, adaptive compositions or status chances project
the same draw stream through their own rules. Immunity applies per target.
This sharing and the primary priority are approximations. The exact scope
across multiple branches and partial reception at the radius boundary
remain unverified. The spatial test uses the declared radius and overlap.

While Xata's Whisper is active, the wiki's double spread factor applies
once to the echo. Its Void extra hit reads that result once. Other extra
hits cannot fire from the echo. This does not trigger a new echo. The
model does not assign a probability to intermittent single hits.

Laetum Incarnon's M59 multiplier remains an explicit recipient calibration in
this adapter, separate from the queried seed and counted coefficient. The
base/incarnon direct seeds remain separate from the explosive seed. Arcane
payload merging preserves the complete echo share/radius/Radiation gate when
two slots are equipped. State-machine unit tests cover multiple
jobs/victims/owners, shared charge, filters, invalid context, query ordering
and consumption; golden numbers remain governed by `docs/MEASUREMENTS.md`.

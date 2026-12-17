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
Each submitted hit supplies a fresh count of one and resumes immediately. A
ready echo retains its original factors until the scene can borrow all
recipients. Echoes originate from the actual struck body, exclude that body,
and can reach the aimed body when another body triggered them. An echo cannot
trigger itself. The scene invalidates its listener projection on
body-generation changes.

In a posed scene the echo originates at the victim's root and checks the
declared radius against each physical actor's overlap shape. Each accepted
recipient uses the existing full-strength echo settlement. The originating
victim is excluded before the overlap.

Laetum Incarnon's M59 multiplier remains an explicit recipient calibration in
this adapter, separate from the queried seed and counted coefficient. The
base/incarnon direct seeds remain separate from the explosive seed. Arcane
payload merging preserves the complete echo share/radius/Radiation gate when
two slots are equipped. State-machine unit tests cover multiple
jobs/victims/owners, shared charge, filters, invalid context, query ordering
and consumption; golden numbers remain governed by `docs/MEASUREMENTS.md`.

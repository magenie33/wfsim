# M132 — secondary Vermisplicer's status budget covers five tendrils

*Protocol and setup: [MEASUREMENTS.md](../MEASUREMENTS.md).*

## Observation

On 2026-11-14 the owner relayed an in-game panel reading: secondary Vermisplicer
has five tendrils sharing 39% status chance, 7.8% per tendril. The report included
two opaque image tags; their pixels and the assembly/loadout are unavailable in
this session. The count and stated percentages are the measurement. No damage
pop-up, status frequency or fight score was supplied.

`tests/golden/M132-vermisplicer-secondary-status.json` preserves these values
without assigning unidentified screenshot parts.

## Model reproduction

Secondary Vermisplicer fires 5 innate beam tendrils (primary fires 1). The
chamber's 25% status budget plus a +14% loader (e.g. Flutterfire or Ramflare)
gives 39% for the shot, then division by five gives 7.8% for each tendril. The
neutral loader gives 25% for the shot and 5% per tendril. Status-chance mods
apply after assembly; additional multishot does not divide the per-tendril
chance. Unit tests cover the 5-tendril reading and all 400 beam assemblies.

## Scope

This settles status normalization and the five-tendril count. It does not
measure damage per tendril, lock-on behavior, headshots, proc frequency or
performance against Ocucor. Existing targeting limitations remain explicit.

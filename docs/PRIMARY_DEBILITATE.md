# Primary Debilitate callback contract

Primary Debilitate processes each qualifying compound status type once per
accepted callback. It creates one fresh damage packet before the type loop and
submits that packet once after the loop. The incoming counter is a presence
test, not the number of random selections or callbacks to generate.

For each compound type, both conditions must hold: the incoming packet contains
that proc, and the victim's queried count is at least ten. Existing stacks alone
do not grant a selection. After activation is accepted, every qualifying type
chooses one of its two basic elements. Repeated choices of one basic element
coalesce to one forced counter in the submitted child packet.

| qualifying input in one accepted callback | submitted child counters |
| --- | --- |
| Magnetic counter 1 or 20 | one Cold or Electricity |
| Radiation and Gas both choose Heat | Heat 1 |
| Radiation chooses Electricity; Gas chooses Toxin | Electricity 1 and Toxin 1 |
| Gas already at ten; incoming Gas counter zero | no Gas-derived selection |

Multiple compound types can therefore contribute to the same child packet.
One callback does not mean at most one basic type. Equal basic selections merge
within this child; separate accepted callbacks construct separate children.
Activation does not spend groups of ten stacks, and its reproc settings do not
install Secondary Encumber's suppression route.

## Phantasma Prime submission boundary

The scene merges its same-target continuous-beam hit and passes one status
submission to this callback adapter. Unit tests cover multi-beam multishot,
many same-type procs and simultaneous compound types, verifying the per-callback
contract independently of beam notification cadence.

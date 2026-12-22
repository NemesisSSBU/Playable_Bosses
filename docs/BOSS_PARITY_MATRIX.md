# Boss Runtime Parity Matrix (Purely for debugging purposes)

This matrix is intentionally conservative. `PASS` requires runtime evidence
from the current build. Static code or a successful compile is not a runtime
pass. `BLOCKED-SAFE-BOUNDARY` means the repository does not expose a safe
native interface for that layer and no speculative implementation is enabled.

| Boss | Amiibo identity | Save/re-scan | Battle spawn | 3D preview | Human controls | CPU behavior | FP behavior | Entrance | Special mechanics | Result transition | Result object | Victory camera | Victory music | Team results | Cleanup |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Master Hand | PASS (virtual runtime) | UNVERIFIED | PASS (virtual runtime) | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED |
| Crazy Hand | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED |
| WOL Master Hand | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED |
| Galeem | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED |
| Dharkon | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED |
| Dracula | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED |
| Ganon / Demon King | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED |
| Galleom | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED |
| Rathalos | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED |
| Marx | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED |
| Giga Bowser | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED | UNVERIFIED | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | BLOCKED-SAFE-BOUNDARY | UNVERIFIED | UNVERIFIED |

## Current Safe Boundaries

- The virtual Master Hand catalog identity and battle spawn are runtime-proven.
- The result pipeline is intentionally held at Stage A vanilla quarantine until
  the next emulator capture proves the result scene survives without custom
  object or camera work.
- The amiibo management 3D model factory is not exposed by the pinned public
  bindings, so no menu combat object is created as a substitute.
- Figure Player identity/intensity is not inferred from `is_operation_cpu` or
  command activity.
- Galeem/Dharkon summon tracing now snapshots the public roster immediately
  before each native summon request, then reports status/wait/completion and a
  bounded roster-shape delta. The latest Dharkon capture proves native child
  creation: the reserved `fighter_category=0x5` entry becomes an active
  `fighter_kind=54` entry and the roster changes. Its
  `summon_boss_id=0x40010000` matches the parent Dharkon item object in that
  run and is therefore logged as a parent-association marker, not dereferenced.
  The public bindings still expose no safe child-retirement or
  controller-transfer API. The new lifecycle ledger preserves the child
  relationship through teardown and defers parent-item removal for a bounded
  native cleanup window; it does not write FighterManager state. Human control
  transfer remains blocked at the safe API boundary rather than being faked.
- Boss-specific victory music remains disabled until a verified native result
  BGM selection/playback boundary is available.

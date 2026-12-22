# Boss Invariants (Purely for debugging purposes)

This file defines the runtime rules that must not regress.

These rules take precedence over convenience refactors.

## Core Lifecycle

1. Hidden host never becomes visibly active during boss control.
2. Hidden host never leaks Mario voice, Mario result audio, or hidden-host knockout SFX.
3. If a boss module reports `EXISTS_PUBLIC == true`, that module must have a valid active boss item for the current entry.
4. Boss item state must always be cleaned up on:
   - selection exit
   - death
   - result screen
   - forced standby/reset paths
5. Respawn-enabled bosses must not become invisible and invincible because of premature spawn/reset logic.
6. Floating bosses must not clip through the floor.
7. Result-mode cleanup must be idempotent. Running it twice must not corrupt runtime state.
8. Stock-drain death flow must keep working until stocks reach zero, then stop cleanly.

## Input / Control

1. Boss-specific move bindings must remain consistent across refactors.
2. Boss movement smoothing must not silently diverge between equivalent control states unless the change is intentional.
3. Control recovery from move end must not leave the boss permanently uncontrollable.
4. Turn / wait / transition states must restore control exactly once.

## Audio / Presentation

1. Mario host audio suppression is a shared system responsibility, not a best-effort side effect.
2. Hidden host visual cleanup must not be boss-specific unless there is a documented exception.
3. Character select preview state must not leak into live match state.

## Boss-Specific Constraints

### Dracula

1. Dracula is exempt from generic lifecycle refactors unless there is a confirmed bug.
2. Dracula transform, phase, death, and result logic should be treated as delicate.
3. Shared helper adoption for Dracula should only happen when it is strictly mechanical and behavior-preserving.

### Master Hand / Crazy Hand

1. Hook-based behavior for Master Hand / Crazy Hand must only be changed with a targeted test pass.
2. Kenzan / Iron Ball / shared hand lifecycle fixes must preserve existing move behavior while reducing duplication.

## Refactor Rules

1. Prefer extracting repeated mechanical logic into helpers.
2. Do not flatten boss-specific move state machines into generic helpers.
3. Runtime-state migration should move toward per-entry state structs, not more module-global `static mut` flags.
4. New shared helpers must preserve existing state ordering semantics:
   - spawn
   - ready-go
   - death
   - result
   - cleanup

## Required Verification

Any change that touches lifecycle, respawn, result, or control code must be checked against:

- [`REGRESSION_MATRIX.md`](REGRESSION_MATRIX.md)

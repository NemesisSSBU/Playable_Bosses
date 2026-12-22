# SSBU 13.0.5 Bring-Up (Purely for debugging purposes)

Status: limited test build, not full 13.0.5 support. Boot was confirmed by the
2026-09-09 user log; the latest 2026-09-10 user report confirms both human and
CPU boss selections work after the slot-type correction below. Master Hand's
attack fixes in this revision still need an in-game retest. Existing 13.0.4 offsets and hook installation
order are preserved; no Bosses assets or dependencies were replaced.

## Confirmed Changes

| Main function | 13.0.4 | 13.0.5 |
| --- | --- | --- |
| UI hash to fighter-kind lookup | `0x3262130` | `0x32626E0` |
| Selected-fighter callback | `0x3311190` | `0x3311740` |
| Eight-slot match-selection loop | Unchanged legacy path (no new hook) | `0x2310E80` |

Source: [Smashline's 13.0.5 update, src/cloning/fighters.rs](https://github.com/HDR-Development/smashline/commit/fdc151fcef981b09d4ab4b4ba62ca1a8850022a2).
The two function offsets above match Smashline, but its disabled fighter-cloning
hook is not a valid slot-identity reference on this build. Local executable
inspection of build ID `21450c647b8c5940ed5b68218ea128fd3c5d597d` confirms that
`0x2310EC0` runs only for human rows and x21 counts type-0 rows. It does not
identify the current slot. The previous observer therefore wrote player 0's
boss into entry 1 and missed the CPU entirely.

The replacement observes the loop before that human-only filter, at
`0x2310E80`. x23 counts the eight remaining rows; x24 points at the current row
in `main + 0x5308798`, stride `0x1C8`. Row `+8` is the slot/control type and
row `+0x18` is the selected UI hash. Native participant counting at
`0x1785804` accepts types `0..=2`; type `3` is closed. The previous `== 0`
filter incorrectly treated CPU rows as disabled, clearing their correct boss
hashes. The observer now accepts all three active types and still clears closed
rows even if they retain a stale boss hash. It checks both the countdown
and the expected row address before reading. Installation verifies the exact
loop-setup, row-read and loop-tail instructions, including their table address
and stride. It leaves the original instructions intact in Skyline's trampoline.

The 2026-09-09 log contains correct boss hashes, but ordinary menu observations
remain provisional. With name-table reads unavailable, the human slot fell back
to saved Crazy Hand and the CPU slot rejected that stale identity, leaving Mario.
The new callsite records the loaded identity independently per slot for both
players and CPUs, ahead of restored and menu-only cache entries. It retains the
existing condensed carrier/color resolver and does not persist unconfirmed menu
observations. It makes no changes to boss assets, item kinds or attack code.

The duplicate-spawn log shows a second defect: after a rematch, bosses were
created in DEMO (263), then their tracking was reset at ENTRY (473), allowing
another pair to be created. Each active selection row now queues a single
match-load boundary. The first valid non-result host frame consumes it and
resets the generation before the first spawn; ENTRY cannot repeat that reset.
The event is also consumed when the first host frame already reports Ready-Go.
Raw UI hooks no longer release result quarantine themselves. The preexisting
13.0.4 lifecycle path remains in use when no verified load event is pending.

## Master Hand Item Hooks

The `lua2cpp_item.nro` files extracted locally from the installed 13.0.4 and
13.0.5 updates are byte-identical (13,348,864 bytes):

- Build ID: `6a467d2797fe8fe85eb4f3b7f99e700a9d37aa83`
- SHA-256: `9ff30a48feee8f4ce67f1f28ce571fea940fb68655ea3bc5389f86415b585c18`

Master Hand's four replacement hooks therefore retain their 13.0.4 addresses:
wait-time/Kenzan installation `0x54CD90`, chakram `0x5643F0`, iron ball
`0x569D50`, and Kenzan needle `0x56E7F0`. Their entry instructions were inspected
in the extracted module. On 13.0.5 installation requires the matching full
32-byte NRO build ID; unknown versions and mismatched modules are left alone.
The existing 13.0.1-13.0.4 installation path is preserved.

The latest log explicitly reports `skipped=unverified_item_offsets`, followed
by Kenzan triggers without the custom coroutine/spawn callbacks. Restoring the
wait-time hook re-enables that custom placement routine. Main's offset delta
does not apply to this module.

The custom ring pair had a separate dependency on the hidden Mario host's
position. Its safe-position clamp supersedes the old hand-Y-plus-20 anchor.
Both rings now detach and use the hand's position directly, restoring that
20-unit anchor and the second ring's 10-unit separation without moving the host.
Bullet follow-up counts are now per entry and only replay from Yubideppou End;
an interrupted charge no longer forces firing from an unrelated status.

Crazy Hand's inline hooks remain disabled on 13.0.5. Matching module bytes alone
does not validate their register/overwrite contracts: the existing radius
minimum and maximum even name the same address. This change restores only the
four Master Hand replacement hooks, not those inline patches.

## Not Yet Verified

These sites are deliberately not patched/read on 13.0.5. Main's offset delta
must not be applied to item.nro or other functions without checking them.

| Site | Existing offset | Limitation on 13.0.5 |
| --- | --- | --- |
| Auxiliary selection callback | `main + 0x3310760` | Only the confirmed selected-fighter callback runs; alternate selection paths need testing |
| CSS provenance callback | `main + 0x1A12460` | Diagnostic corroboration unavailable |
| Player-name table | `main + 0x52C4758` on 13.0.4 | `DETECT_CHARACTER_NAME` cannot resolve bosses from player tags |
| Crazy Hand inline hooks | `item + 0x36BA10`, `0x36C038`, `0x36C0FC` | Custom chariot inline tuning remains disabled pending register/overwrite verification |

Unknown game versions do not receive these fixed-address hooks or player-name
reads. This is a safety guard, not a promise that the rest of the mod supports
future versions.

The shared Ghidra repository is `SmushLoaderino` on
`ghidra.arcropolis.com:37500`, anonymous/read-only. Connection attempts and TCP
checks of ports 37500-37502 timed out on 2026-09-08. Small disassembly excerpts
from both game versions around the above sites can finish verification without
distributing entire binaries.
The installed local 13.0.5 update was subsequently used to extract and inspect
main on 2026-09-09. No game executables or keys are added to this repository.

## Test Checklist

Local validation on 2026-09-10: all 194 tests passed, including the new Master Hand
version/build guard, ring placement, and slot-local/interrupted bullet checks.
`cargo skyline build --release` produced the corrected NRO without warnings.
The selection bridge adds regressions for all eleven boss identities, independent
player/CPU slots across successive matches, ordinary fighter clearing,
human-only cold-start fallback, the actual row/counter register contract,
exact loop-instruction validation, and one reset across DEMO -> ENTRY -> WAIT.
The earlier isolated-loop test incorrectly used slot type `0` for CPU fixtures,
so it verified row mapping but missed the filter defect. The corrected ARM64
check executes both the actual selection loop and the separate native participant
counter. It passes Marx/Master Hand in both directions, sparse slots including
type `2`, eight CPU rows, and only closed rows retaining stale boss hashes.
The previous `== 0` filter fails every nonempty case. Only the unrelated database
lookup is stubbed. This checks the native register and slot-type contracts, not
the full game or Skyline trampoline.
Host-test builds emit unused-runtime-code warnings because the plugin entry point
is excluded from tests. A successful build does not validate the hook in game.

- Run `cargo test --all-targets` for pure selection/version-routing regressions.
- Run `cargo skyline build --release` to build the Switch plugin.
- On 13.0.5, confirm the startup log reports `lookup=0x32626e0`,
  `selected_fighter=0x3311740`, `legacy_auxiliary_hooks=false`, and the limited-build warning.
- Confirm `fighter_selection_loop=0x2310e80 enabled=true`. At match load, check
  `[PB][FighterLoadSelection]` reports each chosen boss against its own entry
  with `source=selection_row`, including CPU entries.
  CPU rows must report `enabled=true` with their actual nonzero `slot_kind` and
  selected boss hash, rather than `enabled=false raw=0x0`.
  `[PB][SelectorAuthority]` should then use `confirmed_fighter_load` rather than
  `restored_fallback` or `no_boss_identity` for those selections.
- Retest Master Hand vs Galleom, Crazy Hand vs Marx, and Marx vs Dharkon without
  restarting between matches. Select ordinary Mario afterward to check clearing.
- Retest Marx vs Galleom, then Galleom vs Marx. Confirm player 0 controls the
  selected boss, entry 1 has the selected CPU, and only two bosses exist after
  repeated rounds. Expect one `NewRoundReset` with `reason=verified_fighter_load`
  per active slot per load, preceding `BossItem` acquisition, not a second reset
  at ENTRY after DEMO has already spawned the boss.
- Cold boot to the main menu; select a boss; start and repeat a match. Check both
  normal and condensed CSS, player and CPU selections, and the amiibo viewer.
- Repeat on 13.0.4 with its compatible runtime plugins. Confirm
  `lookup=0x3262130`, `selected_fighter=0x3311190`, and `legacy_auxiliary_hooks=true`.
- On 13.0.5, expect `[PB][HandItemHooks]` with `master_hooks=true` and
  `chariot_hooks=false`. Kenzan should now log its custom coroutine and
  `motion end` with `spawn_x` and place needles relative to Master Hand rather than
  always at stage center. Test both facing directions and repeat rounds.
- Throw rings at low/high altitude and near the side limits. Both should
  originate at the hand's throw height, with the lower ring 10 units below.
- Test tapped, held, and interrupted bullet charges, then two Master Hands
  charging independently. Confirm normal recovery and no cross-slot bursts.
- Repeat these attacks on 13.0.4. Keep player-name detection and Crazy Hand's
  outstanding inline patches marked unavailable on 13.0.5.

For 13.0.5 on the Smashline 1.x setup, use [Smashline 1.6.8](https://github.com/HDR-Development/smashline/releases/tag/v1.6.8)
and [ARCropolis 4.0.9](https://github.com/Raytwo/ARCropolis/releases/tag/v4.0.9).
Smashline 2.0.0 and later need [ozone](https://github.com/WuBoytH/ozone/releases/latest),
which replaces Skyline; without it Smashline 2.0.1 closes the game at startup,
with or without Playable Bosses. All-Star Smash used to close after a few
hundred fighters on both 1.6.x and 2.0.x: Smashline walks the loaded-module
list without a lock while All-Star unloads fighters on another thread. The
plugin now lets those walks get past a module before it is unmapped
(`module_unload.rs`). In Ryujinx WOL Master Hand reached 636 KOs on ozone 1.1.3
with Smashline 2.0.1, and 562 on Skyline with 1.6.8, with no fault, where
it had closed at 124 and 216. This is not a Switch hardware verification.
Keep the previously working runtime plugins for 13.0.4.

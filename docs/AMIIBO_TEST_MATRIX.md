# Amiibo Test Matrix (Purely for debugging purposes)

On December 5, 2026, Master Hand was tested as a virtual Figure Player in
Ryujinx 1.4.0, SSBU 13.0.5, Smashline 1.6.8. He lost one 150-HP stamina
match against player-controlled Rathalos and won the rematch. Both produced
native results. He advanced from level 1 to 4, was put away, and re-scanned
at level 4. This proves progression and tag persistence for that figure, not
learned attack behavior, other bosses, or physical NFC.

In a separate online Ryujinx 1.4.0 test, all eleven appeared in the native
picker with **Show All Amiibo** off, both on first open and after cancelling
and reopening it. With `--local-only-amiibo`, the catalog and the existing
level-4 figure save were byte-identical before and after. See the
[tested catalog setup](../tools/ryujinx/README.md#boss-series-disappears-when-opening-the-picker).

| Boss | DB mapping | Scan | Correct amiibo UI | Correct spawn | FP AI | Level/training | Save | Re-scan | Match end | Notes |
|---|---|---|---|---|---|---|---|---|---|---|
| Master Hand | Verified on Ryujinx | Verified on Ryujinx | Name and 3D model verified | Verified vs. Rathalos | Attacked and won; learning logic not verified | Level 1 to 4 | Verified on Ryujinx | Restored level 4 | Win and loss verified | Physical Switch/NFC still untested; gameplay identified the FP independently of the plugin's CPU/FP diagnostic. |
| Crazy Hand | Implemented, hardware test required | Blocked | Implemented, hardware test required | Implemented, hardware test required | Blocked | Blocked | Implemented, hardware test required | Implemented, hardware test required | Implemented, hardware test required | Hidden Mario host + Crazy Hand item; FP authority is not yet distinguishable from ordinary CPU |
| WOL Master Hand | Implemented, hardware test required | Blocked | Implemented, hardware test required | Implemented, hardware test required | Blocked | Blocked | Implemented, hardware test required | Implemented, hardware test required | Implemented, hardware test required | Distinct `ui_chara_mewtwo_masterhand`; FP authority requires hardware validation |
| Galeem | Implemented, hardware test required | Blocked | Implemented, hardware test required | Implemented, hardware test required | Blocked | Blocked | Implemented, hardware test required | Implemented, hardware test required | Implemented, hardware test required | Puppet lifecycle remains in existing Galeem runtime; FP authority requires hardware validation |
| Dharkon | Implemented, hardware test required | Blocked | Implemented, hardware test required | Implemented, hardware test required | Blocked | Blocked | Implemented, hardware test required | Implemented, hardware test required | Implemented, hardware test required | Puppet lifecycle remains in existing Dharkon runtime; FP authority requires hardware validation |
| Dracula | Implemented, hardware test required | Blocked | Implemented, hardware test required | Implemented, hardware test required | Blocked | Blocked | Implemented, hardware test required | Implemented, hardware test required | Implemented, hardware test required | Phase 1/Phase 2 ownership and FP authority require hardware validation |
| Ganon / Demon King | Implemented, hardware test required | Blocked | Implemented, hardware test required | Implemented, hardware test required | Blocked | Blocked | Implemented, hardware test required | Implemented, hardware test required | Implemented, hardware test required | Separate `ui_chara_ganonboss`; official Ganondorf record untouched; FP authority requires hardware validation |
| Galleom | Implemented, hardware test required | Blocked | Implemented, hardware test required | Implemented, hardware test required | Blocked | Blocked | Implemented, hardware test required | Implemented, hardware test required | Implemented, hardware test required | Existing movement/transformation runtime reused; FP authority requires hardware validation |
| Rathalos | Implemented, hardware test required | Blocked | Implemented, hardware test required | Implemented, hardware test required | Blocked | Blocked | Implemented, hardware test required | Implemented, hardware test required | Implemented, hardware test required | Existing ground/air runtime reused; FP authority requires hardware validation |
| Marx | Implemented, hardware test required | Blocked | Implemented, hardware test required | Implemented, hardware test required | Blocked | Blocked | Implemented, hardware test required | Implemented, hardware test required | Implemented, hardware test required | Existing teleport/flight/special runtime reused; FP authority requires hardware validation |
| Giga Bowser | Implemented, hardware test required | Blocked | Implemented, hardware test required | Implemented, hardware test required | Blocked | Blocked | Implemented, hardware test required | Implemented, hardware test required | Implemented, hardware test required | Dedicated `fighter_kind_koopag`; official Bowser record untouched; FP authority requires hardware validation |

## Amiibo Presentation Matrix

The 3D preview columns are separate from the database/UI mapping columns. The
current code defines the intended source and idle profile, but no stable native
amiibo-menu model factory hook is available in the pinned bindings. Therefore
these cells are not marked as implemented until the menu scene is reached
safely and tested on hardware.

| Boss | Name | Portrait | 3D Preview | Idle | Camera | Battle Spawn | FP AI | Save/Re-scan |
|---|---|---|---|---|---|---|---|---|
| Master Hand | Verified on Ryujinx | Verified on Ryujinx | Model visible in amiibo management on Ryujinx | Specific idle motion not verified | Not independently tested | Verified vs. Rathalos | Attacked; FP learning not isolated | Level 4 restored on Ryujinx |
| Crazy Hand | Statically verified | Statically verified | Blocked: native menu model hook | Profile defined, hardware test required | Blocked: native menu camera hook | Implemented, hardware test required | Blocked | Implemented, hardware test required |
| WOL Master Hand | Statically verified | Statically verified | Blocked: native menu model hook | Profile defined, hardware test required | Blocked: native menu camera hook | Implemented, hardware test required | Blocked | Implemented, hardware test required |
| Galeem | Statically verified | Statically verified | Blocked: native menu model hook | Profile defined, hardware test required | Blocked: native menu camera hook | Implemented, hardware test required | Blocked | Implemented, hardware test required |
| Dharkon | Statically verified | Statically verified | Blocked: native menu model hook | Profile defined, hardware test required | Blocked: native menu camera hook | Implemented, hardware test required | Blocked | Implemented, hardware test required |
| Dracula | Statically verified | Statically verified | Blocked: native menu model hook | Profile defined, hardware test required | Blocked: native menu camera hook | Implemented, hardware test required | Blocked | Implemented, hardware test required |
| Ganon / Demon King | Statically verified | Statically verified | Blocked: native menu model hook | Profile defined, hardware test required | Blocked: native menu camera hook | Implemented, hardware test required | Blocked | Implemented, hardware test required |
| Galleom | Statically verified | Statically verified | Blocked: native menu model hook | Profile defined, hardware test required | Blocked: native menu camera hook | Implemented, hardware test required | Blocked | Implemented, hardware test required |
| Rathalos | Statically verified | Statically verified | Blocked: native menu model hook | Profile defined, hardware test required | Blocked: native menu camera hook | Implemented, hardware test required | Blocked | Implemented, hardware test required |
| Marx | Statically verified | Statically verified | Blocked: native menu model hook | Profile defined, hardware test required | Blocked: native menu camera hook | Implemented, hardware test required | Blocked | Implemented, hardware test required |
| Giga Bowser | Statically verified | Statically verified | Hardware verification required | Profile defined, hardware test required | Hardware verification required | Implemented, hardware test required | Blocked | Implemented, hardware test required |

## Test Commands

The PRC validation was run against the supplied root-level `ui_amiibo_db.prc` and the active Ryujinx copy. The repository build commands remain:

```text
cargo run --example validate_amiibo_db -- ui_amiibo_db.prc
cargo check --all-targets
cargo skyline package
```

Both still require the project's pinned Skyline git dependencies to be available in Cargo's cache. Ryujinx catalog validation is local and does not require physical donor IDs; physical Switch/NFC validation remains outstanding for real donor mappings.

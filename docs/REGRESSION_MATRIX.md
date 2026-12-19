# Regression Matrix

This is the minimum regression pass for lifecycle, control, respawn, and result changes.

## Boss Set

- Master Hand
- Crazy Hand
- WOL Master Hand
- Galeem
- Dharkon
- Marx
- Galleom
- Ganon
- Rathalos
- Dracula
- Giga Bowser

## Test Dimensions

Each relevant boss should be checked across:

- player-controlled
- CPU-controlled
- stock mode
- HP mode
- result screen
- `boss_respawn = false`
- `boss_respawn = true`
- normal stage
- edge / offstage interaction
- death from damage
- death from blast zone
- rebirth
- character select swap away from boss
- normal CSS and custom single-slot boss CSS
- `DETECT_CHARACTER_NAME = true` and `false`
- Peach, Daisy, and Zero Suit Samus Final Smash presentation
- Spirit List remembered-boss path

## Mandatory Smoke Checklist

Run this before calling a lifecycle refactor safe:

### Character Select

- Select boss.
- Swap away from boss.
- Re-select boss.
- Confirm no stale preview / stale item / wrong boss resolution.

### Match Start

- Spawn into a standard stage.
- Confirm hidden host is invisible.
- Confirm boss item exists.
- Confirm boss is controllable if expected.
- Confirm no instant death / standby / invisible invincible state.

### Runtime

- Move on stage.
- Move near ledges.
- Move offstage if supported.
- Confirm floating bosses do not sink into floor.
- Confirm move bindings still match expected attacks.

### Death / Result

- Kill boss by damage threshold.
- Kill boss by blast zone if relevant.
- Confirm stock-drain path behaves correctly.
- Confirm result screen appears normally.
- Confirm no Mario host result audio leaks.
- Confirm boss item is cleaned up.
- Record whether the actual boss remains visible on the result stage; this is a
  hardware verification item for specialized result objects.

### Respawn

- Repeat with `boss_respawn = false`.
- Repeat with `boss_respawn = true`.
- Confirm respawn-enabled bosses do not become invisible/invincible.

## Targeted Boss Notes

### Dracula

- Do not treat Dracula as a generic lifecycle target.
- Verify phase 1 -> phase 2 and both death paths after any adjacent shared-code change.

### Master Hand / Crazy Hand

- Re-test hook-backed moves after any item-hook or shared-hand refactor.
- Re-test Kenzan, Iron Ball, Kumo, and Notautsu after any movement or lifecycle change.

### WOL Master Hand / Galeem / Dharkon

- Re-test classic-mode or puppet-fighter encounters after any shared fighter hook or presentation/lifecycle change.
- Peach and Daisy are mandatory cases, but the release gate is character-agnostic: no fighter should require a bespoke crash blacklist to survive a boss encounter.

## Current presentation audit

## Current Runtime Parity Boundary

- All eleven boss identities have centralized Amiibo catalog/PRC mappings and
  presentation profiles. The catalog is emulator-only and does not claim
  Nintendo-issued boss Amiibo.
- Item-backed bosses run through the shared Mario-host dispatcher. The
  dedicated Giga Bowser fighter now receives the same post-match/result
  quarantine and has its own idempotent lifecycle reset. Hidden-host cleanup
  never resets that dedicated state for an unrelated Mario-host entry.
- `post_match_pre_result`, `result_ready`, and `scene_exit` are strict
  quarantine phases. Battle recovery, item reacquisition, boss frame control,
  HandTeam/Finder work, and result object dereferences are disabled until the
  native result scene has ended. The shared item-acquisition helpers also fail
  closed during those phases, so legacy module-local result/recovery branches
  cannot create a new battle item. Custom result presentation remains staged
  and is not enabled by default.
- The next result capture must show `ResultBisect` Stage A surviving before any
  winner resolution, result-item creation, or camera work is enabled. The
  Aug 9 capture predates this barrier and is not evidence that Stage A failed.
- Hand Entrance authority is separate from paired attack authority. Fresh-spawn
  bookkeeping is suppressed while both native Entry2 hand objects are live;
  explicit Ready-Go, timeout, invalid-object, and scene-transition exits still
  restore the temporary player flags.
- Galeem and Dharkon summon handling has bounded, request-anchored native
  roster diagnostics. The latest Dharkon capture proves that the native
  status creates a real temporary FighterManager child: a reserved entry with
  `fighter_category=0x5` becomes an active fighter (`fighter_kind=54`) and the
  roster shape changes. The child carries `summon_boss_id=0x40010000`, which
  matches the parent Dharkon item object in that run; this is treated as a
  native parent-association marker, never as a pointer to dereference. The
  boolean selector on `FighterEntry::get_fighter_id` remains unresolved and is
  logged without interpretation. The pinned public bindings still do not
  expose a supported child retirement or controller-transfer API. A separate
  `SummonEntryLifecycle` ledger now records `uninitialized`, `no_child`,
  `reserved`, `spawned`, `active`, `expired_entry_reserved`, `retiring`, and
  `cancelled_by_result` transitions and gives the native parent-death status a
  bounded window before legacy item removal. `retired` is reserved for a
  future explicit native retirement signal; an inactive object or missing
  parent association is not treated as proof of retirement. No FighterManager
  fields are written.
  Human control transfer remains `BLOCKED-SAFE-BOUNDARY`; no unsafe ownership
  write is attempted.
- Galeem/Dharkon Regular Smash match-end auditing now records the hidden host's
  native entry ID, fighter count, stock count, `dead_count` argument 0,
  rebirth/suicide flags, visible boss state, hidden-host item state, summon
  candidate, and the first result-mode boundary through `[PB][BossDeath]`,
  `[PB][MatchEndAudit]`, and `[PB][SummonResultAudit]`. The transition audit
  never resolves tracked item IDs after native teardown starts. A visible boss
  elimination cancels only the plugin's summon observation; native summon
  ownership remains with the game because the pinned public bindings expose no
  safe summon-destruction or FighterManager entry-elimination API.
- Hidden-host stock drain no longer re-requests `FIGHTER_STATUS_KIND_DEAD`
  after the native host has advanced to `REBIRTH` or `STANDBY`. This preserves
  native stock/elimination processing. Regular Smash Galeem/Dharkon match-end,
  summon cleanup, team accounting, and result interactivity remain hardware
  verification items until the new audit is captured in those modes.
- Figure Player authority remains separate from ordinary CPU behavior but
  unclassified. `is_operation_cpu` and command activity are not treated as an
  FP discriminator, and no synthetic FP-level-to-boss-difficulty formula is
  used.
- The amiibo management 3D viewer still lacks a safe native model-factory
  hook. Boss preview profiles are data-only until that boundary is identified.
- Boss-specific result music is not enabled. The pinned bindings expose
  status-BGM plumbing (`SoundModule::play_status_bgm` with the opaque
  status-BGM enum) but no arbitrary result-track lookup/playback or verified
  fade/stop API. The hidden Mario host therefore still supplies the native
  result-music lookup. No sound hash is guessed, extracted, or bundled.

- CSS 255-slot layout and arrangement resources: `statically verified`; Mario
  selection, normal/custom CSS, and Classic Mode still require Switch/emulator
  verification.
- Item-backed result re-entry for Master Hand, Crazy Hand, WOL Master Hand,
  Ganon, Galleom, Rathalos, Marx, and Dracula: `statically verified`; result
  framing and motion remain `hardware verification required`.
- Galeem and Dharkon: shown on the results screen like the other bosses since
  Dec 17 (see "Results screen" below). `hardware verification required`.
- Giga Bowser: uses the dedicated fighter result path and is audited
  separately. `hardware verification required`.
- Peach/Daisy/ZSS Final Smash behavior: no global Final Smash disable is
  installed. Visibility transitions are instrumented, but behavior remains
  `hardware verification required`.
- Spirit List issue #89: `KNOWN_LIMITATION_REMAINS`; no clean shared
  initialization hook was found, so the existing explicit-reselection
  workaround is preserved.

## October 7 Report Reproductions

These cases require game testing on both 13.0.4 and 13.0.5; host tests do not
confirm native scene behavior.

| Report | Regression Check | Current Scope |
| --- | --- | --- |
| Spirit Board capture ignores all buttons | Win with WOL Master Hand, then another item boss; shoot the shield and advance. Repeat with ordinary Mario. | Native ROULETTE statuses bypass boss takeover and camera/cleanup interference. |
| Extra hands after cancelling Team Battle | Select one Master Hand and one Crazy Hand, cancel during entrance, idle and a paired move, then rematch repeatedly. Count exactly two boss objects. | Suppression-only ENTRY no longer resets newly spawned DEMO objects or their condensed selection. |
| Giga Bowser absent from Adventure | With Bowser unlocked and Giga's CSS enabled, select Giga separately in WOL; verify regular Bowser remains Bowser and Giga still loads in Smash/Classic. | Inherit only Bowser's `save_no`; retain Giga's fighter/costume identity. |
| All world-map bosses look like Master Hand | Select each standalone boss in Adventure, return to the map, and switch again without restarting. Start a fight, then return to the map; also check the condensed carrier. | Map preview follows the current UI choice and replaces a held item of the wrong kind. Existing preview poses/scales, battle selection, saved selection, Amiibo and credits remain unchanged. |
| WOL Master Hand in final-lineup slot 2/3 becomes Mario | Test Fox / WOL Master Hand / Falco and Fox / Falco / WOL Master Hand, with ordinary Mario as a control. Capture `DEBUG_BOSS_LOGS` through each replacement. | Unresolved member-to-object mapping; selector diagnostics now record each replacement host rather than only the first object per entry. No speculative selection fallback. |
| WOL finger-gun effect differs against native bosses | Compare the same shot/charge against Galleom, Dracula, Galeem and Dharkon with a precise reference timestamp. | Galleom clip shows damage and impact effects; exact reported visual discrepancy needs clarification. No projectile change yet. |

## October 10 Duplicate Bosses and Hand Pairs

Host tests cover slot-local state and partner eligibility, not native gameplay.
Run these on both 13.0.4 and 13.0.5 before releasing.

| Case | Regression Check | Expected |
| --- | --- | --- |
| Duplicate standalone bosses | With condensed slots disabled, select two of each boss using its own CSS entry. Test player/CPU and two controllers, then repeat with the same and opposing teams. | Independent movement, attacks, damage, death and respawn. No unselected extra objects. |
| Duplicate special states | Transform only one Dracula; enrage only one Galeem, Dharkon or Galleom; KO only one Giga Bowser; overlap two Masters' spikes/iron balls and two Crazys' KUMO. | The other copy retains its own phase, stocks and projectile/move state. |
| Hand combination attacks | Same-team Master and Crazy, facing each other and idle within the move's height requirements. Test both player/CPU assignments and two controllers. | Bark, punch, shock, lasers, scratch and Finder start with the intended partner, then release control/CPU AI when finished or interrupted. |
| Crazy Hand stuck in team moves | Use player Crazy / CPU Master, then swap entries and ownership. Receive bark and shock; initiate punch and lasers. Hold movement/attack buttons through each ending and repeat several times. | Both hands play the game's own compound statuses and the move ends only when both have left them (`native_pair_complete`). A cleared command clears the selected pair only, and neither hand restarts a move after the other has returned to solo moves. |
| Paired entry pipe visibility | Select same-team Master/Crazy in both player/CPU orders, on cold start and rematch. Include additional hands. | Mario's DOKAN pipe and FLUDD are hidden during entry2. No change to paired item creation, entrance animation, or participant count. |
| Additional hands | Add a third/fourth hand during the combination checks; kill or respawn a non-participant. | Only the selected pair joins the move. Two pairs can each do their own move at once; only one pair at a time gets the Finder and the joint entrance. |
| Cancel and rematch | Cancel during entrance, a solo attack and a combination; repeat several times. | Exactly the selected number of hands, with no stale pair ownership. |
| Condensed roster | Enable condensed slots and cycle all variants and shield alternates, including a mixed-boss match. | Existing variant identities, colors, names and resources unchanged; no duplicate costume variants added. |
| Giga Bowser costume selection | With standalone CSS enabled and condensed slots off, cycle all eight colors as player and CPU; check CSS, VS, gameplay and results. Repeat with two Gigas and after a rematch. | Eight selectable native slots (c00..c07); no new recolors or assets added. Giga's fighter identity, save mapping and name/layout indices remain intact. Condensed mode keeps the original costume count. |

Giga's c00..c07 model and motion paths are listed in the [public archive labels](https://github.com/ultimate-research/archive-hashes/blob/master/Hashes_FullPath). The [CSS editor's default database](https://smashultimatetools.com/index.php?id=prcChara&page=prcChara) has all eight name/layout/group mappings already; the change only raises `color_num` from 1 to 8 for standalone Giga. These checks do not replace the in-game UI/loading checks above.

- Party HP (13.0.5, Training): Galeem against three CPUs logs `[PB][Party] entry=0 opponents=3 hp_factor=2.00`, and the HUD shows 800 HP. Also check one boss against one opponent (factor 1.00), teammates on the boss's team (they don't count), Stamina mode (unchanged), a 600-HP boss against three (capped at 999), and `PARTY_HP_SCALING = false`.
- Boss Final Smash (13.0.5, Training with Smash Balls on, Dec 7 builds). Breaking the ball logs `[PB][Final] entry=N broke a Smash Ball`; the boss glows gold, and B logs `start` and then `end (done)`. The hidden Mario never runs Mario Finale.
  - Seen in game: Galeem (two Light Torrents), Marx (two Black Holes), Rathalos (a Charged Fireball and two Triple Fireballs, about 20 s; three Charged Fireballs took 36 s and hit the 30 s safety timeout, so the sequence was changed).
  - Not yet seen: Dharkon, Ganon, Galleom, Dracula (both phases), WOL Master Hand, and the Master Hand / Crazy Hand Finder.
  - Also check: a CPU boss that breaks the ball (charge dropped, no Mario Finale), a boss KO'd while glowing or mid-move (glow and invincibility cleared), and `BOSS_FINAL_SMASH = false`.
- Galeem + Dharkon team attacks, sent as the game's coordinator sends them (13.0.5, Dec 11 builds, 3-stock Battlefield, human Dharkon with a CPU Lv 3 Galeem). Each combo logs `[PB][LightDark] entry=L partner=P combo=...`, then `... sent`, `entry=N started status=S` for both bosses, and `done after N frames status=54` (wait).
  - Twin Torrent (Jump, and CPU-started): both Torrents play together, statuses 97 (Dharkon) and 98 (Galeem), about 705 frames. A solo Dark Torrent afterwards still plays alone.
  - Twin Summon, CPU-started: both bosses log `[PB][RosterSummon] start`; the player drives the dark fighter, the CPU gets the light one; both self-destruct and the bosses return (statuses 95/96).
  - Twin Summon, player-started (Dec 11, Team Battle, P1 Galeem + CPU Dharkon on red vs a blue CPU, on a test build with CPU-started team attacks off, since the CPU otherwise starts one the moment the cooldown ends): Grab logged `entry=0 partner=1 combo=TwinSummon`, waited about 5 s for Dharkon to finish an attack, then sent; both bosses summoned, both fighters blew up and both bosses returned.
  - Chaos Rush (Dharkon's left taunt, and CPU-started): statuses 83 (Space Rush) and 78 (Laser Rush), each ending normally.
  - The bosses now count as free when this mod gives control back, not when they reach the `wait` motion, which a player's boss often never returns to (the old check timed out with `partner never ready`). A press while the partner is mid-move waits up to 300 frames: one try started after about 5 s; another, against a longer Dharkon attack, ended with `never both free (ready=false ...)`.
  - Teams (Dec 11): P1 Galeem vs CPU Dharkon in a solo battle logs `TwinSummon pressed, no partner ready`. In Training the CPU is always on the other team, so the same log and no team attack. On one team (red) the pair icon (variation 3) shows.
  - Cooldown: it used to run down during the attack, so after a long one (Twin Torrent about 750 frames) a CPU started the next right away. It now counts the 480 frames from the end; a 13 s gap seen between CPU team attacks.
  - Twin Summon needs both bosses able to summon now (no fighter out, no CPU re-summon wait). Before that check a CPU Dharkon that had just summoned alone started a Twin Summon, its own half was refused and only Galeem summoned (`move never started`). Now the CPU picks another attack, and a player's Grab logs `pressed, no partner ready`.
- Boss finish camera (13.0.5, Dec 12 builds, Team Battle, P1 Master Hand + CPU Crazy Hand on red vs a blue CPU, deaths forced with a test-only key). Only the last boss to die gets the game's own finish: finish flash, camera cut in on the boss, about 1.5 s hold, then the explosion. Logs `[PB][BossFinish] <id> kind K: last boss; the game's finish plays`. A boss that dies while another is still fighting logs `another boss still fighting; no finish` and keeps the mod's short death camera.
  - Seen: Crazy then Master (Master got the finish), and Master then Crazy (Crazy got it).
  - Not yet seen: Dracula, Ganon, Marx and Galleom deaths (same change to their death camera); one boss with respawn on (should get the finish on every death); Galeem, Dharkon, Rathalos and WOL Master Hand (no mod death camera, so only the hook applies); 13.0.4 (the hook turns itself off and logs `native boss finish differs or no boss manager; off`).
- Hand team-move speed (same setup). A CPU hand runs at the game's boss speed (1.2) while a player's hand was held at 1.0, so Crazy's half ran about 17% ahead. Master now follows Crazy's half (not the Finder, which sets its own speed). Seen: team punch at 1.20 / 1.20 from start to end; double finger beam in step.
  - Hits (Dec 12): a hand that lands a hit stops for a few frames while the other plays on, which put the bark out of step. In the same status Master Hand is now held (rate 0) while more than 1.5 frames ahead of Crazy Hand, and jumps forward with the script it skipped while more than 1.5 behind (the gap is taken the short way round a looping animation; the two halves may differ by a frame in length, as the team punch's 256 and 255). Seen: CPU-started barks, Master held at 119 while Crazy went 117, 118, 119 after a hit; electroshock back in step within a frame.
  - Facing (Dec 12): while the game moves Master Hand to its spot across from Crazy Hand (compound wait), the stick could still move it and request a turn, so some team moves (punch, electroshock) started with both hands facing the same way. The compound wait is no longer player-controlled during a team move, and Master Hand is turned to face Crazy Hand before its half starts (logs `<move> Master Hand turned to face Crazy Hand`). The turn happens only in that wait: the double finger beam swaps the hands' sides itself. Seen in three Team Battles (P1 Master Hand + CPU Crazy Hand, P1 Crazy Hand + CPU Master Hand twice): every team move started with Master on the right facing left and Crazy on the left facing right; one electroshock and one bark started with Master facing the wrong way and it was turned in the wait.
- Off-stage Down+A fireballs (Master Hand energy shot). Through the charge and the shots (statuses 0x8A to 0x8C) the stick steers only the fireballs (item 358); Master Hand stays where the move put him. The stick moves him again from the punch (RUSH, 0x8D). Seen with a test-only trigger (one key, same statuses): position held at (0.0, 55.6) through the charge and five shots while the stick was held right, then left; the punch then moved him from x -3 to -137. Not yet seen from a real off-stage Down+A (the input tool cannot hold down and A together).
- Item script speed (Dec 12). An item's script (hitboxes, events) has its own speed, `ItemMotionAnimcmdModuleImpl::set_fix_rate`, apart from its animation speed. The mod sets it per move and never resets it, so the game's own moves kept the last value.
  - Crazy Hand spider crawl (Down+A over the stage, status 80): its script kept the speed of the move before (up to 4.75), so the hits came out at animation frame ~46, while the hand was still rising. The script now follows the animation speed. Seen (CPU): hits from frame 110, when the hand comes down. Not yet seen: a player-started crawl (same code).
  - Finder (team stage shrink): the game plays the animation at 2.16x easing to 1x, but the script ran at the old speed, so the stage shrank after the animation ended (frame ~224 of 227). Both hands' scripts now follow the animation. Seen (CPU-started): `dead_range` starts shrinking at frame ~155 and is done by ~175, about 1.9 s into the 2.9 s move.
  - Finder shrink time (Dec 16). The mod put the stage back to full size the moment both hands left the Finder. The game's own Crazy Hand counts the shrink down himself (`finder_shrink_frame`, 600 frames from the end of the shrink) and then brings back the camera, the blast zones and the screen flames. The mod now leaves that to him, and restores the stage itself only when the Finder stops before the shrink is done or Crazy Hand is gone (logs `restored=false` for a normal finish, `Crazy Hand left during the shrink; stage restored` for the last case).
    - Seen (test-only trigger, hands treated as one team in a free-for-all, 3 stages): blast zones stay at (-150, 150) for about 600 frames after the shrink, then return to (-240, 240) together with the flames. A Finder called during a shrink starts again from the full stage and does not stack. Crazy Hand knocked out one second into the shrink: the stage still came back on time (601 frames). Match ended during a shrink: the next match started at full size.
    - Not yet seen: the mod's own restore (Crazy Hand's item removed mid-shrink, or a Finder interrupted before the shrink is done); a real Team Battle with this version; stages other than Battlefield forms.
- Boss bar order (same setup, `BOSS_HP_BAR = true`). With Master Hand and Crazy Hand on one team, Master Hand's bar is on top (with the pair icon the game draws its list bottom to top, so Master Hand's entry is swapped into the second slot; logs `[PB][BossBar] Master Hand's bar moved to the top`). The game drops the entries before GO and the mod lists them again; the game reuses a freed entry's memory, so a re-listed row could match another row's old entry and that boss was never listed again (both bars read MASTER HAND). Rows whose entry was reused are now cleared. Seen: MASTER HAND top, CRAZY HAND bottom, each bar following its own hand's damage. Not yet seen: Master Hand and Crazy Hand on opposing teams.
- Which bosses get the two bars (Dec 16, `BOSS_HP_BAR = true`). The game has two bars and the first two bosses to load took them, whatever their team; Galeem and Dharkon load after most bosses, so a third boss often had one of theirs. Now two teammates come first, then Galeem + Dharkon or Master Hand + Crazy Hand, then order of arrival. Galeem is always on top and Dharkon at the bottom (Master Hand over Crazy Hand as before). A boss that arrives later takes over the bar of one that comes second to it, whose damage card comes back. Logs `entry <a> takes entry <b>'s bar` and `bars put in order: <top> over <bottom>`.
  - Only the two-hand icon (11) is drawn bottom to top (0x138fdc0 compares the icon with 11); the light-and-dark icon (12) is drawn top to bottom.
  - Seen (Team Battle, 3 fighters, Marx always loads first): P1 Galeem + CPU Dharkon vs CPU Marx, and P1 Dharkon + CPU Galeem vs CPU Marx: GALEEM over DHARKON with the light-and-dark icon, Marx on a damage card; each bar emptied with its own boss. P1 Galeem + CPU Marx vs CPU Dharkon: GALEEM over MARX, Dharkon on a damage card. A Mii + CPU Galeem vs CPU Marx: GALEEM over MARX.
  - Not yet seen: the hands with a third boss; three bosses each on their own (unit test only); a bar changing hands after GO; `BOSS_RESPAWN = true` with three bosses.
- Entrance music (`CINEMATIC_BOSS_ENTRY = true`). The stage music is silent from the countdown setup through the bosses' entrance and fades back in (15 frames) when the fight starts, using the game's own `app::kozukatasight::set_bgm_volume`. Logs `[PB][Intro] stage music silent for the entries` and `stage music back on`. Seen in the logs only (not heard). The track keeps playing silently, so it comes back mid-song, not from the start. Not yet checked: a match with no boss entry (the music should never go silent).

- Giga Bowser entrance (Dec 12, `CINEMATIC_BOSS_ENTRY = true`). As a fighter, Giga Bowser starts the battle standing (`wait` from the first countdown frame), so there was no entrance to wait for. While the countdown waits he is now put into the game's own boss entrance (`FIGHTER_STATUS_KIND_BOSS_ENTRY`, motion `boss_entry`, 450 frames, Classic mode's), with either `GIGA_BOWSER_NORMAL` setting. His boss item's entrance camera (kind 398) is not loaded in a regular battle, so the battle camera frames it. Seen: P1 Giga Bowser vs a CPU with `GIGA_BOWSER_NORMAL = true`: `Giga Bowser 0x0 plays his boss entry`, dark aura, flash, Giga Bowser appears, released at frame 450, no countdown, he could act. Not yet seen: `GIGA_BOWSER_NORMAL = false`, a CPU Giga Bowser, Giga Bowser with another boss.
- Galeem and Dharkon joint entrance camera (Dec 12). The game places the pair at (80, 70) and (-80, 70) for the whole joint entrance. Galeem's own entrance camera, used before since the pair camera is not loaded, is choreographed for one boss in the middle: it cut to empty ground and sky and left both bosses half out of frame. The joint entrance now plays with the battle camera. Seen: Team Battle P1 Galeem + CPU Dharkon (blue) vs a red CPU: `kind 421 has no entry camera loaded; entries play with the battle camera`, both bosses fully in frame for most of the entrance (the first ~4 s is the stage close up while they appear), released at frame 550.

## Release Gate

- Solo All-Star intro: with WOL Master Hand as the only player, pause a live
  fight and select Retry twice. Capture Ready with the boss model visible
  before GO. Separately let the fight end and use Retry from the results
  screen; neither that path nor a two-player run substitutes for this check.
- All-Star CPU roster (Ryujinx 1.4.0, SSBU 13.0.5, Smashline 1.6.8):
  with the individual boss slots enabled, the unpatched Giga opponent mapping
  produced an unselected CPU Giga in Mario's opening wave on Battlefield. With
  the mapping cleared, the wave was Mr. Game & Watch, Pac-Man, Donkey Kong,
  and Mario. Explicitly selecting Giga still spawned him as P1 against those
  opponents, including on Retry. This tests the opening roster, not endurance.
- All-Star endurance: with Smashline 1.6.8, the earlier WOL Master Hand
  candidate reached 217 KOs on first launch and 570 on relaunch in the same
  Ryujinx process; both runs were deliberately stopped. These are not
  physical Switch results or a long-run test of the subsequent roster change.
- Galeem/Dharkon as CPU targets (Dec 11, 13.0.5 Ryujinx): the hidden DRACULA2 decoy is gone. The CPU AI builds its boss-target list from items with the boss trait but skips Kiila, Darz and their manager by kind (mask 0x400801 tested at +0x311174); its position switch (+0x2fa054) also has no branch for them. Two inline hooks (`light_dark::install`) let a visible Galeem or Dharkon through and give it Galleom's branch (hit center). Seen in game: P1 Dharkon vs CPU Pikachu, Dharkon was listed with a moving position and Pikachu hit his core; while his puppet was out he was not listed and Pikachu fought the puppet; he was listed again once back. P1 Galeem was listed the same way, and on the final build a CPU Mega Man hit Galeem's core. The hooks find their code by searching the game text for those exact instructions (`[PB][LightDark] CPU targeting hooked at 0x311160, 0x2fa04c` on 13.0.5); 13.0.4 is not checked, and if its code differs the log says CPUs will not target the two bosses.
- All-Star Smash (issue #98): cold boot with the usual memory settings and WOL Master Hand. Play past 100 KOs and the previous failure time twice; repeat with a vanilla fighter under the same setup. Record KO count, elapsed time and the last thread/error on failure. The November 13 Ryujinx run hit `MapPhysicalMemory() = LimitReached` on `ResInflateThread`; the recording alone cannot establish the same cause on Switch. Repeat on hardware before closing.
- Extended All-Star control: the December 5 Ryujinx 1.4.0 run with debug on still faulted after the 363-KO capture; the same binary with debug off reached 512 KOs and was stopped manually. On the new build, leave debug **on** and compare fight time (exclude shader compilation). Expect one live result-roster baseline per round reset and raw lookup traces during selection transactions, not continuous battle lookups. A single long pass cannot identify the cause of either crash.
- With only the supplied Bosses folder, standalone slots, Giga enabled and the supplied amiibo mappings, check the Skyline log: `[PB][UILayoutPatch]` should show a 2097152-byte buffer and `[PB][Amiibo]` a 1048576-byte buffer. Confirm the layout loads and all eleven amiibo rows are added. Condensed/custom installations retain the previous reservations. Smaller reservations are not proof that the All-Star crash is fixed.
- In the same standalone setup on 13.0.5, check both `[PB][UIDatabase]` rows: character (`0x2100e411d9`) and stage (`0x21ca0da3ed`) should each reserve 1048576 bytes, not 12582912. Verify actual file sizes, the boss slots, and secret stages. For 13.0.4, custom/condensed setups, or additional mod folders, those two reservations should stay at 12582912. For repeat-launch failures, distinguish a fault before fighter entry from a fault while replacing opponents.
- Classic routes: check that each shipped `ui/param/standard/standard_route_*.prc` is registered once, then enter a boss's Classic route and verify its intended first round and opponent, not Mario's route.
- 13.0.5 Figure Player results: finish matches with an ordinary FP against a vanilla fighter, Master Hand and Giga Bowser, with the FP both winning and losing. Verify GAME, results, and FP save/reload (use a test FP). Repeat with a custom roster. Opponent indices 112 and above must not be recorded in the fixed-size fought roster; other FP data should still save. The game-code change must not install on 13.0.4.

Before packaging a release build:

- Training menu, SSBU 13.0.5 / Ryujinx 1.4.0: P1 Galeem vs Pikachu could
  open, close, and reopen the menu. P1 Dharkon vs Joker could change CPU
  damage to 1, restore it to 0, and resume. The fix skips the CPU action
  setter only when Training passes a null controller. In the reverse roles,
  Mii Gunner vs CPU Galeem reopened the menu and quit back to character select.
  Against CPU Dharkon, setting damage to 1 changed 400 HP to 399, restoring 0
  returned it to 400, and play resumed. 13.0.4 and Switch hardware not tested.
- Regular 3-stock elimination, boss respawns disabled: on the failing build,
  P1 Dharkon vs a fighter had five roster entries, including an inactive
  boss-owned summon entry with one stock. In a diagnostic build that skipped
  native summon reservations, the CPU targeting helper was still present.
  P1 Dharkon vs Fox and P1 Galeem vs Ridley each lost, showed the correct
  winner, and accepted input through results back to stage select. Disabling
  the summoning attack is **not** the release fix.
- Earlier proof of concept (not the release implementation): in a Dharkon vs Dr. Mario
  Stock match, starting Ditto's native wait state on an item owned by Dr. Mario
  produced a separate active Dr. Mario in entry 7 with the Metamon fighter
  flag. The roster count went 2 -> 3 -> 2 on expiry. This verifies a real
  temporary fighter, not arbitrary character selection or controller transfer.
- 13.0.5 regular Stock, main Ryujinx 1.4.0 profile, NRO `6a769098427e`:
  use down taunt as either boss on a stage with ground. The puppet is a
  separate light/dark Link, Fox, Samus or Captain Falcon, not the opponent
  or the CPU tracking helper. With debug logs, compare the bound child ID
  with both the boss item ID and the opponent's fighter ID. Check that
  attacks come from the puppet and that the boss accepts input after expiry.
  P1 Galeem vs Wolf bound a separate Link; P1 Dharkon vs Marx bound a separate
  Fox. Both bosses could also quit through No Contest and return to stage select.
  Final KOs gave CPU Wolf the win over Galeem and CPU Zelda the win over
  Dharkon; both results screens accepted input back to stage select.
- Hands-off rage regression: temporarily set each boss to 100 HP and its
  rage threshold to 10 damage. Bring the boss within range, then release
  all controls. Galeem (vs Wolf) and Dharkon (vs Marx) each played rage,
  logged one automatic teleport and returned visibly without a guard or
  attack input. An ordinary vanish, interrupted move or KO is not a rage return.
- Puppet lifecycle, 13.0.5 regular Stock, main Ryujinx 1.4.0 profile, NRO
  `17dcb5c1cb7f`: the boss plays its own 180-frame cast (Galeem `0x1469f80726`,
  Dharkon `0xe12fc6e34`; Galeem's motion runs 720 frames on Dharkon), then
  hides. Hidden, its damage must not change and it must not move. The puppet
  lives 480 frames. At 150 frames left it shows the native
  `sys_explosion_sign`; at 0 it enters `SUICIDE_BOMB` (409) with the native
  light/dark blast. The boss then teleports back, staying hidden through the
  vanish half so it never shows at its hidden spot. A puppet KO'd early (e.g.
  off the edge) also returns the boss. P1 Dharkon vs CPU Galeem and P1 Galeem
  vs CPU Dharkon both passed. Overlapping summons bound one `human=true` and
  one `human=false` child, and stick input moved only the player's puppet.
  With both bosses at 60 HP, a final KO went to results; the loser's card
  lists the HP death as one self-destruct. Pause > Quit with a live puppet
  ended in No Contest. In Training the native summon and the Training menu
  (CPU damage 0 -> 1 -> 0, close and reopen) still work. 13.0.4 and Switch
  hardware not tested.
- Puppet look and warning (Dec 7, 13.0.5 regular Stock): the light/dark look comes from the puppet type in the fighter-entry load request (byte `+0x24`; Ditto copy 1, Galeem's puppet 2, Dharkon's 5, set by `kiiladarzmanager::load_summon_fighter_*` through `0x1652f70`, which calls the entry loader `0x653240`). A boss's Ditto load is rewritten to 2 or 5, gated on the exact Ditto call site. Do not tint the model: Ditto's own copy look is the lavender silhouette seen in earlier builds. With that type the game draws the black puppet with the red rim (Dharkon) or the white glowing puppet (Galeem), and once the mod feeds `SUMMON_LIFE` / `SUICIDE_BOMB_READY_FRAME` it plays its own warning and enters `SUICIDE_BOMB` (409) by itself, so the mod's own warning effect runs only for a plain Ditto copy (the countdown sound: see Dec 11 below). The type does not make the game tick the life counter: with the mod's countdown removed, the puppet never blew up. Seen in game: P1 Dharkon's Captain Falcon, Link, Samus and Fox puppets and P1 Galeem's Fox and Captain Falcon puppets all had the native look and bound `human=true`; the Dharkon puppets that were steered followed the stick. On the final logic, a Dharkon Fox and a Galeem Captain Falcon each played the game's own warning and blew up near 480 frames with 409 already set when the mod's count reached 0. Label notes: `0xde28e7116` is `sys_machstamp`, a leftover the game clears at the warning, not an aura.
- Drop-in and countdown sound (Dec 11, 13.0.5 regular Stock): the native summon starts its fighter at the item's position plus `summon_fighter_fighter_offset` (0, 10) with `sys_zakomii_in` (a column of light) and the boss's appear sound (Galeem `0x18ccecf813`, Dharkon `0x17ebb84f53`), and the fighter falls in (status 14, FALL). The mod's puppet now starts 60 above its landing point (straight below the boss) in FALL with the same effect and sound; seen falling about 60 units to the platform, the effect alive for 20+ frames, the appear sound playing. The countdown sound (`0x1ebe9a26bd` light, `0x1d6a483045` dark) never plays from a Ditto-loaded puppet: the game's own call and the mod's (`play_se` returned `0xffffffff`) both fail, while the native Training puppet plays it from 150 frames left through 409. So the boss plays it from 150 frames left (playing through 409) and stops it when the puppet is released (not playing afterwards). Checked by `is_playing`, not by ear.
- Return and steering, 13.0.5 regular Stock, main Ryujinx 1.4.0 profile, NRO
  `28924abaf59c` (sha256 prefix): with rage at 15 damage, Galeem (179/179) and
  Dharkon (174/174) finished rage before the teleport, and both summons
  returned without a pop. A human Dharkon steers the centipede head with the
  stick (2 units/frame, up to 6 degrees/frame); up, right, down and left were
  followed and the body trailed it. Until the first stick input, and for a
  CPU Dharkon, the game's own homing runs. Control ends at head frame 400 so
  the native exit dash still ends the move.
- Additional coverage: a full roster (eight entries) with a summon. On 13.0.4
  the replacement summon intentionally does not install; its native
  controller layout has not been verified.
- All-Star Smash, P1 Galeem (main Ryujinx 1.4.0 profile, SSBU 13.0.5): release NRO `823cf96ae4cf` reached 5 KOs before in-match Pause > Retry and 7 after. Retested on `ae2c7c3d6ed3` on Battlefield Rathalos: after in-match Pause > Retry, Mr. Game & Watch, Pac-Man, Donkey Kong and Mario were all present at 0 KOs. In that same restarted fight, Luigi, Little Mac, Duck Hunt and Ice Climbers were all in play at exactly 4 KOs.
- All-Star Smash, P1 Dharkon (same profile and game version): from a live match select **Pause > Retry**, not Retry on the results screen. Expect Mr. Game & Watch, Pac-Man, Donkey Kong and Mario to enter at 0 KOs. Defeat all four and verify four new opponents in play. On `823cf96ae4cf` only Mr. Game & Watch appeared after Retry; the body-only diagnostic dropped from five fighter entries to two, while the helper-only diagnostic retained five. On release NRO `ae2c7c3d6ed3`, all four openers appeared after Retry and Little Mac, Duck Hunt, Ice Climbers and Luigi were fighting at exactly 4 KOs. A second consecutive Pause > Retry restored all four openers again. Not an endurance or Switch hardware test.
- Boss HP HUD (13.0.4 and 13.0.5): in Stock, 700-HP Galleom taking 11 damage should read 689 HP. A regular fighter beside him keeps its percentage. Swap player/CPU, select two Galleoms at different health, then use Pause > Retry and play a regular Mario on the same slot. Check both the number and the unit.
- Check Dracula's transition from phase-one HP to phase-two HP; check native Stamina, normal Giga Bowser, and `BOSS_HP_HUD = false` against the original HUD. For a custom pool above 999 the three-digit layout intentionally keeps the native percentage for that pool.
- Boss HP colour (13.0.5, Galeem 400 HP): the number stays white down to half HP, then fades to orange (35%), deep orange (20%) and red (10%), and reaches the game's 170%+ dark red at zero. Seen in game: white at 340/400, orange at 86/400, red at 6/400. The hit flash still plays on top. Regular fighters keep the native damage colours.
- Boss stacking (Dec 8, 13.0.5 regular Stock, `BOSS_STACKING`): a boss row has `color_num = 1`, and the CSS refuses a second token on a fighter with no free color (seen: a CPU token stayed in the hand over a taken Crazy Hand). The roster callback now gives each standalone item boss 8 colors that all copy slot 0's `c/n/group` indices, so every copy is the boss's own costume. CSS art is per slot (`chara_N_<name>_0K.bntx`), so `config.json` `share_to_added` points slots 1-7 at slot 0 for chara_0/1/2/3/4/7/12 of every boss except Master Hand (441 paths). Do not also list those paths in `new_dir_files`: ARCropolis panicked at boot ("Adding files to dir infos"). Master Hand's slot 1-7 paths are the condensed slot's boss art, so with stacking on and the condensed slot off the plugin serves his slot-0 art through file callbacks. Seen in game: Crazy Hand + CPU Crazy Hand (both panels, both VS splashes, two bars), and Master Hand + CPU Master Hand + 2 CPUs (both panels and both damage cards show Master Hand). Also seen: the results screen shows both Crazy Hand copies with their art; with `BOSS_STACKING = false` the CPU token is refused on a taken Crazy Hand; with the condensed slot on (stacking is skipped there) all eight variants show their own art and name. Not checked: 13.0.4.
- Condensed slot names (Dec 8): `msg_name.msbt` had no `nam_chr1_04_masterhand`, so the Ganon variant's CSS panel had a blank name (true since at least the 2023 copy). Added it ("Ganon") and the missing `nam_chr3_03/04/05/07_masterhand` (GALEEM, GANON, RATHALOS, MARX, same as chr2). Seen in game: the panel reads Ganon. Not checked: where chr3 shows.
- Cinematic boss entry (Dec 8, 13.0.5 regular Stock, `CINEMATIC_BOSS_ENTRY = true`): the VS Ready/GO sequencer update (0x156be30) is held while any boss item is still in its first entry motion; the featured boss's native entry camera (0x4eb940, kind written to boss manager data +0x128) is started on the first held frame and its frame set to the boss's motion frame, since entries start about 35 frames before the sequencer. Entry speed-ups for Marx, Rathalos, Master Hand and Crazy Hand go through `boss_intro::entry_rate`. Seen in game: Dracula alone (native camera, released at frame 420, then 3-2-1-GO; since Dec 11 no countdown), Ganon alone (released at 235), Master Hand + CPU Galleom (Galleom's camera, released at 265), Master Hand + CPU Crazy Hand (Master Hand's camera, both entries at full speed, released at 265), Rathalos + CPU Marx (Rathalos's camera; the hold lasted until Marx finished at 574). No crash in any. Bug pass (Dec 8): the game has other Ready/GO variants (boss battles, two more modes and one more class), which call SEQ_INIT but never SEQ_UPDATE, so nothing held their countdown while the entries ran at full length past GO. SEQ_INIT now checks the object's vtable (0x5070528, its init/update slots checked at install) and only that battle gets full-length entries and the hold. A boss first seen already in `wait` no longer holds the countdown until LIMIT. With `BOSS_HP_BAR = false` the boss manager is now opened by this feature too. Seen after the fixes: Galeem + CPU Marx (Marx's own camera, released at 574, Galeem entered at GO), Ganon with `BOSS_HP_BAR = false` (camera played, released at 235), Toon Link + CPU Master Hand from Random (released at 265), Toon Link + CPU Sora (no boss: countdown after 6 frames). Not checked: a real Master Hand + Crazy Hand team battle (see the paired entrance note below), CPU World of Light Master Hand (its FOR_BOSS_START entry counts as Master Hand's), time modes, other modes with the option on, 13.0.4 (the option logs and stays off). The HUD stays visible during the entry; the native boss battle hides it.
  - Respawn fix (Dec 8): a boss that respawns after GO (`BOSS_RESPAWN`, Training, Squad Strike) enters through the same status, so with the option on its respawn played the full-length entry. Full length is now limited to before GO. Seen in game: Marx with 5 HP and `BOSS_RESPAWN = true` played his full entry before GO, and after the CPU KO'd him he was back in about 4 seconds.
  - Stamina (Dec 9, 150HP - 1 Stock ruleset): P1 Master Hand held the countdown, played his camera and released at frame 265, the same as in Stock. The boss uses the ruleset's 150 HP (by design), so the fight is short.
  - Paired hand entrance (Dec 9): the joint `entry2` entrance started at 1.5x speed before the countdown was set up, and the countdown is set up only after it starts, so the hands never got full speed and the entrance timed out at 180 frames. The CPU hand then went to its AI while the camera was still on the entrance (released at frame 249). The entrance now re-reads `boss_intro::entry_rate` every frame, and its timeout is 400 frames (`entry2` is 359). GO still ends it at once, so with the option off nothing changes. Tested with a temporary build that let the pair form across teams, P1 Master Hand + CPU Crazy Hand in a 3 Stock free-for-all: both hands played the whole `entry2`, the entrance ended `native_entrance_complete`, released at frame 325, no crash. Not checked: a real team battle (the character select would not add a third CPU in this setup).
  - Pair camera (Dec 10): the pair used Master Hand's single entry camera. The game's own two-hand entrance camera is `entry2.nuanmb`, picked by START_ENTRY_CAMERA when the manager's kind is Crazy Hand (361) with variation 1 (data +0x12c). When the featured hand is playing `entry2`, `boss_intro` now writes Crazy Hand + variation 1. Seen in game (Team Battle, P1 Master Hand + CPU Crazy Hand vs a CPU, both on red): `camera for kind 361 variation 1`, the camera framed both hands for the whole entrance, no crash, in all four team matches played (four different stages).
  - Light and dark pair, longest entrance, no countdown (Dec 11, 13.0.5, `CINEMATIC_BOSS_ENTRY = true`): (1) A Galeem or Dharkon created before GO with the other on its team now gets item variation KIILA_DARZ / DARZ_KIILA (3), so both play the game's joint `entry2` (545 frames). The first one waits on frame 0 until the other is in `entry2` (`boss_intro::light_dark_entry_rate`), so they stay in step (seen: frames 55/56 ... 535/536). The game's pair camera (START_ENTRY_CAMERA with KIILADARZMANAGER, 0x1a5) reads the kind's loaded files without a null check, and in a normal match they are not loaded: the first try crashed at 0x4eba8c. `boss_intro` now checks the kind table entry (+0x38) first and falls back to the featured boss's own camera. (2) The camera follows the boss with the most entry frames left, picked after a 10-frame wait so a CPU's boss is counted. (3) When the entries end, the sequencer is set to battle started, timer 0, state 4, as the game's boss-battle sequencer does: no Ready, no 3-2-1-GO. Seen in game: Team Battle P1 Galeem + CPU Dharkon (red) vs a CPU (blue): both `joins its partner's entrance (variation 3)`, the joint entrance played in step with Galeem's camera, released at frame 550, the fight started with no countdown and both bosses went to their attacks. P1 Marx + CPU Galleom: Galleom (565 frames left) was featured over Marx (215), released at 574, no countdown, both fought. Not checked: the game's pair camera (not loaded), Galeem or Dharkon alone, three or more bosses, 13.0.4.
- Stick release drift (Dec 8): Galeem and Dharkon zero a tiny leftover stick value when the stick is let go. The left/down side tested `x < 0.0 && x > 0.06`, which is never true (found by clippy), so a small left or down pull could keep them drifting. It now tests `> -0.06`, the same as the right/up side. Not checked in game: the QA keyboard cannot make a small stick value.
- Entry id clamp (Dec 8): `boss_helpers::entry_id` now clamps the fighter entry id to 0-7, and the 22 places in the boss modules that read `FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID` themselves and indexed per-entry arrays with it now go through it. A bad id (negative or 8+) used to index out of bounds, which aborts the game. It changes nothing for valid ids. Played in game on Dec 9 (Stamina, KO credit and paired entrance matches) with no crash.
- KO credit (Dec 9): a boss that fell off the stage counted as a self-destruct (Master Hand vs CPU Richter: SDs -1, Richter KOs 0). The boss item takes the hits, not the hidden host, so the host's damage log had no attacker. Each frame `boss_helpers::credit_boss_attacker` now reads the attacker from the newest live boss item that entry acquired (`app::wilycapsule::get_damage_attacker_id`, 0x1651a20) and gives it to the host with `DamageModule::set_attacker_info`. Seen in game: Master Hand vs CPU Steve ends Master Hand Falls -1, SDs 0, Steve KOs 1; log `[PB][KoCredit] ... attacker=0x10000`. Not checked: 13.0.4, team battles, a boss KO'd by an item with no owner.
- Boss names in other languages (Dec 10): the mod shipped a whole English `msg_name.msbt`. ARCropolis loads one whole file, so another mod's `msg_name` replaced it (the boss names went missing), and in every language it replaced the game's own text with English. The names now ship as `Bosses/ui/message/msg_name.xmsbt`, a patch of the 197 added labels that ARCropolis merges into whatever `msg_name` loads, in every language. Seen in game (13.0.5): Spanish with the patch showed the boss names and Dracula played; Spanish with a conflicting full English `msg_name` mod plus the patch showed the merged names and Galeem played. The reported crash (Spanish, no name file, picking Dharkon, Galeem or Dracula) did not reproduce: Dharkon and Dracula were picked and played to results with no crash. Not checked: other languages, real hardware.
- WOL Master Hand with Master Hand (Dec 10): WOL's item kind 422 (`ITEM_KIND_PLAYABLE_MASTERHAND`) borrows Master Hand's model, so a match with both kinds finalized that model twice at teardown and the results screen crashed. Kind 422 also reads P1's controller during its attacks, whoever picked WOL. WOL now asks for kind 352 (`ITEM_KIND_MASTERHAND`, driven by the plugin) unless it is entry 0 and no other entry loaded a Master Hand. Seen in game: P1 WOL vs CPU Master Hand logged `requested_kind=352`, played, reached results with WOL winning, and backed out to stage select. Not checked: a second human controlling WOL. Replaced Dec 18: the shared, twice-freed data is Master Hand's effect file, and WOL stays on kind 422 (see the Dec 18 entry).
- Squad Strike turns (Dec 10, Tag Team 3 vs 3): only the first fighter's pick was cached, so a boss picked 2nd or 3rd came in as plain Mario. `selection::follow_squad_turn` now reads the squad's fight order (13.0.5 table at text+0x530A9F0, 0x1428 per team, 5 rows of 0x1C8) whenever the plugin sees a new current fighter, and maps the n-th Mario/boss fighter it sees to the n-th Mario/boss in the order (plain fighters never reach the plugin, so they are skipped).
  - Dracula came in on the revival platform's height and floated out of every fighter's reach for his whole turn. His spawn now drops to the floor under an airborne host (`aim::floor_below`), at match start nothing changes.
  - Dracula's death check forced DEAD again on a host the game had already moved to STANDBY. In Squad Strike that host's stock is the next member's, so Dracula's death also KO'd the 3rd fighter and lost the match. It now leaves a STANDBY host alone, like `request_hidden_host_stock_drain`.
  - Seen in game (Mario -> Dracula -> WOL Master Hand vs 3 CPUs, Dracula at 1 HP per phase): `[PB][SquadTurn] entry=0 host=1 ... boss=0x1020ddd1f9`, Dracula stood near stage level, died once (DEAD -> STANDBY, no repeat), then `host=2 ... boss=0x1aa4af9031` and WOL acquired kind 422 in player mode; WOL moved and attacked on P1's input. Not checked: squad results screen, 5 vs 5, Elimination rules, a boss picked first, a CPU squad with bosses, 13.0.4 (the table offset is 13.0.5 only, so 13.0.4 keeps the old behavior).
- Scrolling stages (Dec 10): eight bosses (Dracula, Ganon, Galleom, Rathalos, Marx, Galeem, Dharkon, both Hands) clamped their host, and a player's boss, to `±|dead_range.x|` and `±|dead_range.y|` (the right edge read as the height), and the flying bosses' hover band was built the same way. On a stage whose camera moves, that box stays at the origin, so the host is put under or beside the live blast lines. The nine copied clamps are now one `boss_helpers::keep_boss_in_dead_range`. It keeps the old box but cuts it to 40 inside the live `dead_range`, and uses the live range once the camera has moved past the old box. The flying hover band and `aim`'s steering box use the same cut. Battlefield-form stages get the same box as before (unit tested). Seen in game: P1 Galeem vs CPU Peach on Rainbow Cruise followed the stage through the ship, platform and checkered sections for about 1.5 minutes, no host death. Not checked: the same stage on the old build, Icicle-style upward stages, ground bosses on a scrolling stage.
- Hand team moves (Dec 10): the six team moves (Bark, Clap/Punch, Electroshock, Double Finger Beam, Scratch, Finder) were built from motions, teleports, playback-rate hacks and forced end frames, so the hands drifted apart and some ended early. They now run the game's own compound statuses, as when both hands fight you in Classic Mode: Master Hand's status is requested first, then Crazy Hand's once Master Hand is in it, and the move is released only when both hands have left their statuses (`hand_team_step`, unit tested). The native statuses check the partner two ways, so both are pointed at the real pair, and only while a team move is running: Crazy Hand reads Master Hand's id from its own table (key 0xe93e39d19, getter at item +0x37ab10, restored after the move), and Master Hand reads its owner (`app::item::owner_id`, answered with Crazy Hand's id). Finder no longer aborts when one hand finishes first; it waits up to 120 frames for the other. Seen in game (Team Battle, P1 Master Hand + CPU Crazy Hand vs CPU Yoshi/Zelda, a temporary build cycling each move): every move logged `native_pair_complete` (Finder `normal_complete`), with the phase changes of Scratch and Electroshock one frame apart on each hand, Clap ending within 2 frames on both, Beam within 17, Finder within 16 (it caught Zelda: 56% to 95%). The CPU Crazy Hand's own Clap and Beam take the same path. Not checked: two human hands, a hand KO'd mid-move, 13.0.4 (the hooks install only behind the 13.0.5 build id).
- Hand team moves through Crazy Hand's compound wait (Dec 11, 13.0.5 Ryujinx): the game's protocol, as traced in game: Crazy Hand's COMPOUND_ATTACK_WAIT (99; item +0x368ac0/+0x368c30) tells Master Hand "prepare", Master Hand's AI then enters its own COMPOUND_ATTACK_WAIT (101), whose setup (+0x53aad0) answers "ready" (`ITEM_MASTERHAND_MESSAGE_KIND_COMPOUND_READY`). Crazy Hand then sends the move (2 punch, 4 bark, ...), Master Hand's handler (+0x52adc0) switches into its half even from the player status 149, and Crazy Hand starts its own half. The mod requests only Crazy Hand's wait (an inline hook writes the move and partner into its table), requests Master Hand's wait itself 2 frames later (a player hand has no AI to do it), and, because Master Hand's own "ready" never takes effect here (cause not traced), sends "ready" once after both hands have waited 20 frames. No teleport, no shrink flag, no direct status requests. Seen in game with P1 Master Hand + CPU Crazy Hand vs CPU Daisy: Finder, bark, punch, double finger beam, electroshock and scratch blow each entered both halves on the same frame about 42 frames after pairing and ended `native_pair_complete`; the Finder stayed in its status 155 frames and ended on its own (`normal_complete`). On the final build a CPU-started double finger beam fired from both hands in step. Not checked: player Crazy Hand with a CPU Master Hand, and the punch and bark by eye.
- Hand team moves started by a player Master Hand, entrance spot, Down+A steering (Dec 11, 13.0.5 Ryujinx): (1) the player's shock, bark and scratch (and a CPU Master Hand's) no longer request Master Hand's own half directly; they only set the move, and the pair driver starts both halves through Crazy Hand's compound wait. Before, Master Hand played its half alone while Crazy Hand waited, then the player block's "motion `wait` → controllable" put Master Hand back in DEBUG_WAIT (149) mid-move. Both hands' player blocks and their "`wait` → controllable" now skip while a team move holds the pair. (2) When the paired entrance is moved to the stage centre, it keeps the host's height but now also uses the centre's x: it was anchored at P1's spawn (x 53), so the pair sat right of centre. (3) Down+A's palm slam homing (`PAA_TSUBUSHI_HOMING`) is an `aim.rs` Slide move: once the stick is pushed sideways the player moves it along the floor under it. Seen in game (P1 Master Hand + CPU Crazy Hand on red vs a blue CPU): pair rebased to ±48.69 around x 0; player-started electric shock entered both halves on the same frame (144/136) and stepped together (145/137, 146/138) to `native_pair_complete`, no 149 during the move; CPU-started punch, double finger beam and Finder also in step. On a test build with the slam on the jump button, `[PB][Aim] ... st=85 player steers` and the slam landed at the far right with the CPU on the left. The jump/taunt team moves still fire only while CPU Crazy Hand is idle (wait statuses), so many presses do nothing. Not checked: bark and scratch started by the player (same path as the shock), the Galeem/Dharkon return fix below.
- Galeem/Dharkon return after a roster summon (Dec 11): the boss stays hidden until its native TELEPORT plays the appear motion (`teleport_end`, 0xc57f0d485); before, it was shown during the vanish half and showed its bind pose (T-pose) for a frame. Not checked in game.
- Boss entrance sounds (Dec 11, 13.0.5): entrance motions play their sounds through ACMD `PLAY_STATUS` (status sounds). Two ways they went silent: (1) the hands' team entrance moves both hands out of the entry status (Crazy Hand 143, Master Hand 149) one frame after entry2 starts, which cut `se_boss_crazyhand_master_crazy_entry` and `..._entry_voice` after one frame; (2) a status sound started on an entrance's first frame is sometimes dropped by the game one frame later, with no stop call on the item's SoundModule (seen for WOL Master Hand's laugh in 3 of 3 runs, and for Galleom's entry once in 3). `entry_sound` hooks `PLAY_STATUS` (0x22b4288) and, for a boss item in its `entry` or `entry2` motion, calls `play_se` instead, unless that sound is already playing on the item (the team entrance can start twice in one frame). The team entrance stops each hand's solo laugh and entry sound when it switches to entry2 (`stop_single_entrance_sounds`). Seen in game with a probe build: as ordinary sounds, the team entrance sounds ran 257 and 343 frames across the status change. Ganon 360, Galleom 385, Rathalos 515, Marx 714, Dracula 426, solo Master Hand laugh 191 and entry 322, solo Crazy Hand laugh 210 and entry 322 all ran to their natural end. Replaying the dropped WOL laugh, whoosh and Galleom entry as ordinary sounds one frame later ran them 189, 322 and 399 frames, none looping. Not checked in game: the final build of the general hook (the screen locked before that run), a WOL Master Hand player entry (it skips the entrance motion, so it has no entrance sound), 13.0.4 (the hook installs only on 13.0.5).
- Pair bar icons (Dec 11, `BOSS_HP_BAR = true`): two boss rows on the same team pick the game's pair variation for the icon (hands: 1, Galeem + Dharkon: 3; hook at 0x138fcdc). Seen in game: P1 Master Hand + CPU Crazy Hand (red) vs CPU Sora showed the two-hand icon with CRAZY HAND on the top bar and MASTER HAND below, and the top bar drained with Crazy Hand's HP. P1 Dharkon + CPU Galeem (red) vs CPU Pac-Man showed the light-and-dark icon. Different teams keep each boss's own icon.
- WOL Master Hand and the boss bar (Dec 10, `BOSS_HP_BAR = true`): P1 WOL vs CPU King Dedede showed no bar and WOL's own HP card (400.0 HP, dropping to 368.2 as he was hit). The log listed no bar rows. Nothing changed in code: `playable_masterhand::hud_cap` never registers WOL with the bar.
- Squad Strike results (Dec 10, Tag Team 3 vs 3, Battlefield form): P1 Sora/Kazuya/Terry vs a CPU squad of Dracula (1st), WOL Master Hand, Marx. Dracula KO'd all three; the Victory screen showed the Blue Team with all three boss portraits, the 0-3 scoreboard listed them in order, and Continue went back to stage select. No plugin errors in the log. This covers the results screen, a boss picked first and a CPU squad with bosses from the Squad Strike notes above.
- Not reproduced, need steps (Dec 10): Giga Bowser freezing in Stamina with 1 stock (5 variants tried), and WOL Master Hand / Dracula not respawning after being "removed" in Training (explained and fixed Dec 17: see "Training respawn" below).
- 13.0.4 boot (Dec 8, Ryujinx with the v1966080 update): the plugin logged `version=13.0.4` for the selection and hand hooks and booted to the title with no crash. No match was played on 13.0.4.
- Boss HP bar (Dec 7, 13.0.5 regular Stock, `BOSS_HP_BAR`): the game's Classic Mode bar across the top with the boss's name. Seen in game: Dharkon and Crazy Hand alone, and Crazy Hand with a CPU Ganon (two named bars). It drains with the game's own curve (the top half of the HP fills 70% of the bar: 288/400 showed about 61%). With `BOSS_RESPAWN = true` it refilled for stocks 2 and 3. A Ryu match showed no bar and played normally.
  - Icon and card (Dec 7): Crazy Hand as P1 against a CPU Kirby showed the Crazy Hand icon at the bar's left end, CRAZY HAND above the bar, and no P1 damage card at the bottom (Kirby's card unchanged). The icon comes from the game's own layout pick: `ICON_KIND` (0x138fcc4) gives the setup switch the boss's item kind. The card is the battle HUD pane `p{n}` (n = fighter info +0x41e4, plus 1), its visible bit cleared every HUD frame.
  - Centred cards (Dec 8): Crazy Hand + a CPU Inkling put Inkling's card in the middle. Crazy Hand + two CPUs (Ike, Mewtwo) spread the two cards evenly around the middle (this build used the even-spread fallback). The game's animations reset each card's translate every frame, so a moved card gets its own local matrix (pane +0xa0, flag bit 5) and keeps the game's y and scale. Stock card x (13.0.5 logs): 2 players -390/350, 3 players -644/-20/604, 4 players -610/-202/206/614. The remaining cards take the layout for that many players, 1 card goes to -20. Unknown layouts (HUD mods) spread evenly over the cards' width.
  - Final layout and 4+ cutoff (Dec 8): Crazy Hand + two CPUs (Dark Pit, Young Link) logged `[(-644, boss), (-20 -> -390), (604 -> 350)]`, the game's 2-player spots, and looked right. Battles with 4+ fighters keep the normal HUD: `FighterManager::entry_count` is read once at the first boss frame (before any summon adds an entry) and from 4 on there are no rows, so no bar and no hidden or moved cards. Crazy Hand + three CPUs showed all four cards (Crazy Hand's 620.1 HP) and no bar; log `4 player(s); bar off`.
  - How it works: `boss_bar.rs` gives every battle HUD the boss bar (config +0x2c) and opens the boss manager gate (`cbz` at 0x134b15c). It puts a shared_ptr entry per boss item into the manager's list (+0x110). The bar shows `ITEM_INSTANCE_WORK_FLOAT_HP` over `_HP_MAX`. Item HP stays the 999 damage sensor, so the max HP is rewritten every frame to carry the real fraction.
  - The game empties the list once before GO, and drops an entry when its item goes at a KO (bar state 4). The row is added again, put back in its own slot, and the bar state set back to 1 so the game reads the list again. The game's own boss battles (flag already set) are left alone.
  - Respawn fix (Dec 8): when the game was already re-reading the list (state 1) as a row came back, `restart` stayed set, the bar never got its start flag (both bars gone) and `showing 2 row(s)` logged every frame. A restart now also sends state 2 (READY) back to 1. Crazy Hand + CPU Crazy Hand + CPU (HP 30, `BOSS_RESPAWN = true`): every KO logs one `showing 2 row(s)`, the top bar refilled to full after a respawn, the bosses' cards stayed hidden and the one card stayed centred.
  - Late boss fix (Dec 8): a boss whose item arrives after the bar is showing (Dharkon's entrance) got no row read, so it had no bar. Adding a new row once the bar is shown now sets `restart` too. Seen in game: Crazy Hand + CPU Dharkon shows both bars.
  - Not checked: Stamina mode (no bar by design), 13.0.4.
- Frame cost (Dec 8, 13.0.5 Ryujinx, timed with `GetSystemTick`): the plugin's steady cost is about 200 µs per boss host per frame, about 2% of a frame for two bosses; the death voice mute is about 80 µs of that (35 sound calls; the names are now hashed at compile time). The hitches come from elsewhere:
  - `DEBUG_BOSS_LOGS = true` gives 3-4 ms spikes (each log line goes to the TCP logger). Turn it off for play.
  - A Galeem/Dharkon puppet summon that loads a fighter not already in the match stalls about 62 ms on the load. Fixed Dec 17, see the last entry.
  - The boss item load at the entrance takes about 190 ms. This is the game's own load.
  - Not measured: 13.0.4, real hardware.
- Two human bosses (Dec 8, 13.0.5 Ryujinx, P2 on spare keyboard keys): P1 Crazy Hand + P2 Crazy Hand, and P1 Marx + P2 Ganon. Both entries logged `control_source=human` with their own boss item. Holding one player's stick moved only that player's boss, and each player's A attacked with only their own boss; two bars showed each time. Not checked: both players pressing at once, 3-4 humans, team moves between two humans, 13.0.4.
  - Ryujinx setup for this: the game's own `games/01006a800016e000/Config.json` overrides the main config's `input_config`, and a keyboard shared by two players needs `allow_duplicate_device_assignment = true`. Restore both files after.
- Stick control, human bosses only (13.0.5, main Ryujinx 1.4.0 profile, NRO `5fb4cbecead6`). Each move runs natively until the first stick push; CPU bosses are unchanged.
  - Ganon: steer the homing bomb; pick the landing spot of the big jump and the jump slash (big jump 92 -> -80, the left floor edge); turn the laser beam, then slide it.
  - Galleom: pick the large jump landing (no crash at take-off), turn the tank rush, steer the missiles.
  - Galeem: fly during the crush-down hover and the missile volley (139 -> -100).
  - Rathalos: steer the back-jump fireballs (one curved from down-left to straight up).
  - Marx: fly during the facet eye laser (0 -> -183, 138); steer the follow eyes.
  - Dharkon: move the tentacle pierce aim point; every tentacle turns toward it.
  - Master Hand / Crazy Hand: slide the drill; it stops at the floor edge (-77).
  - Master Hand / Crazy Hand paper plane (Dec 7, 13.0.5 Training): the game redraws the plane from its own path every frame through `PostureModule::set_pos_2d`, so the stick offset is added in a hook on that call (2nd+ write per frame only). Seen in game: Master Hand steered both ways and through the dive with one smooth step per frame, and the offset held after release; Crazy Hand steered to x -134. CPU hands untouched.
  - Master Hand / Crazy Hand drill: no stick control during the start or Crazy Hand's dip; steering starts only once the hand is off screen (Master Hand logged its first steer at y 109.8, Crazy Hand at the climb, y 25.7) and lasts through the fall.
  - Dracula: push away from the target during the rush wind-up; the rush runs that way (mirrored).
  - Galleom's double-arm press does not move natively, so it has no stick control.
  - Also check: a boss that starts past a ledge (Ganon at x=110) can still slide back over the floor.
  - Stage box (Dec 7 build `a91e6e9ff138`): Galeem, Marx and Dharkon steered moves and Dharkon's aim point stay in the box their own flight uses (`dead_range` x ∓100, y from 160-|dead_range.y| to |dead_range.y|-100), not a fixed ±220. Battlefield-form stages report `dead_range` (-240, 240, 192, -140), so the box is x ±140, y -80 to 140. Seen in game: a steered Galeem static-missile volley stopped at x=-140, then at y=140. Marx's facet laser can no longer reach x=-183. A boss that a move carried outside the box is never pulled back in; it can only move inward.
  - Ganon's shield: with either stick side held it gives the laser turn jump; shield alone gives the plain turn jump (seen in game). The laser side was not checked: the QA keyboard cannot hold the stick and shield together. Before, two checks sent opposite requests in the same frame, so only one side worked.

1. `cargo check --all-targets`
2. `cargo skyline package`
3. Run at least the Mandatory Smoke Checklist on all bosses touched by the change
4. Run targeted boss notes for any boss with special handling
- CPU Galeem, Dharkon and WOL Master Hand fight for real (Dec 16, 13.0.5 Ryujinx): CPU Galeem/Dharkon run the game's own boss AI (`light_dark::cpu_frame`; `item::variation` set to LIGHTMAP/DARKMAP); a CPU WOL Master Hand is the real playable hand driven by `wol_pilot`.
  - Seen: solo and team fights, rage, team attacks, wins, results; WOL hand beat an idle Mii 3-0; the match ends when both bosses of a team die, with a human or CPU teammate keeping their stocks; per-match reset reaches every slot in a rematch.
  - Also seen (Dec 16, later runs): bosses come back after their summoned fighter leaves (65-84 frames); CPU WOL hand dies and the results are right, also with a normal Master Hand in the match, with a player WOL hand, and against an active CPU Duck Hunt; player Master Hand + CPU Crazy Hand vs CPU Dharkon (paired bar, Master Hand on top); player Galeem, Dharkon and WOL hand move, attack and (Galeem, Dharkon) summon and return.
  - Fixed: a CPU Marx or normal Master Hand hovered in one spot for good when its AI picked a spot under a platform, because `clamp_flying_boss_floor` kept lifting it. The clamp now skips CPU bosses. Marx also starts from the native WAIT and no longer gets MOVE_STRAIGHT again each time he becomes controllable. Seen after: Marx used his moves for 3000 frames, Master Hand for 4300.
  - Fixed: a player's Galeem or Dharkon drifted and teleported again after a teleport with no input. They now rest in TRANS_PHASE, which hovers in place (`light_dark::rest`), and the game's own teleport from there is refused (`refuse_idle_pick`).
  - Fixed with it, both leaving a player's boss invisible until the next input: the game's own rage at half health (it never ends; the mod's starts at `*_RAGE_HP`), and the end of a Galeem stun below half health.
  - Seen (Ryujinx, 13.0.5): each boss idle for 20+ seconds after teleports, stun at full and at half health, rage, a Dharkon summon and return, team attack led by a player Galeem; CPU Galeem and Dharkon still fight.
  - Fixed (Dec 17): a second Galeem or Dharkon stayed invisible and was wiped and restored about every 300 frames. Each asks the game `can_exist` as it spawns and removes itself when one of its kind is already out; `light_dark::install` makes both answer yes.
  - Fixed with it: (1) when one of two same bosses on a team died, the game emptied the bar slots of every boss of that kind and both bars closed. A boss still fighting goes back in its own slot (`boss_bar::list`). (2) a CPU Galeem or Dharkon whose AI picked a move in the very frame it died kept fighting with 0 stocks; `boss_helpers::insist_on_death` asks for the death again until it starts.
  - Seen (Ryujinx, 13.0.5): player + CPU, player + two CPUs (one dies, the rest fight on), both for Galeem and Dharkon, and player + three CPUs for Galeem: every copy visible, moving and attacking, right results, no crash; a Galeem summon with three out; the title demo with two CPU Galeems, which used to crash as it ended; two Crazy Hands on a team, one dies, the other's bar stays.
  - Not checked: 13.0.4, real hardware, three bosses with no teams.
- World of Light map, Galeem and Dharkon (Dec 17, 13.0.5): the map shows their whole body (`ITEM_KIND_KIILA` / `ITEM_KIND_DARZ`, scale 0.02) instead of the core and the centipede.
  - Why it crashed: each reserves player entries (Galeem 5-7) for the fighters it summons, with no controller behind them. As a map loads it sets every reserved entry's state and reads that missing controller (+0x655fb8). `mob_smash::no_puppets` leaves out the reserve, load and stats calls on stage 0x139 (and in All-Star and regular Smash, as before).
  - Seen (Ryujinx): the crash without the fix on a fresh map load; with it Galeem loads fresh, both picked through Party > Fighter, walking, Tilt, Full Map and the menu; Dharkon into the final battle (Galeem's own summon still works there), quit, and back on the map.
  - The staff roll still uses the core and the centipede. Not checked: 13.0.4, real hardware, walking into a sub-area.
  - Re-checked after the startup crash fix below moved these hooks into `mob_smash`: Galeem and Dharkon load on the map, no crash; a Galeem summon in a regular match still works. Walking was not re-checked (the test input doesn't reach the map).
- Classic Mode (Dec 17, 13.0.5):
  - Fixed: a crash (game+0x46b6cc) when a CPU foe aims at a boss with no current hurtbox (index -1), as after Continue. The game only looks there for a target of kind Galleom, Ganon, Dracula, Dracula 2, Marx or Rathalos, and Galeem/Dharkon through our hook. `light_dark::cpu_target_pos` sends those lookups down the Master Hand path until a hurtbox exists.
  - Fixed: Continue ended the fight at once, again and again. Its new host starts in DEMO, which was not taken for a new round, and is put in REBIRTH at GO, which the boss modules read as a lost stock. `mario_boss_dispatch_frame` drops it in (FALL) instead.
  - Seen (Ryujinx): lose and Continue with Marx (three in a row, two rounds), Master Hand, Rathalos, WOL Master Hand, Galeem, Giga Bowser (own path, no change needed) and Link; the next round after a win; Quit, results and back to the select screen.
  - Not checked: 13.0.4, real hardware, Continue on a later round's boss or bonus stage, Squad Strike.
- Boss deaths and the end of a match (Dec 17, 13.0.5):
  - Fixed: after GAME! the winner's boss spawned a second time. A rule for replays took any host standing in WAIT after the match for a new round, and the winner's own host can stand there too. Only a new host counts now (`retry_host_start`).
  - Fixed: a boss whose AI or script picked a move in the very frame it died lost its only death request and kept fighting while its stocks ran out. Marx, Ganon, Galleom, Rathalos, Dracula, Galeem and Dharkon now die through `boss_helpers::request_death`, and `insist_on_death` asks again until the death starts, never after: Marx (64, 94) and Rathalos (64, 123, 124) leave DEAD for later stages of their own.
  - Seen (Ryujinx), each death request overwritten with WAIT on purpose: before, Marx attacked through GAME! and a second Dharkon came out; after, all seven (both of Dracula's forms) lose one to three frames, die once, and no boss spawns after GAME!. The hands and WOL Master Hand can't keep fighting: their item goes or stops and the stocks drain at once.
  - Seen: every way back into a fight still gives the boss its body: World of Light "Continue? > Rematch" (a fresh fighter load), Century Smash Pause > Retry (`pause_retry_fresh_wait`) and results Retry (`retry_host_start`). Spirit Board and DLC boards reload everything.
  - Not checked: 13.0.4, real hardware, Giga Bowser (he already asks every frame).
- Formerly permanent limits (Dec 17, 13.0.5 Ryujinx):
  - HP number (Dec 17): a boss that is out shows 0.0 HP while the match goes on, instead of its full HP (the game wipes the damage of a host that lost a stock; `boss_bar::observe` returns the boss's own). At GAME! the cards keep their last number instead of switching to a percentage (`BossHud::keep`). Seen: Crazy Hand, Master Hand, Giga Bowser (boss rules), Galleom, Ganon and Dracula in 4-player matches; with `BOSS_RESPAWN = true` 0 then full at each new life; in Training, 0 then full after a KO.
  - Loser's HP bar: a boss that lost its last stock keeps an empty bar through GAME!. Seen: Marx; Galleom with one stock and with three (`BOSS_RESPAWN = true`, refilled for stocks 2 and 3, empty after the last); Dracula KO'd in his second form (by log).
  - Summon stall: the frame that swaps in a fighter from outside the match went from 73-88 ms to 26-38 ms. The sound bank of the fighter that leaves is freed once the sound thread lets go of it, its leftover weapons are cleared one per frame, and the Ditto item files load early. Seen: 8 Galeem and 6 Dharkon summons, and the same fighter 5 times in a row. 13.0.5 only.
  - Galeem + Dharkon team timing: the boss that finishes first waits for the other (`HOLD_LIMIT`, 120 frames). Seen: Chaos Rush and Twin Torrent, both roles. Twin Summon doesn't wait.
  - WOL Master Hand plays in Training with no crash; only the README still said he was off.
  - Giga Bowser's Final Smash: Bowser Bomb, Whirling Fortress, forward smash, seen in Training with a forced Smash Ball. A CPU Giga Bowser drops the charge, like every CPU boss.
  - Dracula's amiibo preview: the amiibo screen loads no boss params, so the position lists that both of his forms sort as they start are empty, and `lib::L2CAgent::sort` reads null on an empty list. `skip_empty_sort` leaves an empty list alone. Seen: shown, put away and scanned again (no crash), then a Stamina match with the figure player. Master Hand's preview still works.
  - Two hand pairs (`HAND_TEAMS`, one per Master Hand): four hands on one team did punch + scratch and punch + punch at once, and CPU-picked Finder + finger beam and shock + punch, all ending `native_pair_complete`. One pair against Marx and Galleom: joint entrance and finger beam as before.
  - Not checked: 13.0.4, real hardware, sound by ear after a summon.
- Results screen (Dec 17, 13.0.5 Ryujinx):
  - Fixed: the loser panels were empty for bosses. Each panel is its own picture, filmed at (1000 + 100 * rank, 0, 300) and cut out by transparency. The boss item was in no panel's picture, its idle script pulled it back to the stage edge, and items write no transparency. It now takes its fighter's picture number and blending (`match_host_result_view`), its position is held while the results stage is up (`hold_presentation_pos`), and each boss has its own size (`loser_panel_fit`).
  - Fixed: Galeem and Dharkon are shown, as winner and as loser. Their models sit 60 to 96 units behind their origin, so a fixed spot only worked in one of Mario's three victory shots; `fit_to_camera` places them from the camera and turns them toward it.
  - Fixed (`pose_giga_bowser`): Giga Bowser has no winning or losing pose, so he stood with his arms straight out; only his tail fitted a loser panel; and the game hides a second Giga Bowser after about 8 seconds. He idles, is sized for the panel or the camera, and stays visible. The camera follows a fighter, so its tracking of him is switched off before he is moved.
  - Seen: all eleven bosses as loser (Dracula after both forms); Galeem and Dharkon as winner, between them in all three shots; Galeem as CPU winner; Galeem + Dharkon and Galeem + Giga Bowser as a winning team; the player losing; two Master Hands and two Giga Bowsers in one match; results, a second match, and results again; a normal fighter's panel unchanged. No crashes.
  - Fixed: Rathalos and Galleom as winner often showed only their legs, and Galleom, Ganon and the hands could be small or behind the name. Every boss winner is now placed from the camera (`boss_middle_and_height`) and turned to face it from its own spot.
  - Fixed: in a team win where the teammate was already knocked out, the game's own winner list leaves the teammate out, so the boss was framed as a lone winner on top of it. `shown_winners` counts the fighters in the main picture instead.
  - Seen: Rathalos, Galleom, Ganon, Dracula (also as CPU), Marx, both hands, WOL Master Hand, Dharkon, Galeem and Giga Bowser as winner; Galleom with Rathalos, Giga Bowser or Marx as a winning team, with and without the teammate knocked out.
  - If the blend function isn't found in the game's code, the panels stay empty as before.
  - Not checked: 13.0.4, real hardware, more than four fighters.
- Startup crash (Dec 17, 13.0.5 Ryujinx): about 3 in 100 launches crashed 1.7 s in, while the plugin installed its hooks. Four `kiiladarzmanager` functions (entry, light and dark load, fighter stats) were hooked twice, in `mob_smash` and in `light_dark`. Hooking a hook copies the first hook's jump as if it were code, and when that address happened to decode as a load instruction the hook library read a bad address. Each is now hooked once, in `mob_smash`. Seen: 28 launches after the fix, no crash and no function hooked twice in the log.
- Galeem and Dharkon with `BOSS_RESPAWN = true` (Dec 17, 13.0.5 Ryujinx): they lost every stock at their first knockout, because `spend_hidden_host_spare_stocks` (written when the game wouldn't bring them back) ignored the option. It now leaves their stocks alone when the option is on. Dharkon also needed `DEAD` cleared at REBIRTH: his dead boss stays out in STANDBY, so the spawn never saw him gone and he was killed again as soon as he came back. He now forgets it and the normal spawn brings in a new one; Galeem already had his own rebirth step.
  - Seen: P1 Galeem alone (3 lives, then results); P1 Galeem + CPU Dharkon (each comes back, Dharkon's 3 lives, then results); P1 Dharkon + CPU Galeem; Galeem + Dharkon as one team against Marx + Crazy Hand, each knocked out while the other was alive, then all their lives spent and Blue Team wins. No crashes. With the option off nothing changes (both paths are behind it).
  - Not checked: 13.0.4, real hardware. Training, Stamina and summons: see the next three entries.
- Training respawn (Dec 17, 13.0.5 Ryujinx): a CPU sent to DEAD by script is removed from Training for good (a plain CPU too), and Galeem or Dharkon stays in STANDBY while the other is alive, so a CPU boss, and Galeem or Dharkon as P1, never came back after a knockout; Galeem and Dharkon never even ended their host's life there. With `BOSS_RESPAWN = true` a CPU Marx came back and died at once, over and over. Now a boss host in Training goes straight to REBIRTH (`boss_helpers::host_death`) with its damage wiped (`init_damage`: a dead boss's item keeps adding its lost HP to the host, past the 999% `damage` reports, so `heal` can't); Galeem and Dharkon end their host's life there too; and `config::boss_respawn()` reads the option as off in Training.
  - Seen: CPU Galeem, Dharkon, Marx, Galleom, Ganon and Master Hand each back twice at full HP; Dracula phase 1, phase 2, then back; P1 Galeem, Dharkon, Marx, Rathalos and WOL Master Hand back; P1 Dharkon with CPU Galeem alive. No crash.
  - Not checked: Training with `BOSS_RESPAWN = false` after the last change (same code path), Giga Bowser, 13.0.4, real hardware.
- Stamina with `BOSS_RESPAWN = true` (Dec 17, 13.0.5 Ryujinx, 150 HP, 2 stocks): a boss lost both stocks at its first knockout and the match ended. In Stamina a boss dies by the game's own knockout of its hidden host, which takes the stock and brings the host back at once. Fixed:
  - A dead boss's item kept passing its lost HP to the host every frame, which knocked the waiting host out again. The transfer stops once the boss is dead (every boss).
  - The new boss came in while the old one was still dying, and the old one stayed on the stage. `boss_helpers::hold_for_dying_boss` holds the host in STANDBY until the death ends, as in Stock; `host_death` then sends it to REBIRTH (its stock is already spent), and a host still in the game's DEAD to STANDBY (Master Hand asked for DEAD again at once and spent a second stock).
  - Dracula has less HP than phase one in a 150 HP match: his phase one death runs into the change to phase two, and his host waited forever. The death now ends there.
  - Galleom's death ends with him lying on the stage, and he stayed there next to the new Galleom, in Stock too. He is hidden at its end.
  - A boss knocked out in a long move ended its death at once, before it began, because its end-of-death mark read the old move's frame (P1 Marx, 231 frames in). `boss_helpers::death_pending` makes Marx, Ganon, Rathalos, Dracula and Galleom wait for the death to start.
  - Seen (CPU, P1 Galeem): Marx, Dharkon, Galleom, Ganon, Rathalos, Dracula (phase one), Master Hand, Crazy Hand, WOL Master Hand each lose one stock per knockout, come back with the old body put away, and the match ends at the last stock; P1 Marx, also knocked out 231 frames into a move; P1 Galeem knocked out by WOL Master Hand. With `BOSS_RESPAWN = false`, Dracula and Galeem are out at their first knockout and the match ends cleanly. No crash.
  - Not checked: Stamina with more than 2 stocks or other HP, Team or Squad Strike Stamina, Giga Bowser, 13.0.4, real hardware.
- Summoned fighter left behind (Dec 17, 13.0.5 Ryujinx): when Galeem or Dharkon was knocked out while their summoned fighter was out, the fighter started its blast and froze in it (status 409, frame 8), unseen but still hittable, for the rest of the match: one more each life. The blast only finishes while the lease is alive. A second after `abandon`, `remove_stray` removes it with the game's own `kiiladarzmanager::deactivate_fighter` (which reads the entry without checking it, so `mob_smash::remove_puppet` checks `is_activate_fighter` first).
  - Seen: P1 Dharkon knocked out twice mid-summon with `BOSS_RESPAWN = true`, each stuck fighter removed, the third summon the only one out; P1 Galeem summoning in each of three lives; a summon timing out normally. No crash.
  - Not checked: a CPU boss's summon, Team Battle, 13.0.4, real hardware.
- Summons in Stamina and the old known-issues list (Dec 18, 13.0.5 Ryujinx, release build plus test hooks):
  - Stamina 150 HP, 2 stocks: P1 Galeem knocked out mid-summon with `BOSS_RESPAWN` off ends the match, its fighter removed; with it on, one stock lost, the stuck fighter removed, Galeem back, a second summon ends normally (Galeem takes no damage while away), the last knockout ends the match. CPU Dharkon the same, its summon started through its own summon status. No crash.
  - Time 1:00: CPU Dharkon and CPU Galeem each win on time straight to results; a tie goes to Sudden Death. No crash. Squad Strike Tag Team: Sora, Galeem, Dharkon vs three CPUs; Galeem comes in after Sora, Dharkon after Galeem, the CPU team wins, the scoreboard shows all three portraits.
  - Sudden Death, fixed the same day: the boss items it brings back register hits but never lose HP (13.0.5), so a boss there is treated like a fighter at 300%: it starts at a tenth of its HP (its bar at 10%), the first hit on it ends it, and starting that low no longer sets off its rage (Galeem, Dharkon, Galleom). P1 Galeem vs CPU Dharkon and vs CPU Richter, P1 Marx, Rathalos and Galleom vs CPUs: each at a tenth (360/400, 540/600, 630/700), one hit, KO, results. A normal 3-stock Galeem vs Dharkon still takes damage hit by hit; Galleom still rages at his threshold.
  - Sudden Death froze every fighter (grey screen, nothing moves) with a player-controlled Marx, Rathalos or Galleom: their item stayed in the game's boss-start status after GO, and Sudden Death holds every fighter while a boss is in it. They now leave it at GO, as their CPU path and respawn already did; still controllable at once (a special right after GO attacks). All other bosses already left it.
  - Rage return: P1 Galeem's rage teleport comes back on stage; CPU Galeem's rage goes into its fighter summon first and comes back after. The rages at Sudden Death start in earlier test builds came from the HP cut tried then.
  - CINEMATIC_BOSS_ENTRY: a boss's entry sound ran about 4 s ahead of its animation (Marx's most clearly). The entries start while the battle is still loading, which then stalls about 4.4 s after the entry's one sound track has started. Each entry now starts over (its sound stopped, animation and sound from frame 0) on the countdown's first frame: Marx's 609 frames take 9.65 s with one copy of the track. Marx, Rathalos, Galleom, Dracula, Ganon, Master Hand, Crazy Hand and WOL Master Hand checked: restart, full length, fight starts, controllable; Marx with CPU Ganon restart together. Galeem and Dharkon alone enter at GO and are left alone.
  - Quick entries (`CINEMATIC_BOSS_ENTRY` off, the default): the entry's one sound track also started during the loading stall and ran several times longer than the sped-up entry (Marx 7x). It is now stopped as each quick entry starts; the cinematic entry still restarts it with the entry (Marx checked both ways).
  - Marx's death froze the camera for the rest of a match that goes on (four fighters): his dead reaction (item status 94) switches the camera manager to a fixed camera at (0, 25) meant for a death that ends the match. His death now calls the game's own `app::marx::revert_camera` once it is done. With three CPUs pinned at x = +-150 the camera follows them after he dies; a 1v1 and a Stamina 1v1 still play the normal finish and reach results. Galleom, Ganon, Rathalos, Dracula, Master Hand, Crazy Hand, Galeem, Dharkon and WOL Master Hand never froze it.
  - Squad Strike damage HUD: a boss that came in after a regular fighter showed Mario's face and name. The HUD asks for each new member's face by the fighter's kind, and a boss's hidden host is a Mario. A hook where the HUD's per-entry update reads that request swaps in the boss's own entry from the fight order. Tag Team Sora, Galeem, Dharkon: Galeem and Dharkon now show their own face, name and HP; the scoreboard lists all three.
  - Giga Bowser stuck in his entrance: with `CINEMATIC_BOSS_ENTRY` on he is put into Classic's boss entrance (`FIGHTER_STATUS_KIND_BOSS_ENTRY`, 407), which only Classic's boss battle ends. In a regular battle he stayed in it at its last frame for the whole match and could not be controlled. Once GO has passed he is now sent to WAIT (`gigabowser`, both `GIGA_BOWSER_NORMAL` settings). A CPU Giga Bowser skipped the entrance: a player's starts standing (WAIT), a CPU's walks in (`FIGHTER_STATUS_KIND_ENTRY`, 473), and only WAIT was taken; both are now. Seen: entrance released at frame 450, then he leaves it and runs on input; P1 and CPU Giga Bowser in one match, both playing the entrance and both acting after it; a CPU Giga Bowser alone against P1 Sora plays it and then fights.
  - Giga Bowser in Stamina, 1 stock (the old known issue "the game will freeze"): not reproduced in eight setups. P1 Giga Bowser knocked out by HP with each `GIGA_BOWSER_NORMAL` setting, with `BOSS_RESPAWN` on, and by falling past the bottom blast line; a CPU Giga Bowser knocked out; Giga Bowser winning; four fighters with two Giga Bowsers knocked out in turn while the match went on. Each reached GAME!, results, and back to the menus.
  - Giga Bowser's entry camera: his cinematic entrance played with the battle camera, since a regular battle never loads his Classic boss item (kind 398), whose files hold the camera. The intro now asks for that item's files (the game's own item loader, as Ditto's are preloaded for summons) and waits up to 120 frames for them. Seen: P1 Giga Bowser vs Sora on Battlefield, files not loaded at the start, loaded by frame 10, his entry camera played (close-up of him), the fight started at frame 450.
  - CPU WOL Master Hand never hit a player's WOL Master Hand: the CPU's hand aimed at each opponent's fighter, and a player's WOL hand leaves its hidden fighter behind except while flying, so it attacked an empty spot. It now aims at the opponent's hand. Both hands also start on one spot, where the CPU's hand turned around forever; right on top now counts as facing. Seen: P1 WOL vs CPU WOL, the CPU's hand followed P1's hand to the stage's left edge and attacked it, and beat an idle P1; also CPU WOL vs P1 Giga Bowser, and with the player's own save (400 HP Stamina, Yoshi's Island).
  - WOL Master Hand is always item kind 422 (`ITEM_KIND_PLAYABLE_MASTERHAND`), for a player and a CPU, in every match. The Dec 10 workaround (every WOL hand on kind 352 when a Master Hand was in the match, plugin-steered, and a CPU's on Master Hand's own AI) is gone, with its status mapping and steering code. The crash it worked around: kind 422 plays Master Hand's effect file (`effect/boss/masterhand/ef_masterhand.eff`, it has no effect folder of its own), so with both kinds the effect system registered that file twice (two resource slots, one file buffer; seen: slots 7 and 8, same file) and both finalized the same textures inside it when the battle's effects were cleared (`nn::vfx` ClearResource text 0xa4d10 -> Resource::Finalize 0x99da0 -> texture finalize 0x38df0, or the delayed memory pool free `ReleaseLater<nvn::MemoryPool>` 0x37de3e0). Seen with kind 422 + 352 on Dec 18: a crash on the way to results, and once a freeze leaving results. `shared_effects` hooks EntryResource (0xa4d90) and ClearResource: a second registration of a file already registered shares that slot's resource, and a clear empties a slot whose resource another slot still holds, so only the last one frees it (checked at load against 8 words of each function; unit tested). A CPU's hand gets its pad from `wol_pilot`; another player's hand (not Player 1's) reads that player's controller through the same hooks (kind 422 reads Player 1's pad by itself). Seen in game (13.0.5): P1 WOL (422) vs CPU Master Hand (352): `slot 8 shares`, results, `slot 8 let go`, back to stage select (twice); P1 Master Hand vs CPU WOL (422): the CPU hand attacked and won, results, back to stage select. Not checked: a second human controlling WOL (the test input drives Player 1 only), three or more players, a second match in the same session, 13.0.4.
  - CPU boss strength: every boss item got `BOSS_DIFFICULTY` as its level. A CPU boss now gets its character select CPU level as its AI slot reads it (0 to 100, `FIGHTER_AI_CP_LEVEL_*`), divided by 10; players keep `BOSS_DIFFICULTY`. The slot is found through text 0x60f320..0x60f334 and 0x313bc0/0x313bd0 (checked at load, same text in 13.0.4 and 13.0.5): FighterEntry+0x4178 -> +0x6c slot index, the AI manager global's table, slot +0xc0c. A CPU WOL hand also rests longer between moves at lower levels. Seen: a level 3 CPU read 21 (strength 2.1) as WOL on kind 352 and 422 and as Galeem; a human entry reads 100 with no AI. Not seen: another CPU level (the CSS level control could not be driven from the test input).
  - Second human and four fighters (Dec 18, P2 on spare keyboard keys): P1 WOL + P2 WOL had both hands on 422; P1's stick moved only P1's hand, and P2's stick and A moved and attacked only with P2's (x 0 -> -152, statuses 85/87/88). P1 WOL + P2 WOL + CPU WOL + CPU Master Hand: kinds 422, 422, 422, 352; `[PB][SharedEffects] slot 8 shares` then `let go`; the CPU WOL won; the results named CPU 3 WOL Master Hand and CPU 4 Master Hand. Two such matches and the two-player one ran back to back in one session, each through results to character or stage select, no crash.
  - Not checked: non-flat or rising stages again, 13.0.4, real hardware.

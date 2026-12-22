## Competitive Playable Bosses

[![Playable Bosses](https://github.com/NemesisSSBU/NemesisSSBU/blob/main/CompBossImg.png?raw=true)](https://www.youtube.com/watch?v=ANeSqWINP4E)

*This mod is compatible with WOL*

*Compatible with any gamemode*

*Compatible with many other mods*

## Boss Stats
```
ALL BOSSES HAVE ONE(1) LIFE
- Master Hand: 400 HP
- Crazy Hand: 400 HP
- Dharkon: 400 HP (enraged after taking 220 damage)
- Galeem: 400 HP (enraged after taking 220 damage)
- Marx: 400 HP
- Giga Bowser: 600 HP (No Knockback)
- Ganon: 600 HP
- Dracula: 660 HP (Phase 1: 160 HP, then Phase 2: 500 HP. In Stamina mode, give Dracula more than 160 HP or he can't reach phase 2)
- Rathalos: 600 HP
- Galleom: 700 HP (enraged after taking 385 damage)
- WOL Master Hand: 400 HP
```
Every value above can be changed in config.toml (the `*_HP` and `*_RAGE_HP` settings).

**Party HP:** a boss facing more than one opponent gets 50% more HP for each extra opponent (one boss against three players has double HP), capped at 999 so the HUD can show it. Teammates don't count, Stamina mode keeps the HP you chose, and the pool is locked at GO. Set `PARTY_HP_SCALING = false` in config.toml to turn it off.

**Boss HP bar:** in a battle with a boss, the game's own Classic Mode boss bar runs across the top of the screen with the boss's icon and name (two bosses get two bars; with three bosses, teammates get them first, then Galeem and Dharkon or Master Hand and Crazy Hand, and the third keeps a damage card), and the boss's damage card at the bottom is hidden. The other players' cards move to where the game puts them for that many players, so one player against a boss gets a single card in the middle, as in Classic Mode. Battles with 4 or more fighters keep the normal HUD: no bar, and every card stays, the boss's too. It drains as the boss takes damage, like in Classic Mode, and refills when a boss with `BOSS_RESPAWN` comes back for its next stock. It stays off in Stamina mode, in the game's own boss battles (which keep their own bar) and for World of Light Master Hand. Master Hand and Crazy Hand on the same team share one bar with the game's two-hand icon, and Galeem and Dharkon on the same team get the game's light-and-dark icon, as in the game's own battles against both. Galeem is always the top bar and Dharkon the bottom one. Set `BOSS_HP_BAR = false` in config.toml to turn it off.

**Boss stacking:** several players can pick the same boss, up to 8 copies, all in the boss's one skin (two Crazy Hands, four Galeems, and so on). Each copy has its own HP, moves and bar. Set `BOSS_STACKING = false` in config.toml to allow one copy of each boss again. The condensed BOSSES slot is unchanged; Giga Bowser already has 8 skins.

**Giga Bowser skins:** a skin goes in Giga Bowser's normal costume slots, `c00` to `c07`, as before 3.2.1, so older skins work as they are. The one in `c00` also shows on Bowser's Final Smash, whatever color Bowser is. Each color that no mod changes (no `fighter/koopag/.../c0N` folder in any mod) wears Playable Bosses' own copy, `c120` to `c127`, which keeps his taunt voice and leaves Bowser's Final Smash alone. Skins moved to `c120` to `c127` for 3.2.1 crash when they change models or materials: move them back down by 120. A skin mod can give him more colors too: his `color_num` in `ui_chara_db`, and new slots from `c08` up. Portraits keep their usual names (`chara_*_koopag_00` and up) and replace this mod's without a conflict message; a color without one shows his first. Effects per color (`ef_koopag_cNN.eff`) need the [One Slot Effects](https://gamebanana.com/mods/549058) plugin; without it every color has his normal effects (on game version 13.0.5; on older versions such a skin needs the plugin, or matches crash). Giga Bowser in Classic Mode and spirit battles wears the same slots. His taunts have sound: Bowser's voice, lower (silent on a color a skin changes). On the results screen he stands on the floor and roars once when he wins, instead of floating with the camera.

**Giga Bowser fast moves:** Giga Bowser keeps the slow pace of a boss: his jab hits on frame 25 and his smash attacks on frames 33 to 58. Set `GIGA_BOWSER_FAST = true` in config.toml and his attacks, specials and landings play twice as fast, with the same moves, damage and reach. His air up special (Whirling Fortress) then climbs about 80 instead of 47, and steers sideways as before. The ground up special and the jump and fall of his side special keep their own pace, so the side special carries foes as far as before.

**Cinematic boss entry:** the match waits while every boss plays its whole entrance at full speed, with the game's own boss-battle entrance camera, as when you face that boss in World of Light or Classic Mode. Then the fight starts at once, with no Ready or 3-2-1-GO, like the game's own boss battles. With several bosses the camera follows the one with the longest entrance left, and the match waits for all of them to finish. Master Hand and Crazy Hand on the same team enter together, framed by the game's own two-hand entrance camera. Galeem and Dharkon on the same team play the game's own joint entrance together, framed by the game's own pair camera from its first shot: the two wait, unseen, until that camera is on screen (a few seconds into the match), then start together. Giga Bowser plays his Classic mode boss entrance, with either `GIGA_BOWSER_NORMAL` setting, framed by the battle camera where he stands (Classic's camera for it only fits Classic's arena). As in Classic, Bowser comes in first, crouches in the lightning and turns into Giga Bowser: a stand-in Bowser that leaves as Giga Bowser appears. In a match with all 8 fighters there is no room for him, and Giga Bowser enters alone. Galeem or Dharkon alone still enter at GO, and a match with no boss keeps the normal countdown. Modes that run their own countdown, such as the game's own boss battles, are left alone. Game version 13.0.5 only (on other versions it turns itself off). Set `CINEMATIC_BOSS_ENTRY = false` in config.toml for a quick entrance and the normal Ready/GO.

## Boss Controls
Pick a boss on the character select screen and play it like a fighter. The stick moves the boss (flying bosses fly, Ganon, Galleom and Rathalos walk). "Up + A" means a tilt in that direction, "Up + B" a special.

The HP number under a boss stays white until it drops below half, then fades through orange to red, and goes dark red when the boss is almost out.

**Master Hand**
| Input | Move |
|---|---|
| A | Grab (near the ground) / Paint Ball (in the air) |
| B | Finger Gun |
| Shield | Teleport |
| Up + B | Satellite Gun (near the ground) / Paper Plane (in the air) |
| Side + B | Iron Ball |
| Down + B | Finger Laser |
| Up + A | Drill |
| Side + A | Slap |
| Down + A | Palm Slam (near the ground) / Energy Shot (in the air) |
| Left taunt | Spikes (near the ground) |
| Right taunt | Chakram |
| Down taunt | Finger Snap, or a team attack with Crazy Hand |
| Jump, Up taunt | Team attacks with a Crazy Hand on your team that faces Master Hand |

During a move: hold A in the Drill to spin faster, press A to bring the Palm Slam down, press B to fire the Finger Gun, press A to snap the Finger Snap.

**Crazy Hand**
| Input | Move |
|---|---|
| A | Dig (just above the ground) / Slap |
| B | Bombs |
| Shield | Teleport |
| Shield + B | Finder (with a Master Hand on your team) |
| Up + B | Fire Chariot (near the ground) / Look (in the air) |
| Side + B | Growing Finger |
| Down + B | Finger Laser |
| Up + A | Drill |
| Side + A | Slap |
| Down + A | Spider Walk (near the ground) / Grab (in the air) |
| Up taunt | Double Finger Beam (with a Master Hand on your team) |
| Down taunt | Flop (near the ground) |
| Left taunt | Gravity Ball |
| Right taunt | Paper Plane |
| Jump | Electroshock (with a Master Hand on your team) |

During a move: hold A in the Drill to spin faster, press A to pull the Growing Finger back.

Every boss's entrance sound now plays to its end: Master Hand's and Crazy Hand's laughs, and when both enter as a team, their joint laugh instead of the two solo ones. 13.0.5 only.

Team attacks between Master Hand and Crazy Hand are the game's own two-hand attacks, as when both hands fight you in Classic Mode: both hands move in step and the attack ends when both have finished.

**Galeem**
| Input | Move |
|---|---|
| A | Static Missiles |
| B | Cross Bombs |
| Shield | Teleport |
| Up + B | Exploding Shots |
| Side + B | Laser Rush |
| Down + B | Chasing Spears |
| Up + A | Threat |
| Down + A | Smart Bomb |
| Up taunt | Light Torrent |
| Left taunt | Crush Down |
| Down taunt | Summon a fighter |
| Jump | Twin Torrent, with Dharkon on your team |
| Grab | Twin Summon, with Dharkon on your team |
| Right taunt | Chaos Rush, with Dharkon on your team |

**Dharkon**
| Input | Move |
|---|---|
| A, Down + A | Tear Up |
| B | Cross Bombs |
| Shield | Teleport |
| Up + B | Centipede |
| Side + B | Space Rush |
| Down + B | Pierce |
| Up + A | Dark Pillars |
| Side + A | Gatling |
| Up taunt | Chasing Hammer |
| Right taunt | Dark Torrent |
| Down taunt | Summon a fighter |
| Jump | Twin Torrent, with Galeem on your team |
| Grab | Twin Summon, with Galeem on your team |
| Left taunt | Chaos Rush, with Galeem on your team |

In regular matches, **Summon a fighter** gives you control of the summoned light or dark fighter instead of the boss. It looks like the game's own puppets: white and glowing for Galeem, black with a red edge for Dharkon, and drops in from above in a column of light. About 8 seconds later it flashes a warning, ticks with the game's countdown sound and self-destructs, and the boss returns. In Training and other modes the game's own CPU fighter appears instead.

**Marx**
| Input | Move |
|---|---|
| A | Ice Bombs |
| B | Plant (press again during Fly Out to end it) |
| Shield | Teleport |
| Jump | Quad Cutter |
| Up + B | Thick Laser |
| Side + B | Facet Eye Laser |
| Down + B | Capillary |
| Up + A | Follow Eyes |
| Side + A | Fly Out |
| Down + A | Black Hole |

**Ganon**
| Input | Move |
|---|---|
| A | Laser Beam |
| B | Jump Slash |
| Jump | Back Jump |
| Shield | Turn Jump (tilt the stick for the Laser Beam version) |
| Up + B | Body Attack |
| Side + B | Homing Bomb |
| Down + B | Spin Slash |
| Up + A, Down + A | Thunder Slash |
| Side + A | Double Slash |
| Up taunt | Big Jump |
| Right taunt | Rising Slash |
| Left taunt | Turning Thunder Slash |
| Down taunt | Back Slash |

**Dracula** (phase 1, then phase 2 after his first form falls)
| Input | Phase 1 | Phase 2 |
|---|---|---|
| A | Fire Fill | Slash |
| B | Three-Way Fireballs | Step Slash |
| Shield | Teleport | Back Jump |
| Jump | | Back Jump |
| Up + B | Fire Pillars | Homing Shot |
| Side + B | Straight Fireball | Turning Shock Wave |
| Down + B | Rush | Step Strike |
| Up + A | Turning Three-Way | Squash |
| Side + A | Turning Three-Way | Triple Slash |
| Down + A | Turning Three-Way | Fire Shot |
| Up taunt | | Shock Wave |
| Right taunt | | Turning Slash |

**Galleom**
| Input | Move |
|---|---|
| A | Uppercut |
| B | Shoot |
| Jump | Rush Fall (tank form) |
| Shield | Turn |
| Up + B | Rush (tank form) |
| Side + B | Turning Grab |
| Down + B | Grab |
| Up + A | Hammer Knuckle |
| Side + A | Large Jump |
| Down + A | Double Lariat |
| Up taunt | Double Arm Press |
| Down taunt | Fall Down |
| Left taunt | Step Crush |
| Right taunt | Missiles |

**Rathalos** (Jump switches between the ground and the air)
| Input | On the ground | In the air |
|---|---|---|
| A | Tackle | Fireball |
| B | Back Jump Fireball | Charged Fireball |
| Shield | Turn | Turn |
| Up + B | Assault | Howl |
| Side + B | Back Jump Fireball II | Talon Dive |
| Down + B | Howl | Glide |
| Up + A | Triple Fireball | Triple Fireball |
| Side + A | Tackle | Triple Fireball |
| Down + A | Fireball | Howl |
| Up taunt | Charged Fireball | |

**WOL Master Hand**
| Input | Move |
|---|---|
| A, Shield | Finger Snap |
| B | Finger Gun |
| Up + B | Iron Ball |
| Side + B | Chakram |
| Down + B | Finger Laser |
| Up + A | Drill |
| Side + A | Slap |
| Down + A | Palm Slam |

### Steering with the stick
A human boss can steer many attacks after starting them. Until you push the stick, the attack behaves exactly as the game's own boss would.
- **Ganon:** Big Jump and Jump Slash land where you steer them (never off the stage); the Laser Beam turns to the side you hold, and Ganon walks with the stick while firing; Homing Bombs follow the stick.
- **Galleom:** Large Jump lands where you steer it; Rush charges toward the side you hold; Missiles follow the stick.
- **Dracula:** Rush charges toward the side you hold.
- **Master Hand / Crazy Hand:** the Paper Plane's flight path shifts with the stick, inside the stage. The Drill only steers once it has risen off screen, then through the fall, and slides along the floor.
- **Galeem:** Crush Down and Static Missiles fly where you steer them.
- **Dharkon:** Pierce aims at the stick, and the Centipede's head follows the stick.
- **Marx:** Facet Eye Laser flies where you steer it, and Follow Eyes chase the stick.
- **Rathalos:** fireballs follow the stick.

### Final Smashes
With items on, a human boss can break a Smash Ball by hitting it with any attack. The boss then glows gold; press B to fire its Final Smash. The camera zooms in, the boss can't be hurt during the move, and its attacks hit 1.5x harder.
- **Galeem:** two Light Torrents
- **Dharkon:** two Dark Torrents
- **Marx:** two Black Holes
- **Rathalos:** a Charged Fireball, then two Triple Fireballs
- **Ganon:** Thunder Slash, Spin Slash, Thunder Slash
- **Galleom:** Missiles, Double Arm Press, Double Lariat
- **Master Hand / Crazy Hand:** calls the other hand in for a Finder. Without the other hand: Iron Ball, Chakram, Finger Laser (Crazy Hand: Bombs, Gravity Ball, Finger Laser)
- **WOL Master Hand:** Iron Ball, Chakram, Finger Laser
- **Dracula:** Fire Pillars, Three-Way Fireballs, Fire Pillars; in phase 2 Shock Wave, Homing Shot, Squash
- **Giga Bowser:** Bowser Bomb, Whirling Fortress, forward smash (press B on the ground)

CPU bosses don't use Final Smashes: a Smash Ball a CPU boss breaks is lost. Set `BOSS_FINAL_SMASH = false` in config.toml to make bosses ignore Smash Balls.

### Light and dark team attacks
When Galeem and Dharkon are on the same team, either one can pull the other into a combo move. These start the way the game's own Galeem and Dharkon fight starts them: when both bosses are free, each is told it is part of the same attack, then given its half.
- **Jump:** Twin Torrent (Light Torrent and Dark Torrent at once, from paired positions)
- **Grab:** Twin Summon (both summon a fighter at once; off in All-Star, like the solo summon, and only when neither boss already has a fighter out)
- **Galeem's right taunt / Dharkon's left taunt:** Chaos Rush (Laser Rush and Space Rush at once)

If the partner is in the middle of a move, the combo starts when it finishes (it gives up after 5 seconds); you keep control meanwhile. In Twin Torrent and Chaos Rush, the boss that finishes first waits for the other, up to 2 seconds, so both are free together. A CPU Galeem or Dharkon also starts team attacks on its own, about one move in five. After a team attack ends, the next can start 8 seconds later. Training has no team attacks: the CPU is always on the other team. Whether they hurt your partner depends on the Team Attack rule.

### CPU bosses
A CPU Galeem or Dharkon fights with the game's own boss AI, like in World of Light. In regular matches they also summon fighters. A CPU WOL Master Hand is the same hand you play, with its own AI picking its moves.

A CPU boss's strength follows its CPU level on the character select screen (level 9 is the strongest, the same as `BOSS_DIFFICULTY = 10.0`). `BOSS_DIFFICULTY` in config.toml sets the strength of the bosses players control.

## Setup
Make sure you have a modded Switch or emulator, atmosphere, and ARCropolis.

## Requirements
[ARCropolis](https://github.com/Raytwo/ARCropolis/releases) (3.1.0 or newer: it loads the mod's `plugin.nro` from the `Bosses` folder)

[Skyline](https://github.com/skyline-dev/skyline/releases)

[NRO Hook](https://github.com/ultimate-research/nro-hook-plugin/releases)

[Guide ARCropolis Mods using Yuzu/Suyu Emulator](https://gamebanana.com/tuts/12827)

(FOR NEWEST VERSION, 2.0.0 AND AFTER):
[SMASHLINE 2.0](https://github.com/HDR-Development/smashline)
Tested with Smashline release 1.6.8 on Skyline, and with Smashline 2.0.1 on [ozone](https://github.com/WuBoytH/ozone/releases/latest) 1.1.3. Smashline releases 2.0.0 and later need ozone, which replaces Skyline; without it the game closes at startup.

(FOR OLDER VERSIONS, BEFORE OR EQUAL TO MOD VERSION 1.1.7):
[ACMD Hook](https://github.com/ultimate-research/acmd_hook/releases)
```
Make sure you have a modded Switch or emulator. Install Atmosphere, Skyline, NRO Hook, Smashline 2.0, and ARCropolis.

*Step 1*

- Unpack the .zip release file

*Step 2*

- Drag and drop the unpacked "ultimate" folder into the root of your Switch SD card. The plugin is `ultimate/mods/Bosses/plugin.nro`, so ARCropolis loads it with the mod.

*Step 3*

Go to the requirements section and install ARCropolis, Skyline, NRO Hook, and Smashline 2.0. Drag and drop those files within the plugins folder. This can be located at: sdcard --> atmosphere --> contents --> 01006A800016E000 --> romfs --> skyline --> plugins

*Step 4*

- Start the game and you should be good to go!
```
**Updating from 3.2.0 or older:** delete `atmosphere/contents/01006A800016E000/romfs/skyline/plugins/libcomp_boss.nro` from your SD card. Older releases put the plugin there. If both copies are found, the game says so at startup and neither copy runs.

## Warning

This mod no longer ships its own copies of the character select layouts, the CSS icon arrangement or the announcer files. It adds what it needs to whichever version is loaded, so custom CSS, 91+ slot and announcer mods work alongside it without ARCropolis conflicts.

This mod is NOT compatible in a multiplayer environment unless the other player(s) also have this mod installed.

We are NOT responsible for what happens to your Nintendo account! Please take precautions!

## Precautions to take
- If you feel on edge about using this mod, disconnect from WiFi while using mods in general.

- NEVER play this mod in an online environment without someone else using this same exact mod installed along with your other installed mods!

# GameBanana Page
Check out the [GameBanana Page](https://gamebanana.com/mods/457095)!

# Troubleshooting

*Is the game not starting?*
- Try clearing out other mods that you believe may be conflicting with this mod

*Does this work with Ryujinx?*
- Ryujinx is a little different as their mod folder is located within %appdata% --> sdcard --> atmosphere --> contents --> 01006a800016e000 --> romfs --> skyline --> (drag .nro files into here). Our mod is already simplified so that all you need to do is go into: %appdata% --> sdcard. While in the sdcard folder, drag and drop the mod files in. Be sure to install the required file listed above!

*If there's other issues*
- Please check the latest release descriptions. If your issue is not mentioned in those descriptions, please do NOT open up an issue on this GitHub page as this mod is done developing. Instead post a comment on the [GameBanana Page](https://gamebanana.com/mods/457095) (chances are we will not respond as we're done with Smash modding but other people may respond), and/or go to Ultimate Modding Discord server and state your issue there.

*Need targeted boss debug logging?*
- Set `DEBUG_BOSS_LOGS = true` in `config.toml` to print bounded CSS selection, result/visibility, Finder, Amiibo mapping/presentation profiles, boss damage-sync, and boss dead-status transitions.
- NRO name/base tracing is separate: set `DEBUG_AMIIBO_NRO_TRACE = true` as well. Leave `DEBUG_AMIIBO_NRO_SYMBOLS = false` unless a focused hardware trace specifically needs the bounded raw export-name scan.

## Known Limitations
- With two Master Hand and Crazy Hand pairs in one match, both pairs can do team moves at the same time, but only one pair at a time can do the Finder, because it shrinks the whole stage. Only one pair does the joint entrance.

## Stability Docs
- [Boss Invariants](docs/BOSS_INVARIANTS.md)
- [Regression Matrix](docs/REGRESSION_MATRIX.md)
- [Figure Player test results and hardware checks](docs/AMIIBO_TEST_MATRIX.md)

## Note to those that want to include this mod in their own mod pack
- Feel free to include this mod in your mod pack but you must also credit all of the people listed below in "Credit" and link this mod.

## I want to make mods! Do you know how?
- If you're interested in knowing how to make these types of mods, a widely known Smash Modder named [PiNE](https://github.com/FaultyPine) has created [this guide](https://docs.google.com/document/d/1y_JX5LNsQ8jUBfrghRkL8VkvfMWUIXSrrscM5qj7s6U/edit) that details all the necessary steps to begin creating your own mods for Smash.
## Credit
- [NemesisSSBU](https://github.com/NemesisSSBU)
- [GamerSubzero](https://github.com/GamerSubzero)
- [ClaudeRiegan](https://github.com/ClaudevonRiegan)
- [epicmartin7](https://github.com/epicmartin7)
- The way to bring up the game's boss HP bar in regular battles comes from [ssbu_dionysus](https://github.com/PropaSmike/ssbu_dionysus) (GPL-3.0)
## Credit for Giga Bowser CSS
Thanks to [KyoDusk](https://gamebanana.com/members/1834863) for the beautiful CSS of Giga Bowser!
- Check out their Game Banana page here: https://gamebanana.com/mods/368969
## Skyline documents
[Documentation for skyline-rs](https://ultimate-research.github.io/skyline-rs-template/doc/skyline/index.html)
* [Rust](https://www.rust-lang.org/install.html)
* [git](https://git-scm.com/book/en/v2/Getting-Started-Installing-Git)
* [Cargo Skyline](https://github.com/jam1garner/cargo-skyline)
* [acmd](https://github.com/ultimate-research/skyline-acmd.git)
* [Smash Script](https://github.com/blu-dev/smash-script.git)

# How to Use Boss Amiibos  

Competitive Playable Bosses adds unique Amiibo identities for the supported bosses.

You can go to amiibo.toml located within the ultimate/Bosses mod folder and change it to an already existing amiibo value (you can find their amiibo values online)

You can also scan the unique amiibo ID's found within amiibo.toml onto a NTAG215 to truly scan them in just as if they were real amiibos!

Below will be how to implement the unique amiibo ID's for virtual amiibo scanning.

## Ryujinx:

Navigate to Ryujinx/system/amiibo/Amiibo.json

Just before the closing square bracket, go one by one and replicate the way they're added (you can always ask an AI to follow this process, they're very good at doing this) add the amiibo ID's found within amiibo.toml.

After this, you will have the bosses located in your amiibo section for Ryujinx (be aware you may need to turn off the WiFi or prevent Ryujinx from grabbing refreshed amiibo data from where it fetches information.

For Switch virtual amiibo emulation if you're unable to do a NTAG215:

Going with emuiibo:

## Step 1 — Locate Your emuiibo Folder

Insert your Nintendo Switch SD card into your computer.

Navigate to:

```text
SD:/emuiibo/amiibo/
```

This is where emuiibo stores virtual Amiibos. 

## Step 2 — Copy the Boss Amiibos

Copy the provided Boss Amiibo folders into:

```text
SD:/emuiibo/amiibo/
```

You may also place them inside their own folder to keep things organized, for example:

```text
SD:/emuiibo/amiibo/Playable Bosses/
```

emuiibo supports Amiibos inside subfolders. 

Your folders should look similar to:

```text
SD:/
└── emuiibo/
    └── amiibo/
        └── Playable Bosses/
            ├── Master Hand/
            ├── Crazy Hand/
            ├── Dharkon/
            ├── Galeem/
            ├── Ganon/
            ├── Rathalos/
            ├── Marx/
            └── etc...
```

Each individual virtual Amiibo folder should contain the required emuiibo files, including:

```text
amiibo.json
amiibo.flag
```

Those files are what allow emuiibo to recognize the folder as a virtual Amiibo. 

## Step 3 — Start Your Switch

Put the SD card back into your Nintendo Switch and boot into your normal modded setup.

Make sure:

- Competitive Playable Bosses is enabled.
- emuiibo is enabled.
- Super Smash Bros. Ultimate is running with the mod loaded.

## Step 4 — Open the Amiibo Menu in Smash

From the Super Smash Bros. Ultimate main menu, go to the game's **Amiibo** section.

Once Smash is waiting for an Amiibo, open your emuiibo overlay.

## Step 5 — Select a Boss Amiibo

Inside emuiibo:

1. Make sure Amiibo emulation is enabled.
2. Open the Amiibo list.
3. Navigate to the **Playable Bosses** folder if you created one.
4. Select the boss you want.
5. Connect the virtual Amiibo.

Connecting a virtual Amiibo through emuiibo acts like placing a physical Amiibo onto the controller's NFC reader. 

Smash should now recognize the Boss Amiibo using the unique ID provided by Competitive Playable Bosses. (Remember, Dracula is the only minor exception, only visually, but he has his own amiibo still just like the other bosses).

## Troubleshooting

If your Boss Amiibo does not appear:

- Make sure the newest Competitive Playable Bosses is installed.
- Make sure the Amiibo folder is somewhere inside:

```text
SD:/emuiibo/amiibo/
```

- Make sure the individual Amiibo folder contains both:

```text
amiibo.json
amiibo.flag
```

- Make sure emuiibo is enabled before attempting to scan the Amiibo.
- Restart Smash after installing the Boss Amiibo files if necessary.

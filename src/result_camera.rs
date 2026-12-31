//! Result camera and presentation for playable bosses.
//!
//! Battle teardown remains quarantined. Once the native Result scene is live
//! (stage 0x136), each boss Mario host may create a presentation item and the
//! winner reuses Giga Bowser's unanimated wide camera. Giga Bowser is a fighter,
//! so he needs no item.

use smash::app::lua_bind::{
    AttackModule, CameraModule, FighterEntry, FighterManager, HitModule, ItemModule, JostleModule,
    KineticModule, LinkModule, ModelModule, MotionModule, PostureModule, SoundModule, StatusModule,
    VisibilityModule, WorkModule,
};
use smash::app::sv_battle_object;
use smash::app::{BattleObjectModuleAccessor, FighterEntryID, ItemKind};
use smash::lib::lua_const::*;
use smash::phx::{Hash40, Vector3f};

use crate::{boss_helpers, selection};

const MAX_FIGHTERS: usize = 8;
const MAX_RESULT_REFERENCE_SAMPLES: u8 = 4;
const GIGA_BOWSER_REFERENCE_STABLE_SAMPLES: u8 = 2;
const MAX_RESULT_WIDE_CAMERA_REASSERTIONS: u8 = 90;
const RESULT_ITEM_SETTLE_TICKS: u32 = 12;
const DEFAULT_GIGA_BOWSER_RESULT_CAMERA_TYPE: i32 = 0;

extern "C" {
    #[link_name = "\u{1}_ZN3app10item_other6removeEPNS_26BattleObjectModuleAccessorE"]
    fn remove_result_presentation_item(module_accessor: *mut BattleObjectModuleAccessor);
    #[link_name = "\u{1}_ZN3app17sv_camera_manager7get_posEv"]
    fn camera_eye();
    #[link_name = "\u{1}_ZN3app17sv_camera_manager10get_targetEv"]
    fn camera_target();
    #[link_name = "\u{1}_ZN3app17sv_camera_manager7get_fovEv"]
    fn camera_fov() -> f32;
}

// Optional hardware-captured override. Camera type 0 is Giga Bowser's native
// unanimated Result view and is used until a runtime capture replaces it.
const VERIFIED_GIGA_BOWSER_CAMERA_TYPE: Option<i32> = Some(DEFAULT_GIGA_BOWSER_RESULT_CAMERA_TYPE);
const VERIFIED_GIGA_BOWSER_CAMERA_TYPE_FOR_SAVE: Option<u64> = Some(0);
const VERIFIED_GIGA_BOWSER_CLIP_IN: Option<bool> = Some(false);
const VERIFIED_GIGA_BOWSER_CLIP_IN_ALL: Option<bool> = Some(false);

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum ResultPipelineStage {
    Camera,
}

/// Stage D still owns Result presentation. Item creation is limited to the
/// settled Result stage and never runs during battle teardown.
pub const ACTIVE_RESULT_PIPELINE_STAGE: ResultPipelineStage = ResultPipelineStage::Camera;

pub const RESULT_ITEM_CREATION_ENABLED: bool = true;

/// The pinned bindings do not expose a verified Result BGM lifecycle.
pub const CUSTOM_RESULT_AUDIO_ENABLED: bool = false;

#[inline(always)]
pub const fn custom_result_pipeline_enabled() -> bool {
    matches!(ACTIVE_RESULT_PIPELINE_STAGE, ResultPipelineStage::Camera)
}

#[inline(always)]
pub const fn active_result_pipeline_stage_name() -> &'static str {
    "D_camera"
}

#[derive(Copy, Clone)]
struct ResultBossProfile {
    key: &'static str,
    ui_chara_id: &'static str,
}

// Immutable battle-to-Result identity map. Item kind, motion, scale, and
// placement belonged to the removed Stage-C result-item experiment.
const RESULT_BOSS_PROFILES: [ResultBossProfile; 11] = [
    ResultBossProfile {
        key: "master_hand",
        ui_chara_id: "ui_chara_masterhand",
    },
    ResultBossProfile {
        key: "crazy_hand",
        ui_chara_id: "ui_chara_crazyhand",
    },
    ResultBossProfile {
        key: "wol_master_hand",
        ui_chara_id: "ui_chara_mewtwo_masterhand",
    },
    ResultBossProfile {
        key: "galeem",
        ui_chara_id: "ui_chara_kiila",
    },
    ResultBossProfile {
        key: "dharkon",
        ui_chara_id: "ui_chara_darz",
    },
    ResultBossProfile {
        key: "dracula",
        ui_chara_id: "ui_chara_dracula",
    },
    ResultBossProfile {
        key: "ganon_boss",
        ui_chara_id: "ui_chara_ganonboss",
    },
    ResultBossProfile {
        key: "galleom",
        ui_chara_id: "ui_chara_galleom",
    },
    ResultBossProfile {
        key: "rathalos",
        ui_chara_id: "ui_chara_lioleus",
    },
    ResultBossProfile {
        key: "marx",
        ui_chara_id: "ui_chara_marx",
    },
    ResultBossProfile {
        key: "giga_bowser",
        ui_chara_id: "ui_chara_koopag",
    },
];

/// Result only needs the logical CSS identity captured while battle hosts are
/// valid. Keeping the diagnostic signature beside it prevents a second global
/// array from representing the same entry lifetime.
#[derive(Copy, Clone)]
struct ResultIdentity {
    logical_ui_hash: u64,
    last_log_signature: u64,
}

impl ResultIdentity {
    const fn empty() -> Self {
        Self {
            logical_ui_hash: 0,
            last_log_signature: u64::MAX,
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum ResultWideCameraReferenceSource {
    VerifiedGigaBowser,
    RuntimeGigaBowser,
}

impl ResultWideCameraReferenceSource {
    const fn name(self) -> &'static str {
        match self {
            Self::VerifiedGigaBowser => "verified_giga_bowser_native",
            Self::RuntimeGigaBowser => "runtime_giga_bowser_native",
        }
    }
}

/// Only `camera_type` is writable through a verified named binding. The other
/// fields document native Giga Bowser state without decoding packed values.
#[derive(Copy, Clone)]
struct ResultWideCameraReference {
    source: ResultWideCameraReferenceSource,
    camera_type: i32,
    camera_type_for_save: u64,
    clip_in: bool,
    clip_in_all: bool,
}

/// A Giga Bowser victory is the runtime discovery source. It survives Result
/// scene exits so a later hidden-Mario boss can reuse a native value from the
/// same boot.
#[derive(Copy, Clone)]
struct GigaBowserWideCameraReference {
    captured: bool,
    candidate_camera_type: u64,
    candidate_camera_type_for_save: u64,
    consecutive_samples: u8,
    camera_type: i32,
    camera_type_for_save: u64,
    clip_in: bool,
    clip_in_all: bool,
}

impl GigaBowserWideCameraReference {
    const fn empty() -> Self {
        Self {
            captured: false,
            candidate_camera_type: u64::MAX,
            candidate_camera_type_for_save: u64::MAX,
            consecutive_samples: 0,
            camera_type: -1,
            camera_type_for_save: u64::MAX,
            clip_in: false,
            clip_in_all: false,
        }
    }
}

/// Camera-only ownership is limited to a native Result callback owner. It
/// never stores or dereferences a battle item ID.
#[derive(Copy, Clone)]
struct ResultWideCameraState {
    active: bool,
    owner_object_id: u32,
    owner_entry: usize,
    winner_entry: usize,
    previous_camera_type: i32,
    applied_camera_type: i32,
    reassertions: u8,
}

impl ResultWideCameraState {
    const fn empty() -> Self {
        Self {
            active: false,
            owner_object_id: 0,
            owner_entry: usize::MAX,
            winner_entry: usize::MAX,
            previous_camera_type: -1,
            applied_camera_type: -1,
            reassertions: 0,
        }
    }
}

#[derive(Copy, Clone)]
struct ResultReferenceLogState {
    active: bool,
    tick: u32,
    last_camera_signature: u64,
    camera_samples: u8,
    last_audio_signature: u64,
    audio_samples: u8,
}

impl ResultReferenceLogState {
    const fn empty() -> Self {
        Self {
            active: false,
            tick: 0,
            last_camera_signature: u64::MAX,
            camera_samples: 0,
            last_audio_signature: u64::MAX,
            audio_samples: 0,
        }
    }
}

#[derive(Copy, Clone)]
struct ResultPresentationState {
    attempted: bool,
    object_id: u32,
    item_kind: i32,
    pos: Vector3f,
}

impl ResultPresentationState {
    const fn empty() -> Self {
        Self {
            attempted: false,
            object_id: 0,
            item_kind: -1,
            pos: Vector3f {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
        }
    }
}

#[derive(Copy, Clone)]
struct ResultPresentationRetirement {
    object_id: u32,
    item_kind: i32,
    removal_requested: bool,
    wait_logged: bool,
}

impl ResultPresentationRetirement {
    const fn empty() -> Self {
        Self {
            object_id: 0,
            item_kind: -1,
            removal_requested: false,
            wait_logged: false,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum ResultPresentationRetirementAction {
    Clear,
    RequestRemoval,
    Wait,
}

#[inline(always)]
fn result_presentation_retirement_action(
    object_id: u32,
    active: bool,
    accessor_available: bool,
    expected_kind: bool,
    removal_requested: bool,
) -> ResultPresentationRetirementAction {
    if object_id == 0 || !active || (accessor_available && !expected_kind) {
        ResultPresentationRetirementAction::Clear
    } else if !accessor_available || removal_requested {
        ResultPresentationRetirementAction::Wait
    } else {
        ResultPresentationRetirementAction::RequestRemoval
    }
}

static mut RESULT_IDENTITIES: [ResultIdentity; MAX_FIGHTERS] =
    [ResultIdentity::empty(); MAX_FIGHTERS];
static mut RESULT_REFERENCE_LOGS: [ResultReferenceLogState; MAX_FIGHTERS] =
    [ResultReferenceLogState::empty(); MAX_FIGHTERS];
static mut RESULT_PRESENTATION: [ResultPresentationState; MAX_FIGHTERS] =
    [ResultPresentationState::empty(); MAX_FIGHTERS];
static mut RESULT_PRESENTATION_RETIREMENTS: [ResultPresentationRetirement; MAX_FIGHTERS] =
    [ResultPresentationRetirement::empty(); MAX_FIGHTERS];
static mut LAST_RESULT_MODE: bool = false;
static mut LAST_WINNER_PROBE_SIGNATURE: u64 = u64::MAX;
static mut LAST_STAGE_B_SIGNATURE: u64 = u64::MAX;
static mut RESULT_SCENE_TICK: u32 = 0;
static mut GIGA_BOWSER_WIDE_CAMERA_REFERENCE: GigaBowserWideCameraReference =
    GigaBowserWideCameraReference::empty();
static mut RESULT_WIDE_CAMERA: ResultWideCameraState = ResultWideCameraState::empty();
static mut LAST_RESULT_WIDE_CAMERA_SIGNATURE: u64 = u64::MAX;

#[inline(always)]
unsafe fn result_identity_ptr(entry: usize) -> *mut ResultIdentity {
    core::ptr::addr_of_mut!(RESULT_IDENTITIES)
        .cast::<ResultIdentity>()
        .add(entry)
}

#[inline(always)]
unsafe fn result_reference_log_ptr(entry: usize) -> *mut ResultReferenceLogState {
    core::ptr::addr_of_mut!(RESULT_REFERENCE_LOGS)
        .cast::<ResultReferenceLogState>()
        .add(entry)
}

#[derive(Copy, Clone)]
pub struct ResultParticipants {
    pub entries: [usize; MAX_FIGHTERS],
    pub count: usize,
    pub final_actor_raw: u64,
    pub top_rank_count: i32,
}

impl ResultParticipants {
    #[inline(always)]
    pub fn contains(&self, entry: usize) -> bool {
        self.entries[..self.count].contains(&entry)
    }

    #[inline(always)]
    pub fn primary(&self) -> Option<usize> {
        (self.count != 0).then_some(self.entries[0])
    }
}

/// FighterManager exposes top-rank players as FighterEntryID values. The
/// generated binding uses u64 for the scalar, so entry 0 is valid and must not
/// be treated as a null pointer.
pub unsafe fn result_participants(
    fighter_manager: *mut smash::app::FighterManager,
) -> ResultParticipants {
    let mut participants = ResultParticipants {
        entries: [usize::MAX; MAX_FIGHTERS],
        count: 0,
        final_actor_raw: u64::MAX,
        top_rank_count: 0,
    };
    if fighter_manager.is_null() {
        return participants;
    }

    let final_actor_raw = FighterManager::get_final_actor_entry_id(fighter_manager);
    let top_rank_count = FighterManager::get_top_rank_player_num(fighter_manager);
    let bounded_rank_count = top_rank_count.max(0).min(MAX_FIGHTERS as i32);
    let mut top_rank_values = [u64::MAX; MAX_FIGHTERS];

    for rank in 0..bounded_rank_count {
        let raw_entry = FighterManager::get_top_rank_player(fighter_manager, rank);
        top_rank_values[rank as usize] = raw_entry;
        if raw_entry >= MAX_FIGHTERS as u64 {
            continue;
        }
        let entry = raw_entry as usize;
        if !participants.contains(entry) {
            participants.entries[participants.count] = entry;
            participants.count += 1;
        }
    }

    // Early Result frames can expose final_actor_entry_id before top-rank data.
    if participants.count == 0 && final_actor_raw < MAX_FIGHTERS as u64 {
        participants.entries[0] = final_actor_raw as usize;
        participants.count = 1;
    }

    participants.final_actor_raw = final_actor_raw;
    participants.top_rank_count = top_rank_count;

    if crate::debug::enabled() {
        let mut signature = final_actor_raw ^ ((top_rank_count as u32 as u64) << 31);
        for (index, raw) in top_rank_values.iter().enumerate() {
            signature ^= raw.rotate_left((index as u32 * 7) + 3);
        }
        for (index, entry) in participants.entries.iter().enumerate() {
            signature ^= (*entry as u64).rotate_left((index as u32 * 5) + 17);
        }
        if signature != LAST_WINNER_PROBE_SIGNATURE {
            LAST_WINNER_PROBE_SIGNATURE = signature;
            crate::boss_log!(
                "[PB][ResultResolve] final_actor_raw=0x{:x} top_rank_count={} top_rank_values=[0x{:x},0x{:x},0x{:x},0x{:x}] winning_entries=[{}] source={}",
                final_actor_raw,
                top_rank_count,
                top_rank_values[0],
                top_rank_values[1],
                top_rank_values[2],
                top_rank_values[3],
                participants.entries[..participants.count]
                    .iter()
                    .map(|entry| entry.to_string())
                    .collect::<Vec<_>>()
                    .join(","),
                if participants.count == 0 {
                    "unresolved"
                } else if top_rank_count > 0 {
                    "top_rank_entry_ids"
                } else {
                    "final_actor_entry"
                }
            );
        }
    }

    participants
}

#[inline(always)]
fn result_profile_for_ui_hash(ui_chara_hash: u64) -> Option<&'static ResultBossProfile> {
    RESULT_BOSS_PROFILES
        .iter()
        .find(|profile| crate::to_hash40(profile.ui_chara_id).0 == ui_chara_hash)
}

/// Result overlay identity is match-local. A persist/cache hash on a later
/// vanilla Mario must not keep a previous boss (Marx, etc.) parked on that
/// entry until results.
#[inline(always)]
fn next_result_identity(
    current: ResultIdentity,
    hosting: bool,
    logical_ui_hash: u64,
) -> ResultIdentity {
    if hosting {
        if result_profile_for_ui_hash(logical_ui_hash).is_some() {
            return ResultIdentity {
                logical_ui_hash,
                last_log_signature: current.last_log_signature,
            };
        }
        return current;
    }
    if current.logical_ui_hash == 0 {
        return current;
    }
    ResultIdentity::empty()
}

pub unsafe fn reset_battle_identity(entry: usize) {
    if entry >= MAX_FIGHTERS {
        return;
    }
    *result_identity_ptr(entry) = ResultIdentity::empty();
}

#[inline(always)]
unsafe fn winning_result_profile(entry: usize) -> Option<&'static ResultBossProfile> {
    if entry >= MAX_FIGHTERS {
        return None;
    }
    result_profile_for_ui_hash((*result_identity_ptr(entry)).logical_ui_hash)
}

#[inline(always)]
fn camera_type_as_i32(camera_type: u64) -> Option<i32> {
    (camera_type <= i32::MAX as u64).then_some(camera_type as i32)
}

/// A compile-time reference stays unavailable until hardware proves a complete
/// native Giga Bowser tuple.
#[inline(always)]
fn verified_giga_bowser_wide_camera_reference() -> Option<ResultWideCameraReference> {
    match (
        VERIFIED_GIGA_BOWSER_CAMERA_TYPE,
        VERIFIED_GIGA_BOWSER_CAMERA_TYPE_FOR_SAVE,
        VERIFIED_GIGA_BOWSER_CLIP_IN,
        VERIFIED_GIGA_BOWSER_CLIP_IN_ALL,
    ) {
        (Some(camera_type), Some(camera_type_for_save), Some(clip_in), Some(clip_in_all)) => {
            Some(ResultWideCameraReference {
                source: ResultWideCameraReferenceSource::VerifiedGigaBowser,
                camera_type,
                camera_type_for_save,
                clip_in,
                clip_in_all,
            })
        }
        _ => None,
    }
}

#[inline(always)]
fn result_presentation_allowed(key: &str) -> bool {
    key != "giga_bowser"
}

#[inline(always)]
unsafe fn result_item_kind_for_profile(key: &str) -> Option<i32> {
    if !result_presentation_allowed(key) {
        return None;
    }
    match key {
        "master_hand" | "wol_master_hand" => Some(*ITEM_KIND_MASTERHAND),
        "crazy_hand" => Some(*ITEM_KIND_CRAZYHAND),
        "galeem" => Some(*ITEM_KIND_KIILA),
        "dharkon" => Some(*ITEM_KIND_DARZ),
        "dracula" => Some(*ITEM_KIND_DRACULA),
        "ganon_boss" => Some(*ITEM_KIND_GANONBOSS),
        "galleom" => Some(*ITEM_KIND_GALLEOM),
        "rathalos" => Some(*ITEM_KIND_LIOLEUSBOSS),
        "marx" => Some(*ITEM_KIND_MARX),
        _ => None,
    }
}

#[inline(always)]
fn result_idle_motion_for_profile(key: &str) -> &'static str {
    match key {
        "rathalos" => "hovering_move",
        _ => "wait",
    }
}

#[inline(always)]
unsafe fn active_giga_bowser_wide_camera_reference() -> Option<ResultWideCameraReference> {
    let runtime_reference = GIGA_BOWSER_WIDE_CAMERA_REFERENCE;
    if runtime_reference.captured {
        return Some(ResultWideCameraReference {
            source: ResultWideCameraReferenceSource::RuntimeGigaBowser,
            camera_type: runtime_reference.camera_type,
            camera_type_for_save: runtime_reference.camera_type_for_save,
            clip_in: runtime_reference.clip_in,
            clip_in_all: runtime_reference.clip_in_all,
        });
    }
    if let Some(reference) = verified_giga_bowser_wide_camera_reference() {
        return Some(reference);
    }
    Some(ResultWideCameraReference {
        source: ResultWideCameraReferenceSource::VerifiedGigaBowser,
        camera_type: DEFAULT_GIGA_BOWSER_RESULT_CAMERA_TYPE,
        camera_type_for_save: 0,
        clip_in: false,
        clip_in_all: false,
    })
}

#[inline(always)]
unsafe fn result_callback_object_id(module_accessor: *mut BattleObjectModuleAccessor) -> u32 {
    if module_accessor.is_null() {
        0
    } else {
        (*module_accessor).battle_object_id
    }
}

/// Capture two consecutive native Giga Bowser samples before treating the
/// writable camera type as reusable. Packed state is recorded, never decoded.
#[inline(always)]
unsafe fn capture_giga_bowser_wide_camera_reference(
    entry: usize,
    fighter_status: i32,
    camera_type: u64,
    camera_type_for_save: u64,
    clip_in: bool,
    clip_in_all: bool,
    stage_id: i32,
) {
    let mut reference = GIGA_BOWSER_WIDE_CAMERA_REFERENCE;
    let Some(camera_type_i32) = camera_type_as_i32(camera_type) else {
        if crate::debug::enabled() && reference.candidate_camera_type != camera_type {
            reference.candidate_camera_type = camera_type;
            GIGA_BOWSER_WIDE_CAMERA_REFERENCE = reference;
            crate::boss_log!(
                "[PB][ResultWideCamera] action=reference_rejected source=giga_bowser_native entry={} stage=0x{:x} camera_type=0x{:x} reason=outside_i32_setter_range",
                entry,
                stage_id,
                camera_type
            );
        }
        return;
    };

    if reference.captured {
        return;
    }

    if reference.candidate_camera_type == camera_type
        && reference.candidate_camera_type_for_save == camera_type_for_save
    {
        reference.consecutive_samples = reference.consecutive_samples.saturating_add(1);
    } else {
        reference.candidate_camera_type = camera_type;
        reference.candidate_camera_type_for_save = camera_type_for_save;
        reference.consecutive_samples = 1;
    }
    GIGA_BOWSER_WIDE_CAMERA_REFERENCE = reference;

    if crate::debug::enabled() {
        crate::boss_log!(
            "[PB][ResultWideCamera] action=reference_sample source=giga_bowser_native entry={} stage=0x{:x} fighter_status={} camera_type=0x{:x} camera_type_for_save=0x{:x} clip_in={} clip_in_all={} stable_samples={}/{}",
            entry,
            stage_id,
            fighter_status,
            camera_type,
            camera_type_for_save,
            clip_in,
            clip_in_all,
            reference.consecutive_samples,
            GIGA_BOWSER_REFERENCE_STABLE_SAMPLES
        );
    }

    if reference.consecutive_samples < GIGA_BOWSER_REFERENCE_STABLE_SAMPLES {
        return;
    }

    reference.captured = true;
    reference.camera_type = camera_type_i32;
    reference.camera_type_for_save = camera_type_for_save;
    reference.clip_in = clip_in;
    reference.clip_in_all = clip_in_all;
    GIGA_BOWSER_WIDE_CAMERA_REFERENCE = reference;
    if crate::debug::enabled() {
        crate::boss_log!(
            "[PB][ResultWideCamera] action=reference_captured source=giga_bowser_native entry={} stage=0x{:x} camera_type=0x{:x} camera_type_for_save=0x{:x} clip_in={} clip_in_all={} writable_state=camera_type_only mutation=none",
            entry,
            stage_id,
            camera_type,
            camera_type_for_save,
            clip_in,
            clip_in_all
        );
    }
}

#[inline(always)]
unsafe fn reset_result_reference_scene(entry: usize) {
    if entry < MAX_FIGHTERS {
        *result_reference_log_ptr(entry) = ResultReferenceLogState::empty();
    }
}

#[inline(always)]
unsafe fn begin_result_reference_scene(entry: usize) -> u32 {
    if entry >= MAX_FIGHTERS {
        return 0;
    }
    let state_ptr = result_reference_log_ptr(entry);
    let mut state = *state_ptr;
    if !state.active {
        state = ResultReferenceLogState::empty();
        state.active = true;
    }
    state.tick = state.tick.saturating_add(1);
    *state_ptr = state;
    state.tick
}

#[inline(always)]
fn result_reference_source(
    fighter_kind: i32,
    profile: Option<&ResultBossProfile>,
    source_override: Option<&'static str>,
) -> &'static str {
    if let Some(source) = source_override {
        return source;
    }
    if fighter_kind == *FIGHTER_KIND_MARIO {
        if profile.is_some() {
            "hidden_mario_boss"
        } else {
            "mario_native_fighter"
        }
    } else {
        "ordinary_native_fighter"
    }
}

#[inline(always)]
fn result_reference_logical_boss(
    fighter_kind: i32,
    profile: Option<&ResultBossProfile>,
    source: &str,
) -> &'static str {
    if let Some(profile) = profile {
        return profile.key;
    }
    if fighter_kind == *FIGHTER_KIND_KOOPAG || source == "giga_bowser_native_fighter" {
        return "giga_bowser";
    }
    "none"
}

/// Emit bounded public Result observations. The pinned target/range bindings
/// return opaque packed values, so they are deliberately not decoded.
#[inline(always)]
unsafe fn observe_result_reference(
    module_accessor: *mut BattleObjectModuleAccessor,
    entry: usize,
    participants: ResultParticipants,
    source_override: Option<&'static str>,
) {
    if module_accessor.is_null() || entry >= MAX_FIGHTERS {
        return;
    }

    let tick = begin_result_reference_scene(entry);
    let profile = winning_result_profile(entry);
    let fighter_kind = smash::app::utility::get_kind(&mut *module_accessor);
    let source = result_reference_source(fighter_kind, profile, source_override);
    let logical_boss = result_reference_logical_boss(fighter_kind, profile, source);
    let fighter_status = StatusModule::status_kind(module_accessor);
    let camera_type = CameraModule::get_camera_type(module_accessor);
    let camera_type_for_save = CameraModule::get_camera_type_for_save(module_accessor);
    let clip_in = CameraModule::is_clip_in(module_accessor, false);
    let clip_in_all = CameraModule::is_clip_in_all(module_accessor, false);
    let winner = participants.contains(entry);
    let stage_id = smash::app::stage::get_stage_id();

    if crate::debug::enabled() {
        let camera_signature = crate::to_hash40(source).0
            ^ crate::to_hash40(logical_boss).0.rotate_left(7)
            ^ ((fighter_kind as u32 as u64) << 11)
            ^ ((fighter_status as u32 as u64) << 29)
            ^ camera_type.rotate_left(13)
            ^ camera_type_for_save.rotate_left(31)
            ^ ((clip_in as u64) << 59)
            ^ ((clip_in_all as u64) << 60)
            ^ ((winner as u64) << 61);
        let state_ptr = result_reference_log_ptr(entry);
        let mut log_state = *state_ptr;
        if log_state.last_camera_signature != camera_signature
            && log_state.camera_samples < MAX_RESULT_REFERENCE_SAMPLES
        {
            log_state.last_camera_signature = camera_signature;
            log_state.camera_samples = log_state.camera_samples.saturating_add(1);
            *state_ptr = log_state;
            crate::boss_log!(
                "[PB][ResultCameraReference] source={} tick={} sample={}/{} entry={} winner={} logical_boss={} stage=0x{:x} fighter_kind={} fighter_status={} camera_type=0x{:x} camera_type_for_save=0x{:x} clip_in={} clip_in_all={} target=unavailable_packed_binding range=unavailable_packed_binding",
                source,
                tick,
                log_state.camera_samples,
                MAX_RESULT_REFERENCE_SAMPLES,
                entry,
                winner,
                logical_boss,
                stage_id,
                fighter_kind,
                fighter_status,
                camera_type,
                camera_type_for_save,
                clip_in,
                clip_in_all
            );
        }
    }

    if source == "giga_bowser_native_fighter" && winner {
        capture_giga_bowser_wide_camera_reference(
            entry,
            fighter_status,
            camera_type,
            camera_type_for_save,
            clip_in,
            clip_in_all,
            stage_id,
        );
    }

    // Audio is diagnostic-only. Keep its extra engine queries out of the Result
    // callback when diagnostics are disabled.
    if crate::debug::enabled() {
        let hidden_host = boss_helpers::is_hidden_host(module_accessor);
        let voice_active = SoundModule::is_playing_voice(module_accessor);
        let audio_signature = crate::to_hash40(source).0
            ^ crate::to_hash40(logical_boss).0.rotate_left(9)
            ^ ((fighter_kind as u32 as u64) << 17)
            ^ ((winner as u64) << 58)
            ^ ((hidden_host as u64) << 59)
            ^ ((voice_active as u64) << 60);
        let state_ptr = result_reference_log_ptr(entry);
        let mut log_state = *state_ptr;
        if log_state.last_audio_signature != audio_signature
            && log_state.audio_samples < MAX_RESULT_REFERENCE_SAMPLES
        {
            log_state.last_audio_signature = audio_signature;
            log_state.audio_samples = log_state.audio_samples.saturating_add(1);
            *state_ptr = log_state;
            crate::boss_log!(
                "[PB][ResultAudioAudit] source={} tick={} sample={}/{} entry={} winner={} logical_boss={} fighter_kind={} hidden_host={} voice_active={} hidden_host_sfx_suppression={} custom_result_audio_enabled={} result_bgm_lookup=unexposed_by_pinned_bindings status_bgm_api=opaque_enum_only action=none",
                source,
                tick,
                log_state.audio_samples,
                MAX_RESULT_REFERENCE_SAMPLES,
                entry,
                winner,
                logical_boss,
                fighter_kind,
                hidden_host,
                voice_active,
                hidden_host,
                CUSTOM_RESULT_AUDIO_ENABLED
            );
        }
    }
}

/// Giga Bowser is a native fighter agent, not a Mario host. This read-only
/// callback captures the native Result reference before the shared quarantine
/// exits the fighter frame.
pub unsafe fn observe_native_fighter_result_reference(
    module_accessor: *mut BattleObjectModuleAccessor,
) {
    if module_accessor.is_null()
        || smash::app::utility::get_kind(&mut *module_accessor) != *FIGHTER_KIND_KOOPAG
    {
        return;
    }
    let entry = boss_helpers::entry_id(module_accessor);
    if entry >= MAX_FIGHTERS {
        return;
    }
    let fighter_manager = boss_helpers::fighter_manager();
    if fighter_manager.is_null() || !FighterManager::is_result_mode(fighter_manager) {
        reset_result_reference_scene(entry);
        return;
    }
    observe_result_reference(
        module_accessor,
        entry,
        result_participants(fighter_manager),
        Some("giga_bowser_native_fighter"),
    );
}

/// Snapshot only the logical boss identity while this Mario is actually hosting
/// a boss. Persist/cache can still name a previous CSS boss for a later vanilla
/// Mario; that must not become a results overlay.
pub unsafe fn observe_battle_identity(module_accessor: *mut BattleObjectModuleAccessor) {
    if module_accessor.is_null() {
        return;
    }
    let stage_id = smash::app::stage::get_stage_id();
    if stage_id == boss_helpers::STAGE_ID_RESULT || boss_helpers::is_boss_preview_stage(stage_id) {
        return;
    }

    let entry = boss_helpers::entry_id(module_accessor);
    if entry >= MAX_FIGHTERS {
        return;
    }
    let hosting = boss_helpers::is_hidden_host(module_accessor);
    let logical_ui_hash = selection::selected_css_boss_selector_id(module_accessor).unwrap_or(0);
    let state_ptr = result_identity_ptr(entry);
    let previous = *state_ptr;
    let mut state = next_result_identity(previous, hosting, logical_ui_hash);
    let signature = (state.logical_ui_hash) ^ ((hosting as u64) << 63);
    if crate::debug::enabled() && state.last_log_signature != signature {
        state.last_log_signature = signature;
        let profile = result_profile_for_ui_hash(state.logical_ui_hash);
        crate::boss_log!(
            "[PB][ResultResolve] phase=battle_identity entry={} hosting={} logical_boss={} logical_ui_hash=0x{:010x} previous_ui_hash=0x{:010x} result_safe={}",
            entry,
            hosting,
            profile.map(|profile| profile.key).unwrap_or("none"),
            state.logical_ui_hash,
            previous.logical_ui_hash,
            profile
                .map(|profile| result_presentation_allowed(profile.key))
                .unwrap_or(false)
        );
    }
    *state_ptr = state;
}

#[inline(always)]
unsafe fn log_result_winner_resolution(
    participants: ResultParticipants,
    primary_winner_entry: usize,
) {
    let signature = (participants.count as u64)
        ^ ((primary_winner_entry as u64) << 8)
        ^ participants.final_actor_raw.rotate_left(17);
    if !crate::debug::enabled() || LAST_STAGE_B_SIGNATURE == signature {
        return;
    }
    LAST_STAGE_B_SIGNATURE = signature;
    let scene_tick = RESULT_SCENE_TICK;
    crate::boss_log!(
        "[PB][ResultBisect] stage=B step=winner_resolve_only ok tick={} winning_entries=[{}] mutations=camera_only_reference_gated",
        scene_tick,
        participants.entries[..participants.count]
            .iter()
            .map(|entry| entry.to_string())
            .collect::<Vec<_>>()
            .join(",")
    );
}

#[inline(always)]
unsafe fn should_log_result_wide_camera(signature: u64) -> bool {
    if !crate::debug::enabled() || LAST_RESULT_WIDE_CAMERA_SIGNATURE == signature {
        return false;
    }
    LAST_RESULT_WIDE_CAMERA_SIGNATURE = signature;
    true
}

/// Apply only a hardware-verified native Giga Bowser camera type to a Result
/// callback host. No battle object, item slot, packed camera target, range, or
/// result item is read or written here.
#[inline(always)]
unsafe fn apply_result_wide_camera(
    module_accessor: *mut BattleObjectModuleAccessor,
    owner_entry: usize,
    primary_winner_entry: usize,
) {
    let Some(profile) = winning_result_profile(primary_winner_entry) else {
        return;
    };
    if owner_entry != primary_winner_entry {
        return;
    }
    let stage_id = smash::app::stage::get_stage_id();

    if profile.key == "giga_bowser" {
        let signature = ((primary_winner_entry as u64) << 32) ^ 0x4749_4741;
        if should_log_result_wide_camera(signature) {
            crate::boss_log!(
                "[PB][ResultWideCamera] entry={} logical_boss=giga_bowser reference=giga_bowser_native mutation=native_unchanged stage=0x{:x}",
                primary_winner_entry,
                stage_id
            );
        }
        return;
    }

    let current_object_id = result_callback_object_id(module_accessor);
    let active_camera = RESULT_WIDE_CAMERA;
    if active_camera.active {
        if current_object_id == 0 || current_object_id != active_camera.owner_object_id {
            return;
        }

        let observed_camera_type = CameraModule::get_camera_type(module_accessor);
        if camera_type_as_i32(observed_camera_type) == Some(active_camera.applied_camera_type) {
            return;
        }
        if active_camera.reassertions >= MAX_RESULT_WIDE_CAMERA_REASSERTIONS {
            let signature = ((active_camera.winner_entry as u64) << 32)
                ^ observed_camera_type.rotate_left(9)
                ^ 0x5245_4C4D;
            if should_log_result_wide_camera(signature) {
                crate::boss_log!(
                    "[PB][ResultWideCamera] entry={} owner_entry={} logical_boss={} reference=giga_bowser_native observed_camera_type=0x{:x} applied_camera_type=0x{:x} action=reassertion_budget_exhausted max_reassertions={} mutation=none stage=0x{:x}",
                    active_camera.winner_entry,
                    active_camera.owner_entry,
                    winning_result_profile(active_camera.winner_entry)
                        .map(|profile| profile.key)
                        .unwrap_or("none"),
                    observed_camera_type,
                    active_camera.applied_camera_type,
                    MAX_RESULT_WIDE_CAMERA_REASSERTIONS,
                    stage_id
                );
            }
            return;
        }

        CameraModule::set_camera_type(module_accessor, active_camera.applied_camera_type);
        let reapplied_camera_type = CameraModule::get_camera_type(module_accessor);
        let mut updated_camera = active_camera;
        updated_camera.reassertions = updated_camera.reassertions.saturating_add(1);
        RESULT_WIDE_CAMERA = updated_camera;
        let signature = ((active_camera.winner_entry as u64) << 32)
            ^ reapplied_camera_type.rotate_left(9)
            ^ ((updated_camera.reassertions as u64) << 56)
            ^ 0x5245_4153;
        if should_log_result_wide_camera(signature) {
            crate::boss_log!(
                "[PB][ResultWideCamera] entry={} owner_entry={} logical_boss={} reference=giga_bowser_native previous_camera_type=0x{:x} applied_camera_type=0x{:x} observed_camera_type=0x{:x} action=reassert_camera_type reassertion={}/{} stage=0x{:x}",
                active_camera.winner_entry,
                active_camera.owner_entry,
                winning_result_profile(active_camera.winner_entry)
                    .map(|profile| profile.key)
                    .unwrap_or("none"),
                observed_camera_type,
                active_camera.applied_camera_type,
                reapplied_camera_type,
                updated_camera.reassertions,
                MAX_RESULT_WIDE_CAMERA_REASSERTIONS,
                stage_id
            );
        }
        return;
    }

    let Some(reference) = active_giga_bowser_wide_camera_reference() else {
        let signature =
            ((primary_winner_entry as u64) << 32) ^ crate::to_hash40(profile.key).0 ^ 0x4445_4645;
        if should_log_result_wide_camera(signature) {
            crate::boss_log!(
                "[PB][ResultWideCamera] entry={} owner_entry={} logical_boss={} reference=giga_bowser_native mutation=deferred reason=reference_unavailable verified_reference=false runtime_reference=false stage=0x{:x}",
                primary_winner_entry,
                owner_entry,
                profile.key,
                stage_id
            );
        }
        return;
    };

    let current_camera_type_raw = CameraModule::get_camera_type(module_accessor);
    let Some(previous_camera_type) = camera_type_as_i32(current_camera_type_raw) else {
        let signature =
            ((primary_winner_entry as u64) << 32) ^ current_camera_type_raw ^ 0x5241_4E47;
        if should_log_result_wide_camera(signature) {
            crate::boss_log!(
                "[PB][ResultWideCamera] entry={} owner_entry={} logical_boss={} reference={} previous_camera_type=0x{:x} mutation=deferred reason=owner_camera_type_outside_i32_setter_range stage=0x{:x}",
                primary_winner_entry,
                owner_entry,
                profile.key,
                reference.source.name(),
                current_camera_type_raw,
                stage_id
            );
        }
        return;
    };

    let reference_camera_type = reference.camera_type;
    CameraModule::reset_all(module_accessor);
    CameraModule::set_camera_type(module_accessor, reference_camera_type);
    let applied_camera_type = CameraModule::get_camera_type(module_accessor);
    let observed_camera_type_for_save = CameraModule::get_camera_type_for_save(module_accessor);
    let observed_clip_in = CameraModule::is_clip_in(module_accessor, false);
    let observed_clip_in_all = CameraModule::is_clip_in_all(module_accessor, false);

    RESULT_WIDE_CAMERA = ResultWideCameraState {
        active: true,
        owner_object_id: current_object_id,
        owner_entry,
        winner_entry: primary_winner_entry,
        previous_camera_type,
        applied_camera_type: reference_camera_type,
        reassertions: 0,
    };
    let signature = ((primary_winner_entry as u64) << 32)
        ^ ((owner_entry as u64) << 16)
        ^ (reference_camera_type as u32 as u64);
    if should_log_result_wide_camera(signature) {
        crate::boss_log!(
            "[PB][ResultWideCamera] entry={} owner_entry={} logical_boss={} reference={} reference_camera_type_for_save=0x{:x} observed_camera_type_for_save=0x{:x} reference_clip_in={} observed_clip_in={} reference_clip_in_all={} observed_clip_in_all={} previous_camera_type=0x{:x} applied_camera_type=0x{:x} observed_camera_type=0x{:x} mutation=set_camera_type visual_equivalence=hardware_unverified stage=0x{:x}",
            primary_winner_entry,
            owner_entry,
            profile.key,
            reference.source.name(),
            reference.camera_type_for_save,
            observed_camera_type_for_save,
            reference.clip_in,
            observed_clip_in,
            reference.clip_in_all,
            observed_clip_in_all,
            previous_camera_type,
            reference_camera_type,
            applied_camera_type,
            stage_id
        );
    }
}

#[inline(always)]
unsafe fn restore_result_wide_camera(
    module_accessor: *mut BattleObjectModuleAccessor,
    reason: &str,
) {
    let active_camera = RESULT_WIDE_CAMERA;
    if !active_camera.active {
        return;
    }

    let current_object_id = result_callback_object_id(module_accessor);
    if current_object_id != 0 && current_object_id == active_camera.owner_object_id {
        CameraModule::set_camera_type(module_accessor, active_camera.previous_camera_type);
        if crate::debug::enabled() {
            crate::boss_log!(
                "[PB][ResultWideCamera] action=restore reason={} owner_entry={} winner_entry={} owner_object_id=0x{:x} applied_camera_type=0x{:x} restored_camera_type=0x{:x}",
                reason,
                active_camera.owner_entry,
                active_camera.winner_entry,
                active_camera.owner_object_id,
                active_camera.applied_camera_type,
                active_camera.previous_camera_type
            );
        }
    } else if crate::debug::enabled() {
        crate::boss_log!(
            "[PB][ResultWideCamera] action=native_scene_teardown_owner_unavailable reason={} owner_entry={} winner_entry={} owner_object_id=0x{:x} current_object_id=0x{:x} applied_camera_type=0x{:x} mutation=none",
            reason,
            active_camera.owner_entry,
            active_camera.winner_entry,
            active_camera.owner_object_id,
            current_object_id,
            active_camera.applied_camera_type
        );
    }
    RESULT_WIDE_CAMERA = ResultWideCameraState::empty();
}

#[inline(always)]
unsafe fn reset_result_presentation_scene() {
    RESULT_PRESENTATION = [ResultPresentationState::empty(); MAX_FIGHTERS];
}

#[inline(always)]
unsafe fn poll_result_presentation_retirement(entry: usize) -> bool {
    if entry >= MAX_FIGHTERS {
        return true;
    }

    let retirement = RESULT_PRESENTATION_RETIREMENTS[entry];
    if retirement.object_id == 0 {
        return true;
    }

    let active = sv_battle_object::is_active(retirement.object_id);
    let item_boma = if active {
        sv_battle_object::module_accessor(retirement.object_id)
    } else {
        core::ptr::null_mut()
    };
    let accessor_available = !item_boma.is_null();
    let actual_kind = if accessor_available {
        smash::app::utility::get_kind(&mut *item_boma)
    } else {
        -1
    };
    let expected_kind = accessor_available && actual_kind == retirement.item_kind;

    match result_presentation_retirement_action(
        retirement.object_id,
        active,
        accessor_available,
        expected_kind,
        retirement.removal_requested,
    ) {
        ResultPresentationRetirementAction::Clear => {
            if crate::debug::enabled() {
                crate::boss_log!(
                    "[PB][ResultPresentation] action=retirement_complete entry={} object_id=0x{:x} expected_kind={} actual_kind={} active={} reason={}",
                    entry,
                    retirement.object_id,
                    retirement.item_kind,
                    actual_kind,
                    active,
                    if active { "object_id_reused" } else { "inactive" }
                );
            }
            RESULT_PRESENTATION_RETIREMENTS[entry] = ResultPresentationRetirement::empty();
            true
        }
        ResultPresentationRetirementAction::RequestRemoval => {
            AttackModule::clear_all(item_boma);
            HitModule::set_whole(item_boma, smash::app::HitStatus(*HIT_STATUS_OFF), 0);
            VisibilityModule::set_whole(item_boma, false);
            WorkModule::off_flag(item_boma, *ITEM_INSTANCE_WORK_FLAG_IGNORE_DELETE_BY_STAGE);
            remove_result_presentation_item(item_boma);

            let active_after = sv_battle_object::is_active(retirement.object_id);
            if crate::debug::enabled() {
                crate::boss_log!(
                    "[PB][ResultPresentation] action=retire_requested entry={} object_id=0x{:x} expected_kind={} actual_kind={} active_after={} stage=0x{:x}",
                    entry,
                    retirement.object_id,
                    retirement.item_kind,
                    actual_kind,
                    active_after,
                    smash::app::stage::get_stage_id()
                );
            }
            if active_after {
                RESULT_PRESENTATION_RETIREMENTS[entry].removal_requested = true;
                false
            } else {
                RESULT_PRESENTATION_RETIREMENTS[entry] = ResultPresentationRetirement::empty();
                true
            }
        }
        ResultPresentationRetirementAction::Wait => {
            if crate::debug::enabled() && !retirement.wait_logged {
                crate::boss_log!(
                    "[PB][ResultPresentation] action=retirement_wait entry={} object_id=0x{:x} expected_kind={} actual_kind={} accessor_available={} removal_requested={}",
                    entry,
                    retirement.object_id,
                    retirement.item_kind,
                    actual_kind,
                    accessor_available,
                    retirement.removal_requested
                );
                RESULT_PRESENTATION_RETIREMENTS[entry].wait_logged = true;
            }
            false
        }
    }
}

#[inline(always)]
unsafe fn retire_result_presentations() {
    for entry in 0..MAX_FIGHTERS {
        let presentation = RESULT_PRESENTATION[entry];
        if presentation.object_id == 0 {
            continue;
        }

        RESULT_PRESENTATION_RETIREMENTS[entry] = ResultPresentationRetirement {
            object_id: presentation.object_id,
            item_kind: presentation.item_kind,
            removal_requested: false,
            wait_logged: false,
        };
        let _ = poll_result_presentation_retirement(entry);
    }
    reset_result_presentation_scene();
}

/// Result presentation items are detached and protected from native stage
/// deletion. A matching item must wait until every tracked instance retires.
pub unsafe fn result_presentation_kind_retired(item_kind: i32) -> bool {
    let mut retired = true;
    for entry in 0..MAX_FIGHTERS {
        let retirement = RESULT_PRESENTATION_RETIREMENTS[entry];
        let entry_retired = poll_result_presentation_retirement(entry);
        if retirement.item_kind == item_kind && !entry_retired {
            retired = false;
        }
    }
    retired
}

#[inline(always)]
unsafe fn result_host_pos(module_accessor: *mut BattleObjectModuleAccessor) -> Vector3f {
    Vector3f {
        x: PostureModule::pos_x(module_accessor),
        y: PostureModule::pos_y(module_accessor),
        z: PostureModule::pos_z(module_accessor),
    }
}

#[inline(always)]
unsafe fn result_item_is_held_by_host(
    module_accessor: *mut BattleObjectModuleAccessor,
    item_id: u32,
) -> bool {
    if module_accessor.is_null() || item_id == 0 {
        return false;
    }
    for slot in 0..4 {
        if ItemModule::is_have_item(module_accessor, slot)
            && ItemModule::get_have_item_id(module_accessor, slot) as u32 == item_id
        {
            return true;
        }
    }
    false
}

#[inline(always)]
unsafe fn unlink_result_presentation_item(item_boma: *mut BattleObjectModuleAccessor) {
    if item_boma.is_null() {
        return;
    }
    LinkModule::remove_model_constraint(item_boma, true);
    if LinkModule::is_link(item_boma, *ITEM_LINK_NO_HAVE) {
        LinkModule::unlink(item_boma, *ITEM_LINK_NO_HAVE);
    }
    WorkModule::on_flag(
        item_boma,
        *ITEM_INSTANCE_WORK_FLAG_DISABLE_AUTO_GRAVITY_MOVE,
    );
    WorkModule::on_flag(item_boma, *ITEM_INSTANCE_WORK_FLAG_IGNORE_DELETE_BY_STAGE);
}

#[inline(always)]
unsafe fn detach_result_presentation_item(
    module_accessor: *mut BattleObjectModuleAccessor,
    item_id: u32,
    item_boma: *mut BattleObjectModuleAccessor,
    request_wait: bool,
) {
    if module_accessor.is_null() || item_id == 0 || item_boma.is_null() {
        return;
    }
    boss_helpers::release_tracked_item_from_host(module_accessor, item_id);
    unlink_result_presentation_item(item_boma);
    if request_wait {
        StatusModule::change_status_request_from_script(item_boma, *ITEM_STATUS_KIND_WAIT, true);
    }
}

/// Start of the game's function that sets how a model's materials write transparency: solid for
/// fighters, see-through for items.
const SET_BLEND: [u32; 14] = [
    0xa9ba6ffc, 0xa90167fa, 0xa9025ff8, 0xa90357f6, 0xa9044ff4, 0xa9057bfd, 0x910143fd, 0xd108c3ff,
    0x7100081f, 0x540000e1, 0x320003e8, 0x2a1f03f9, 0x290123ff, 0xf940105c,
];
static mut SET_BLEND_FN: usize = 0;

unsafe fn word_at(base: usize, offset: usize) -> usize {
    *((base + offset) as *const usize)
}

/// The results screen draws each loser's panel as a separate picture and gives the fighter's
/// model that picture's number: the losers count up from 0, the winner in the main one is -1.
unsafe fn result_view(boma: *mut BattleObjectModuleAccessor) -> i32 {
    // A ModelModule (+0x78) function without an exported name.
    let model = word_at(boma as usize, 0x78);
    let get_view: unsafe extern "C" fn(usize) -> i32 =
        core::mem::transmute(word_at(word_at(model, 0), 0x2b8));
    get_view(model)
}

/// Put the boss item in its fighter's picture. The panels are cut out by transparency, so it
/// needs a fighter's blending too, or its panel stays empty.
unsafe fn match_host_result_view(
    host: *mut BattleObjectModuleAccessor,
    item: *mut BattleObjectModuleAccessor,
) -> i32 {
    let view = result_view(host);
    if SET_BLEND_FN == 0 || view < 0 || result_view(item) == view {
        return view;
    }
    let (host_model, item_model) = (word_at(host as usize, 0x78), word_at(item as usize, 0x78));
    let drawn = word_at(word_at(word_at(word_at(item_model, 0x10), 0x480), 0), 0);
    // The fighter's own settings: Galeem's and Dharkon's say they are part of a stage.
    let settings = word_at(word_at(host_model, 0x10), 0x440);
    let set_blend: unsafe extern "C" fn(i32, usize, usize) = core::mem::transmute(SET_BLEND_FN);
    set_blend(0, settings, word_at(drawn, 0x108));
    let set_view: unsafe extern "C" fn(usize, i32, bool) =
        core::mem::transmute(word_at(word_at(item_model, 0), 0x2a0));
    set_view(item_model, view, false);
    view
}

/// His victory: he has no winning pose, so he roars his up taunt once, then idles.
const GIGA_BOWSER_VICTORY: &str = "appeal_hi_r";

/// Giga Bowser is a fighter and always shows, but he has no winning or losing pose, so he would
/// stand with his arms straight out, behind his own name or too large for a loser's panel.
pub unsafe fn pose_giga_bowser(module_accessor: *mut BattleObjectModuleAccessor) {
    const ORIGIN: Vector3f = Vector3f {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    // Where the game stood each one, and where he was put instead.
    static mut SPOT: [(Vector3f, Vector3f); MAX_FIGHTERS] = [(ORIGIN, ORIGIN); MAX_FIGHTERS];
    static mut ROARED: [bool; MAX_FIGHTERS] = [false; MAX_FIGHTERS];
    // The camera's last eye and target, how many frames it was seen, and his placement once fixed.
    static mut SEEN: [([[f32; 6]; 3], u8); MAX_FIGHTERS] = [([[0.0; 6]; 3], 0); MAX_FIGHTERS];
    static mut PLACED: [Option<(f32, Vector3f, Vector3f)>; MAX_FIGHTERS] = [None; MAX_FIGHTERS];
    let entry = boss_helpers::entry_id(module_accessor);
    let fighter_manager = boss_helpers::fighter_manager();
    if entry >= MAX_FIGHTERS {
        return;
    }
    if fighter_manager.is_null()
        || !FighterManager::is_result_mode(fighter_manager)
        || smash::app::stage::get_stage_id() != boss_helpers::STAGE_ID_RESULT
    {
        ROARED[entry] = false;
        PLACED[entry] = None;
        return;
    }
    let winner = result_view(module_accessor) < 0;
    let motion = MotionModule::motion_kind(module_accessor);
    let playing = MotionModule::frame(module_accessor) < MotionModule::end_frame(module_accessor) - 1.0;
    let roaring = motion == smash::hash40(GIGA_BOWSER_VICTORY) && playing;
    // The result's own motions come first, then he roars from his idle, which plays once, so it
    // is started again at its end.
    let next = if winner && !ROARED[entry] && motion == smash::hash40("wait") {
        ROARED[entry] = true;
        Some(GIGA_BOWSER_VICTORY)
    } else if !roaring && (motion != smash::hash40("wait") || !playing) {
        Some("wait")
    } else {
        None
    };
    if let Some(next) = next {
        MotionModule::change_motion(
            module_accessor,
            Hash40::new(next),
            0.0,
            1.0,
            false,
            0.0,
            false,
            false,
        );
    }
    // The game hides a second Giga Bowser.
    VisibilityModule::set_whole(module_accessor, true);
    let now = result_host_pos(module_accessor);
    let (spot, put) = SPOT[entry];
    if (now.x - put.x).hypot(now.z - put.z) > 0.1 {
        SPOT[entry] = (now, now);
        SEEN[entry].1 = 0;
        PLACED[entry] = None;
        return;
    }
    // The camera follows a fighter, so it has to stay on the spot he is moved away from.
    CameraModule::set_enable_update_pos(module_accessor, 0, 0);
    let (scale, pos, rot) = if !winner {
        let (scale, _, y) = loser_panel_fit("giga_bowser");
        (scale, Vector3f { y, ..spot }, ORIGIN)
    } else if let Some(placed) = PLACED[entry] {
        placed
    } else {
        let [eye_x, eye_y, eye_z] = camera_vector(camera_eye);
        let [target_x, target_y, target_z] = camera_vector(camera_target);
        let (seen, count) = &mut SEEN[entry];
        seen.rotate_left(1);
        seen[2] = [eye_x, eye_y, eye_z, target_x, target_y, target_z];
        *count = count.saturating_add(1);
        // The first frame may come before the camera starts, so it waits for three more.
        let camera = if *count >= 4 { settled_camera(seen) } else { seen[2] };
        let (_, height) = boss_middle_and_height("giga_bowser");
        let (scale, [x, y, z], turn) = stand_to_camera(
            [camera[0], camera[1], camera[2]],
            [camera[3], camera[4], camera[5]],
            camera_fov(),
            [spot.x, spot.y, spot.z],
            height,
            shown_winners() < 2,
        );
        let placed = (scale, Vector3f { x, y, z }, Vector3f { x: 0.0, y: turn, z: 0.0 });
        // He stands still where the camera ends up, rather than move with it.
        if *count >= 4 {
            PLACED[entry] = Some(placed);
        }
        placed
    };
    SPOT[entry] = (spot, pos);
    ModelModule::set_scale(module_accessor, scale);
    PostureModule::set_rot(module_accessor, &rot, 0);
    PostureModule::set_pos(module_accessor, &pos);
}

/// The game returns a vector in one SIMD register, which Rust cannot declare for an import.
unsafe fn camera_vector(get: unsafe extern "C" fn()) -> [f32; 3] {
    let get: unsafe extern "C" fn() -> core::arch::aarch64::float32x4_t = core::mem::transmute(get);
    let [x, y, z, _]: [f32; 4] = core::mem::transmute(get());
    [x, y, z]
}

/// The middle of a boss as seen from its own origin, and its height.
fn boss_middle_and_height(key: &str) -> ([f32; 3], f32) {
    match key {
        "galeem" => ([0.0, -11.4, -62.6], 163.0),
        "dharkon" => ([-8.0, -0.6, -96.2], 163.0),
        "galleom" => ([0.0, 45.0, 0.0], 120.0),
        "rathalos" => ([0.0, 40.0, 0.0], 105.0),
        "dracula" => ([0.0, 12.0, 0.0], 28.0),
        "giga_bowser" => ([0.0, 24.0, 8.0], 64.0),
        "ganon_boss" => ([0.0, 25.0, 0.0], 56.0),
        // Marx and the hands.
        _ => ([0.0, 24.0, 0.0], 56.0),
    }
}

/// The fighter a player is shown as (not, say, a Pokémon Trainer's resting Pokémon).
unsafe fn current_fighter(entry: i32) -> Option<u32> {
    let fighter_manager = boss_helpers::fighter_manager();
    if fighter_manager.is_null() {
        return None;
    }
    let entry = FighterManager::get_fighter_entry(fighter_manager, FighterEntryID(entry))
        as *mut smash::app::FighterEntry;
    let fighter = (!entry.is_null()).then(|| FighterEntry::current_fighter_id(entry) as u32)?;
    sv_battle_object::is_active(fighter).then_some(fighter)
}

/// Fighters in the main picture. The game's own list of winners leaves out a teammate that was
/// already knocked out, but still shows it.
unsafe fn shown_winners() -> usize {
    let fighter_manager = boss_helpers::fighter_manager();
    if fighter_manager.is_null() {
        return 0;
    }
    (0..FighterManager::entry_count(fighter_manager))
        .filter_map(|entry| current_fighter(entry))
        .filter(|fighter| result_view(sv_battle_object::module_accessor(*fighter)) < 0)
        .count()
}

/// Scale, position and rotation of a winning boss, which is placed by the camera.
unsafe fn winner_fit(key: &str, spot: &Vector3f) -> (f32, Vector3f, Vector3f) {
    let (center, height) = boss_middle_and_height(key);
    let (scale, [x, y, z], turn) = fit_to_camera(
        camera_vector(camera_eye),
        camera_vector(camera_target),
        camera_fov(),
        [spot.x, spot.y, spot.z],
        center,
        height,
        shown_winners() < 2,
    );
    let rot = Vector3f {
        x: 0.0,
        y: turn,
        z: 0.0,
    };
    (scale, Vector3f { x, y, z }, rot)
}

/// Size, position and turn (degrees) that show all of a boss from the front in any of the
/// victory shots: right of the name when it won alone, at its own spot in a winning team.
fn fit_to_camera(
    eye: [f32; 3],
    target: [f32; 3],
    fov_degrees: f32,
    host: [f32; 3],
    center: [f32; 3],
    height: f32,
    alone: bool,
) -> (f32, [f32; 3], f32) {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let look = sub(target, eye);
    let look = look.map(|axis| axis / dot(look, look).sqrt());
    let flat = look[0].hypot(look[2]).max(0.001);
    let right = [-look[2] / flat, 0.0, look[0] / flat];
    let up = [-right[2] * look[1], flat, right[0] * look[1]];
    // Nearer than the winner's spot, so a camera looking down does not sink it into the floor.
    let to_host = sub(host, eye).map(|axis| axis * 0.6);
    let depth = dot(to_host, look);
    let half_height = depth * (fov_degrees.to_radians() / 2.0).tan();
    let (scale, side) = if alone {
        (1.43 * half_height / height, 0.4 * half_height * 16.0 / 9.0)
    } else {
        (1.09 * half_height / height, dot(to_host, right))
    };
    let middle: [f32; 3] = core::array::from_fn(|axis| {
        eye[axis] + look[axis] * depth + right[axis] * side + up[axis] * half_height * 0.1
    });
    let front = sub(eye, middle);
    let flat = front[0].hypot(front[2]).max(0.001);
    let front = [front[0] / flat, 0.0, front[2] / flat];
    let across = [front[2], 0.0, -front[0]];
    let pos = core::array::from_fn(|axis| {
        let center =
            across[axis] * center[0] + [0.0, center[1], 0.0][axis] + front[axis] * center[2];
        middle[axis] - center * scale
    });
    (scale, pos, front[0].atan2(front[2]).to_degrees())
}

/// Where the eased results camera comes to rest, from three frames in a row: it closes a fixed
/// share of the gap each frame.
fn settled_camera(seen: &[[f32; 6]; 3]) -> [f32; 6] {
    core::array::from_fn(|axis| {
        let (first, second) = (seen[1][axis] - seen[0][axis], seen[2][axis] - seen[1][axis]);
        if (first - second).abs() < 1e-4 || second / first <= 0.0 || second / first >= 0.99 {
            seen[2][axis]
        } else {
            seen[2][axis] + second * second / (first - second)
        }
    })
}

/// Scale, feet and turn (degrees) that stand a walking boss on the floor in a victory shot, facing
/// the camera: his feet stay on the floor at his spot (pushed back until the shot shows them), right of
/// the name when he won alone, as tall as the shot allows.
fn stand_to_camera(
    eye: [f32; 3],
    target: [f32; 3],
    fov_degrees: f32,
    feet: [f32; 3],
    height: f32,
    alone: bool,
) -> (f32, [f32; 3], f32) {
    // Screen heights (-1 bottom, 1 top) of his feet at the lowest and of his head.
    const LOWEST_FEET: f32 = -0.8;
    let top = if alone { 0.75 } else { 0.6 };
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let look = sub(target, eye);
    let look = look.map(|axis| axis / dot(look, look).sqrt());
    let flat = look[0].hypot(look[2]).max(0.001);
    let right = [-look[2] / flat, 0.0, look[0] / flat];
    let up = [-right[2] * look[1], flat, right[0] * look[1]];
    let ahead = [look[0] / flat, 0.0, look[2] / flat];
    let tan = (fov_degrees.to_radians() / 2.0).tan();
    let mut feet = feet;
    let a = sub(feet, eye);
    if dot(a, up) < LOWEST_FEET * tan * dot(a, look) {
        let back = (LOWEST_FEET * tan * dot(a, look) - dot(a, up))
            / (dot(ahead, up) - LOWEST_FEET * tan * dot(ahead, look));
        feet = core::array::from_fn(|axis| feet[axis] + ahead[axis] * back);
    }
    if alone {
        let a = sub(feet, eye);
        let side = 0.4 * dot(a, look) * tan * 16.0 / 9.0 - dot(a, right);
        feet = core::array::from_fn(|axis| feet[axis] + right[axis] * side);
    }
    let a = sub(feet, eye);
    let tall = (top * tan * dot(a, look) - dot(a, up)) / (up[1] - top * tan * look[1]);
    let front = sub(eye, feet);
    ((tall / height).clamp(0.2, 4.0), feet, front[0].atan2(front[2]).to_degrees())
}

/// How large a boss is in a loser's panel, and how far right and up it is moved to fill it.
fn loser_panel_fit(key: &str) -> (f32, f32, f32) {
    match key {
        "galeem" => (0.05, -1.0, 11.5),
        "dharkon" => (0.055, -0.5, 10.0),
        "galleom" => (0.1, 0.0, 4.5),
        "rathalos" => (0.11, 0.0, 5.8),
        "dracula" => (0.65, 0.0, -4.0),
        "giga_bowser" => (0.035, 0.0, 9.6),
        "ganon_boss" => (0.2, 0.0, 5.0),
        // Marx and the hands.
        _ => (0.18, 0.0, 6.0),
    }
}

#[inline(always)]
unsafe fn maintain_result_presentation_item(
    module_accessor: *mut BattleObjectModuleAccessor,
    item_boma: *mut BattleObjectModuleAccessor,
    item_id: u32,
    profile: &ResultBossProfile,
    initialize: bool,
) {
    if module_accessor.is_null() || item_boma.is_null() {
        return;
    }
    let still_held = result_item_is_held_by_host(module_accessor, item_id);
    if initialize || still_held {
        detach_result_presentation_item(module_accessor, item_id, item_boma, true);
    } else {
        unlink_result_presentation_item(item_boma);
    }
    HitModule::set_whole(item_boma, smash::app::HitStatus(*HIT_STATUS_OFF), 0);
    JostleModule::set_status(item_boma, false);
    KineticModule::unable_energy_all(item_boma);
    VisibilityModule::set_whole(item_boma, true);
    let motion = result_idle_motion_for_profile(profile.key);
    if initialize || MotionModule::motion_kind(item_boma) != smash::hash40(motion) {
        MotionModule::change_motion(
            item_boma,
            Hash40::new(motion),
            0.0,
            1.0,
            false,
            0.0,
            false,
            false,
        );
    }
    let mut pos = result_host_pos(module_accessor);
    let scale;
    if match_host_result_view(module_accessor, item_boma) >= 0 {
        let (fit, x, y) = loser_panel_fit(profile.key);
        scale = fit;
        pos.x += x;
        pos.y += y;
    } else {
        let (fit, spot, rot) = winner_fit(profile.key, &pos);
        scale = fit;
        pos = spot;
        PostureModule::set_rot(item_boma, &rot, 0);
    }
    ModelModule::set_scale(item_boma, scale);
    RESULT_PRESENTATION[boss_helpers::entry_id(module_accessor)].pos = pos;
    PostureModule::set_pos(item_boma, &pos);
}

/// A boss's own idle script keeps it near the stage, but the losers' panels are filmed far
/// outside it, so on the results screen a shown boss stays where its fighter stands.
#[skyline::hook(replace = PostureModule::set_pos)]
unsafe fn hold_presentation_pos(boma: *mut BattleObjectModuleAccessor, pos: *const Vector3f) {
    if smash::app::stage::get_stage_id() == boss_helpers::STAGE_ID_RESULT {
        let id = (*boma).battle_object_id;
        let shown = &*(&raw const RESULT_PRESENTATION);
        if let Some(shown) = shown
            .iter()
            .find(|shown| shown.object_id != 0 && shown.object_id == id)
        {
            return original!()(boma, &shown.pos);
        }
    }
    original!()(boma, pos)
}

pub fn install() {
    unsafe { SET_BLEND_FN = crate::light_dark::find_unique(&SET_BLEND).unwrap_or(0) };
    skyline::install_hooks!(hold_presentation_pos);
}

#[inline(always)]
unsafe fn apply_result_presentation(
    module_accessor: *mut BattleObjectModuleAccessor,
    entry: usize,
) {
    if !RESULT_ITEM_CREATION_ENABLED || module_accessor.is_null() || entry >= MAX_FIGHTERS {
        return;
    }
    if smash::app::stage::get_stage_id() != boss_helpers::STAGE_ID_RESULT {
        return;
    }
    if RESULT_SCENE_TICK < RESULT_ITEM_SETTLE_TICKS {
        return;
    }

    let Some(profile) = winning_result_profile(entry) else {
        return;
    };
    let Some(item_kind) = result_item_kind_for_profile(profile.key) else {
        RESULT_PRESENTATION[entry].attempted = true;
        return;
    };
    if !result_presentation_kind_retired(item_kind) {
        return;
    }

    let state = RESULT_PRESENTATION[entry];
    if state.object_id != 0 {
        if sv_battle_object::is_active(state.object_id) {
            maintain_result_presentation_item(
                module_accessor,
                sv_battle_object::module_accessor(state.object_id),
                state.object_id,
                profile,
                false,
            );
        }
        return;
    }
    if state.attempted {
        return;
    }

    if let Some((_, held_id, held_boma)) =
        boss_helpers::held_item_by_kind(module_accessor, &[item_kind])
    {
        RESULT_PRESENTATION[entry] = ResultPresentationState {
            attempted: true,
            object_id: held_id,
            item_kind,
            pos: Vector3f {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
        };
        maintain_result_presentation_item(module_accessor, held_boma, held_id, profile, true);
        return;
    }

    ItemModule::have_item(module_accessor, ItemKind(item_kind), 0, 0, false, false);
    SoundModule::stop_se(module_accessor, Hash40::new("se_item_item_get"), 0);
    RESULT_PRESENTATION[entry].attempted = true;
    if let Some((_, held_id, held_boma)) =
        boss_helpers::held_item_by_kind(module_accessor, &[item_kind])
    {
        RESULT_PRESENTATION[entry].object_id = held_id;
        RESULT_PRESENTATION[entry].item_kind = item_kind;
        maintain_result_presentation_item(module_accessor, held_boma, held_id, profile, true);
        if crate::debug::enabled() {
            crate::boss_log!(
                "[PB][ResultPresentation] action=spawned entry={} logical_boss={} item_kind={} object_id=0x{:x} stage=0x{:x}",
                entry,
                profile.key,
                item_kind,
                held_id,
                boss_helpers::STAGE_ID_RESULT
            );
        }
    } else if crate::debug::enabled() {
        crate::boss_log!(
            "[PB][ResultPresentation] action=spawn_failed entry={} logical_boss={} item_kind={} stage=0x{:x}",
            entry,
            profile.key,
            item_kind,
            boss_helpers::STAGE_ID_RESULT
        );
    }
}

/// Runs from the Mario host callback. Result mutations are restricted to the
/// native top-rank winner set. Entry 0 is a valid result winner.
pub unsafe fn frame(module_accessor: *mut BattleObjectModuleAccessor) {
    if !custom_result_pipeline_enabled() || module_accessor.is_null() {
        return;
    }

    let fighter_manager = boss_helpers::fighter_manager();
    let result_mode = !fighter_manager.is_null() && FighterManager::is_result_mode(fighter_manager);
    let entry = boss_helpers::entry_id(module_accessor);
    if !result_mode {
        reset_result_reference_scene(entry);
        if LAST_RESULT_MODE {
            restore_result_wide_camera(module_accessor, "result_exit");
            retire_result_presentations();
            if crate::debug::enabled() {
                crate::boss_log!("[PB][ResultCamera] scene_exit reason=result_exit restored=true");
            }
        }
        LAST_RESULT_MODE = false;
        LAST_WINNER_PROBE_SIGNATURE = u64::MAX;
        LAST_STAGE_B_SIGNATURE = u64::MAX;
        LAST_RESULT_WIDE_CAMERA_SIGNATURE = u64::MAX;
        RESULT_SCENE_TICK = 0;
        return;
    }

    if !LAST_RESULT_MODE {
        LAST_RESULT_MODE = true;
        RESULT_SCENE_TICK = 0;
        LAST_WINNER_PROBE_SIGNATURE = u64::MAX;
        LAST_STAGE_B_SIGNATURE = u64::MAX;
        RESULT_WIDE_CAMERA = ResultWideCameraState::empty();
        LAST_RESULT_WIDE_CAMERA_SIGNATURE = u64::MAX;
        reset_result_presentation_scene();
        if crate::debug::enabled() {
            crate::boss_log!(
                "[PB][ResultCamera] scene_enter stage=0x{:x}",
                smash::app::stage::get_stage_id()
            );
        }
    }

    RESULT_SCENE_TICK = RESULT_SCENE_TICK.saturating_add(1);
    let participants = result_participants(fighter_manager);
    observe_result_reference(module_accessor, entry, participants, None);
    apply_result_presentation(module_accessor, entry);
    let Some(primary_winner_entry) = participants.primary() else {
        return;
    };

    log_result_winner_resolution(participants, primary_winner_entry);
    // No Contest still ranks whoever was ahead first, but nobody won: everyone there plays "lose",
    // and the screen waits on the game's own camera. The first frame has no motion yet.
    let motion = MotionModule::motion_kind(module_accessor);
    if motion == smash::hash40("lose") || motion == smash::hash40("invalid") {
        return;
    }
    apply_result_wide_camera(module_accessor, entry, primary_winner_entry);
}

#[cfg(test)]
mod tests {
    use super::{
        active_result_pipeline_stage_name, camera_type_as_i32, custom_result_pipeline_enabled,
        fit_to_camera, next_result_identity, result_idle_motion_for_profile,
        result_presentation_allowed, result_presentation_retirement_action,
        result_profile_for_ui_hash, ResultIdentity, ResultPresentationRetirementAction,
        CUSTOM_RESULT_AUDIO_ENABLED, DEFAULT_GIGA_BOWSER_RESULT_CAMERA_TYPE,
        RESULT_ITEM_CREATION_ENABLED,
    };

    #[test]
    fn winner_is_framed_right_of_the_name_and_faces_every_camera() {
        let center = [-8.0, -0.6, -96.2];
        // Mario's victory shots: from the front, and from behind and above.
        for (eye, target, fov) in [
            ([-11.2, 8.5, 29.1], [-10.8, 8.5, 28.2], 26.2),
            ([-75.5, 39.4, -70.4], [-74.8, 39.1, -69.7], 36.0),
        ] {
            let (scale, pos, turn) = fit_to_camera(eye, target, fov, [0.0; 3], center, 163.0, true);
            let (sin, cos) = turn.to_radians().sin_cos();
            let to_middle = [
                pos[0] + scale * (center[0] * cos + center[2] * sin) - eye[0],
                pos[1] + scale * center[1] - eye[1],
                pos[2] + scale * (center[2] * cos - center[0] * sin) - eye[2],
            ];
            let look = [target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]];
            let depth = to_middle[0] * look[0] + to_middle[2] * look[2];
            let side = to_middle[2] * look[0] - to_middle[0] * look[2];
            assert!(scale > 0.0 && depth > 0.0);
            assert!((0.1..0.5).contains(&(side / depth)), "{}", side / depth);
            let away = to_middle[0].hypot(to_middle[2]);
            assert!((sin * to_middle[0] + cos * to_middle[2]) / away < -0.999);
        }
    }

    #[test]
    fn the_results_camera_rest_is_known_from_its_first_frames() {
        // Its eye closes 15% of the gap a frame and its target 5.7% (13.0.5).
        let rest = [3.0, 64.0, 272.5, 28.8, 40.7, 0.0];
        let start = [0.4, 14.4, 194.9, 1.7, 2.7, 0.0];
        let at = |frame: i32| -> [f32; 6] {
            core::array::from_fn(|axis| {
                let keep: f32 = if axis < 3 { 0.85 } else { 0.943 };
                rest[axis] + (start[axis] - rest[axis]) * keep.powi(frame)
            })
        };
        for frame in [1, 5, 40, 400] {
            let settled = super::settled_camera(&[at(frame), at(frame + 1), at(frame + 2)]);
            for axis in 0..6 {
                assert!((settled[axis] - rest[axis]).abs() < 0.1, "frame {frame}: {settled:?}");
            }
        }
    }

    #[test]
    fn giga_bowser_stands_on_the_floor_in_every_victory_shot() {
        let screen = |eye: [f32; 3], target: [f32; 3], fov: f32, p: [f32; 3]| {
            let d = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]];
            let l = [target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]];
            let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
            let l = l.map(|axis| axis / n);
            let f = l[0].hypot(l[2]);
            let (r, u) = ([-l[2] / f, 0.0, l[0] / f], [-l[0] * l[1] / f, f, -l[2] * l[1] / f]);
            let depth = d[0] * l[0] + d[1] * l[1] + d[2] * l[2];
            let t = (fov.to_radians() / 2.0).tan();
            ((d[0] * r[0] + d[2] * r[2]) / (depth * t * 16.0 / 9.0), (d[0] * u[0] + d[1] * u[1] + d[2] * u[2]) / (depth * t))
        };
        // His own victory camera settled (13.0.5), its first frame, and a camera close and low.
        for (eye, target, fov, alone) in [
            ([-11.4, 81.7, 299.2], [14.6, 49.1, 0.0], 30.0, true),
            ([0.0, 5.6, 159.5], [0.0, 0.4, 0.0], 30.0, true),
            ([-11.4, 81.7, 299.2], [14.6, 49.1, 0.0], 30.0, false),
            ([0.0, 20.0, 60.0], [0.0, 15.0, 0.0], 30.0, true),
        ] {
            let (scale, feet, turn) = super::stand_to_camera(eye, target, fov, [0.0; 3], 64.0, alone);
            assert_eq!(feet[1], 0.0, "on the floor");
            let (x, low) = screen(eye, target, fov, feet);
            let (_, high) = screen(eye, target, fov, [feet[0], 64.0 * scale, feet[2]]);
            assert!(low >= -0.801, "feet in the shot: {low}");
            assert!((high - if alone { 0.75 } else { 0.6 }).abs() < 0.01, "head {high}");
            if alone {
                assert!((x - 0.4).abs() < 0.01, "right of the name: {x}");
            }
            let (sin, cos) = turn.to_radians().sin_cos();
            let away = [eye[0] - feet[0], eye[2] - feet[2]];
            assert!((sin * away[0] + cos * away[1]) / away[0].hypot(away[1]) > 0.999, "faces the camera");
        }
    }

    #[test]
    fn centralized_result_pipeline_keeps_camera_and_presentation() {
        assert_eq!(active_result_pipeline_stage_name(), "D_camera");
        assert!(custom_result_pipeline_enabled());
        assert!(RESULT_ITEM_CREATION_ENABLED);
        assert!(!CUSTOM_RESULT_AUDIO_ENABLED);
        assert_eq!(DEFAULT_GIGA_BOWSER_RESULT_CAMERA_TYPE, 0);
        assert_eq!(result_idle_motion_for_profile("rathalos"), "hovering_move");
        assert_eq!(result_idle_motion_for_profile("master_hand"), "wait");
        assert_eq!(result_idle_motion_for_profile("marx"), "wait");
    }

    #[test]
    fn result_item_creation_skips_only_giga_bowser() {
        assert!(result_presentation_allowed("galeem"));
        assert!(result_presentation_allowed("dharkon"));
        assert!(!result_presentation_allowed("giga_bowser"));
        assert!(result_presentation_allowed("master_hand"));
        assert!(result_presentation_allowed("crazy_hand"));
        assert!(result_presentation_allowed("wol_master_hand"));
        assert!(result_presentation_allowed("dracula"));
        assert!(result_presentation_allowed("ganon_boss"));
        assert!(result_presentation_allowed("galleom"));
        assert!(result_presentation_allowed("rathalos"));
        assert!(result_presentation_allowed("marx"));
    }

    #[test]
    fn result_presentation_retirement_blocks_recreation_until_inactive() {
        assert_eq!(
            result_presentation_retirement_action(0, false, false, false, false),
            ResultPresentationRetirementAction::Clear
        );
        assert_eq!(
            result_presentation_retirement_action(0x4000_0001, false, false, false, false),
            ResultPresentationRetirementAction::Clear
        );
        assert_eq!(
            result_presentation_retirement_action(0x4000_0001, true, true, false, false),
            ResultPresentationRetirementAction::Clear
        );
        assert_eq!(
            result_presentation_retirement_action(0x4000_0001, true, true, true, false),
            ResultPresentationRetirementAction::RequestRemoval
        );
        assert_eq!(
            result_presentation_retirement_action(0x4000_0001, true, true, true, true),
            ResultPresentationRetirementAction::Wait
        );
        assert_eq!(
            result_presentation_retirement_action(0x4000_0001, true, false, false, false),
            ResultPresentationRetirementAction::Wait
        );
    }

    #[test]
    fn battle_identity_snapshot_survives_until_result_mode() {
        let mut identity = ResultIdentity::empty();
        identity.logical_ui_hash = crate::to_hash40("ui_chara_masterhand").0;

        // Result mode no longer has a safe battle host to inspect. The
        // snapshot must therefore remain sufficient to resolve the boss.
        assert_eq!(
            result_profile_for_ui_hash(identity.logical_ui_hash).map(|profile| profile.key),
            Some("master_hand")
        );
        let kept = next_result_identity(identity, true, 0);
        assert_eq!(kept.logical_ui_hash, identity.logical_ui_hash);
    }

    #[test]
    fn vanilla_mario_drops_stale_marx_result_identity() {
        let mut identity = ResultIdentity::empty();
        identity.logical_ui_hash = crate::to_hash40("ui_chara_marx").0;
        let persist_marx = crate::to_hash40("ui_chara_marx").0;
        let next = next_result_identity(identity, false, persist_marx);
        assert_eq!(next.logical_ui_hash, 0);
        assert!(result_profile_for_ui_hash(next.logical_ui_hash).is_none());
    }

    #[test]
    fn hidden_host_replaces_stale_marx_with_current_boss() {
        let mut identity = ResultIdentity::empty();
        identity.logical_ui_hash = crate::to_hash40("ui_chara_marx").0;
        let wol = crate::to_hash40("ui_chara_mewtwo_masterhand").0;
        let next = next_result_identity(identity, true, wol);
        assert_eq!(
            result_profile_for_ui_hash(next.logical_ui_hash).map(|profile| profile.key),
            Some("wol_master_hand")
        );
    }

    #[test]
    fn camera_only_stage_rejects_unrepresentable_native_camera_types() {
        assert_eq!(camera_type_as_i32(0x0f), Some(0x0f));
        assert_eq!(camera_type_as_i32(i32::MAX as u64), Some(i32::MAX));
        assert_eq!(camera_type_as_i32(i32::MAX as u64 + 1), None);
    }
}

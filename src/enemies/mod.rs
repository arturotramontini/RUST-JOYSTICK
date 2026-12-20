pub mod approach;
pub mod config;
pub mod striker_gunfire;
pub mod striker_trails;
pub mod toxic_trails;
pub mod ui;
pub mod visuals;

pub use approach::{
    enemy_front_nose_pos, heavy_holds_dome_slot, step_enemy_flight, EnemyStepOutcome,
};
pub use config::EnemyOptions;
pub use striker_gunfire::StrikerGunfireState;
pub use striker_trails::StrikerTrailsState;
pub use toxic_trails::{
    toxic_carrier_minimap_captured_rgb, ToxicTrailsState, MAX_TOXIC_FILL_VERTICES,
    MAX_TOXIC_LINE_VERTICES, TOXIC_CARRIER_BASE_COLOR, TOXIC_CARRIER_CAPTURED_COLOR,
    TOXIC_CARRIER_MINIMAP_RGB, TOXIC_CARRIER_PRIMARY_COLOR,
};
pub use ui::draw_enemies_panel;
pub use visuals::{
    append_distant_enemy_glints, append_enemy_turret_lines, append_spawn_origin_markers,
    append_heavy_thrusters, append_striker_thrusters, HeavyTrailsState, MAX_ENEMY_LINE_VERTICES,
};

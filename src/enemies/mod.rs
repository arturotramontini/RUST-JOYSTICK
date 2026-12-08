pub mod approach;
pub mod config;
pub mod striker_trails;
pub mod toxic_trails;
pub mod ui;
pub mod visuals;

pub use approach::compute_enemy_approach_velocity;
pub use config::EnemyOptions;
pub use striker_trails::StrikerTrailsState;
pub use toxic_trails::{
    toxic_carrier_minimap_captured_rgb, ToxicTrailsState, MAX_TOXIC_FILL_VERTICES,
    MAX_TOXIC_LINE_VERTICES, TOXIC_CARRIER_BASE_COLOR, TOXIC_CARRIER_CAPTURED_COLOR,
    TOXIC_CARRIER_MINIMAP_RGB, TOXIC_CARRIER_PRIMARY_COLOR,
};
pub use ui::draw_enemies_panel;
pub use visuals::{append_enemy_turret_lines, MAX_ENEMY_LINE_VERTICES};

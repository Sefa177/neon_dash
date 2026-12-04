use eframe::egui;
use std::sync::{
atomic::{AtomicBool, Ordering},
Arc,
};
use std::thread;
use std::time::Duration;
#[allow(non_snake_case, unused_variables)]
unsafe fn PlaySoundW(_pszSound: *const u8, _hmod: usize, _fdwSound: u32) -> i32 { 0 }
const SND_MEMORY: u32 = 0x0004;
const SND_ASYNC: u32 = 0x0001;
const SND_LOOP: u32 = 0x0008;
fn build_bgm_wav() -> Vec<u8> {
let sample_rate: u32 = 22050;
let bpm = 138.0_f32;
let step_sec = 60.0 / bpm / 2.0;
let total_steps = 32usize;
let total_sec = step_sec * total_steps as f32;
let num_samples = (sample_rate as f32 * total_sec) as u32;
let data_bytes = num_samples * 2;
let total_size = 44 + data_bytes;
let mut buf = Vec::with_capacity(total_size as usize);
buf.extend_from_slice(b"RIFF");
buf.extend_from_slice(&(total_size - 8).to_le_bytes());
buf.extend_from_slice(b"WAVEfmt ");
buf.extend_from_slice(&16u32.to_le_bytes());
buf.extend_from_slice(&1u16.to_le_bytes());
buf.extend_from_slice(&1u16.to_le_bytes());
buf.extend_from_slice(&sample_rate.to_le_bytes());
buf.extend_from_slice(&(sample_rate * 2).to_le_bytes());
buf.extend_from_slice(&2u16.to_le_bytes());
buf.extend_from_slice(&16u16.to_le_bytes());
buf.extend_from_slice(b"data");
buf.extend_from_slice(&data_bytes.to_le_bytes());
let bass_notes: [f32; 8] = [65.41, 65.41, 77.78, 87.31, 98.00, 98.00, 87.31, 77.78];
let lead_notes: [f32; 16] = [
261.63, 311.13, 392.00, 523.25, 466.16, 392.00, 311.13, 392.00,
349.23, 415.30, 523.25, 698.46, 622.25, 523.25, 415.30, 392.00,
];
for i in 0..num_samples {
let t = i as f32 / sample_rate as f32;
let step_idx = ((t / step_sec) as usize) % total_steps;
let step_local = (t % step_sec) / step_sec;
let b_freq = bass_notes[(step_idx / 4) % bass_notes.len()];
let b_env = (1.0 - step_local).powf(1.4);
let bass = ((std::f32::consts::TAU * b_freq * t).sin()
+ 0.4 * (std::f32::consts::TAU * b_freq * 2.0 * t).sin())
* b_env
* 0.35;
let l_freq = lead_notes[step_idx % lead_notes.len()];
let l_env = if step_local < 0.1 {
step_local / 0.1
} else {
(1.0 - step_local).powf(2.0)
};
let sq = if (std::f32::consts::TAU * l_freq * t).sin() >= 0.0 {
1.0
} else {
-1.0
};
let lead = sq * l_env * 0.18;
let kick = if step_idx % 2 == 0 && step_local < 0.35 {
let k_freq = 140.0 * (1.0 - step_local * 2.2).max(0.25);
(std::f32::consts::TAU * k_freq * t).sin() * (1.0 - step_local / 0.35).powi(2) * 0.45
} else {
0.0
};
let sample = ((bass + lead + kick) * 24000.0).clamp(-32767.0, 32767.0) as i16;
buf.extend_from_slice(&sample.to_le_bytes());
}
buf
}
const TILE: f32 = 42.0;
const GROUND_Y: f32 = 0.0;
const CEIL_Y: f32 = 11.0 * TILE;
#[derive(Clone, Copy, PartialEq, Eq)]
enum GameMode {
Cube,
Ship,
Ball,
Ufo,
Wave,
Spider,
}
impl GameMode {
fn label(self) -> &'static str {
match self {
Self::Cube => "CUBE",
Self::Ship => "SHIP",
Self::Ball => "BALL",
Self::Ufo => "UFO",
Self::Wave => "WAVE",
Self::Spider => "SPIDER",
}
}
fn color(self) -> egui::Color32 {
match self {
Self::Cube => egui::Color32::from_rgb(80, 235, 120),
Self::Ship => egui::Color32::from_rgb(255, 110, 195),
Self::Ball => egui::Color32::from_rgb(255, 95, 70),
Self::Ufo => egui::Color32::from_rgb(255, 195, 55),
Self::Wave => egui::Color32::from_rgb(55, 225, 255),
Self::Spider => egui::Color32::from_rgb(185, 100, 255),
}
}
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum ObjKind {
Block,
Spike,
SpikeDown,
YellowPad,
YellowOrb,
PinkOrb,
GravFlip,
GravNormal,
Portal(GameMode),
Speed(u8),
}
impl ObjKind {
fn palette() -> &'static [(ObjKind, &'static str)] {
&[
(ObjKind::Block, "Blok"),
(ObjKind::Spike, "Diken ↑"),
(ObjKind::SpikeDown, "Diken ↓"),
(ObjKind::YellowPad, "Sarı Pad"),
(ObjKind::YellowOrb, "Sarı Orb"),
(ObjKind::PinkOrb, "Pembe Orb"),
(ObjKind::GravFlip, "Ters Yerçekimi"),
(ObjKind::GravNormal, "Düz Yerçekimi"),
(ObjKind::Portal(GameMode::Cube), "Portal: Cube"),
(ObjKind::Portal(GameMode::Ship), "Portal: Ship"),
(ObjKind::Portal(GameMode::Ball), "Portal: Ball"),
(ObjKind::Portal(GameMode::Ufo), "Portal: UFO"),
(ObjKind::Portal(GameMode::Wave), "Portal: Wave"),
(ObjKind::Portal(GameMode::Spider), "Portal: Spider"),
(ObjKind::Speed(0), "Hız 0.8x"),
(ObjKind::Speed(1), "Hız 1.0x"),
(ObjKind::Speed(2), "Hız 1.3x"),
]
}
}
#[derive(Clone, Copy)]
struct LevelObj {
gx: i32,
gy: i32,
kind: ObjKind,
}
#[derive(Clone)]
struct Particle {
x: f32,
y: f32,
vx: f32,
vy: f32,
life: f32,
color: egui::Color32,
}
#[derive(Clone)]
struct Checkpoint {
x: f32,
y: f32,
vy: f32,
mode: GameMode,
grav_dir: f32,
speed_mult: f32,
angle: f32,
}
fn build_builtin_level(idx: usize) -> (String, egui::Color32, Vec<LevelObj>) {
let mut objs = Vec::new();
let add = |list: &mut Vec<LevelObj>, gx: i32, gy: i32, kind: ObjKind| {
list.push(LevelObj { gx, gy, kind });
};
match idx {
0 => {
// Bölüm 1: NEON GENESIS (Cube -> Ship -> Ball -> Wave)
add(&mut objs, 14, 0, ObjKind::Spike);
add(&mut objs, 23, 0, ObjKind::Spike);
add(&mut objs, 24, 0, ObjKind::Spike);
add(&mut objs, 32, 0, ObjKind::Block);
add(&mut objs, 33, 0, ObjKind::Block);
add(&mut objs, 36, 0, ObjKind::Block);
add(&mut objs, 36, 1, ObjKind::Block);
add(&mut objs, 39, 0, ObjKind::Block);
add(&mut objs, 39, 1, ObjKind::Block);
add(&mut objs, 39, 2, ObjKind::Block);
add(&mut objs, 46, 0, ObjKind::YellowPad);
add(&mut objs, 48, 0, ObjKind::Spike);
add(&mut objs, 49, 0, ObjKind::Spike);
add(&mut objs, 50, 0, ObjKind::Spike);
add(&mut objs, 57, 0, ObjKind::Spike);
add(&mut objs, 58, 0, ObjKind::Spike);
add(&mut objs, 59, 2, ObjKind::YellowOrb);
add(&mut objs, 60, 0, ObjKind::Spike);
add(&mut objs, 61, 0, ObjKind::Spike);
// Ship bölümü
add(&mut objs, 68, 2, ObjKind::Portal(GameMode::Ship));
for x in 74..108 {
if x % 8 == 0 {
add(&mut objs, x, 0, ObjKind::Block);
add(&mut objs, x, 1, ObjKind::Block);
add(&mut objs, x, 2, ObjKind::Spike);
add(&mut objs, x + 4, 9, ObjKind::Block);
add(&mut objs, x + 4, 8, ObjKind::Block);
add(&mut objs, x + 4, 7, ObjKind::SpikeDown);
}
}
// Ball bölümü
add(&mut objs, 112, 2, ObjKind::Portal(GameMode::Ball));
for x in 110..150 {
add(&mut objs, x, 6, ObjKind::Block);
}
add(&mut objs, 120, 0, ObjKind::Spike);
add(&mut objs, 121, 0, ObjKind::Spike);
add(&mut objs, 128, 5, ObjKind::SpikeDown);
add(&mut objs, 129, 5, ObjKind::SpikeDown);
add(&mut objs, 137, 0, ObjKind::Spike);
add(&mut objs, 138, 0, ObjKind::Spike);
// Wave bölümü
add(&mut objs, 152, 2, ObjKind::Portal(GameMode::Wave));
add(&mut objs, 153, 2, ObjKind::Speed(2));
for step in 0..8 {
let bx = 158 + step * 6;
let h = if step % 2 == 0 { 2 } else { 4 };
for y in 0..h {
add(&mut objs, bx, y, ObjKind::Block);
add(&mut objs, bx + 1, y, ObjKind::Block);
}
for y in (h + 4)..10 {
add(&mut objs, bx, y, ObjKind::Block);
add(&mut objs, bx + 1, y, ObjKind::Block);
}
}
add(&mut objs, 210, 2, ObjKind::Portal(GameMode::Cube));
add(&mut objs, 211, 2, ObjKind::Speed(1));
add(&mut objs, 218, 0, ObjKind::Spike);
add(&mut objs, 219, 0, ObjKind::Spike);
(
"1. NEON GENESIS".to_string(),
egui::Color32::from_rgb(20, 48, 115),
objs,
)
}
1 => {
// Bölüm 2: GRAVITY VORTEX (UFO + Spider + Ters Yerçekimi)
add(&mut objs, 12, 0, ObjKind::Spike);
add(&mut objs, 16, 2, ObjKind::YellowOrb);
add(&mut objs, 18, 0, ObjKind::Spike);
add(&mut objs, 19, 0, ObjKind::Spike);
add(&mut objs, 26, 1, ObjKind::Portal(GameMode::Ufo));
for k in 0..6 {
let bx = 32 + k * 7;
let gap = 3 + (k % 3);
for y in 0..10 {
if y < gap || y > gap + 2 {
add(&mut objs, bx, y, ObjKind::Block);
}
}
}
add(&mut objs, 76, 2, ObjKind::Portal(GameMode::Spider));
for x in 74..120 {
add(&mut objs, x, 7, ObjKind::Block);
}
add(&mut objs, 84, 0, ObjKind::Spike);
add(&mut objs, 85, 0, ObjKind::Spike);
add(&mut objs, 92, 6, ObjKind::SpikeDown);
add(&mut objs, 93, 6, ObjKind::SpikeDown);
add(&mut objs, 101, 0, ObjKind::Spike);
add(&mut objs, 102, 0, ObjKind::Spike);
add(&mut objs, 110, 6, ObjKind::SpikeDown);
add(&mut objs, 122, 2, ObjKind::Portal(GameMode::Cube));
add(&mut objs, 126, 0, ObjKind::YellowPad);
add(&mut objs, 130, 4, ObjKind::GravFlip);
for x in 130..155 {
add(&mut objs, x, 7, ObjKind::Block);
}
add(&mut objs, 140, 6, ObjKind::SpikeDown);
add(&mut objs, 148, 6, ObjKind::SpikeDown);
add(&mut objs, 155, 5, ObjKind::GravNormal);
add(&mut objs, 165, 0, ObjKind::Spike);
(
"2. GRAVITY VORTEX".to_string(),
egui::Color32::from_rgb(78, 22, 108),
objs,
)
}
_ => {
// Bölüm 3: HYPER OVERDRIVE (Tüm 6 Mod + Hız Portalları)
let modes = [
GameMode::Cube,
GameMode::Ship,
GameMode::Ball,
GameMode::Ufo,
GameMode::Wave,
GameMode::Spider,
];
for (i, &m) in modes.iter().enumerate() {
let base = 10 + i as i32 * 26;
add(&mut objs, base, 2, ObjKind::Portal(m));
if i % 2 == 1 {
add(&mut objs, base + 1, 2, ObjKind::Speed(2));
}
if m == GameMode::Ball || m == GameMode::Spider {
for x in base..(base + 24) {
add(&mut objs, x, 7, ObjKind::Block);
}
add(&mut objs, base + 9, 0, ObjKind::Spike);
add(&mut objs, base + 16, 6, ObjKind::SpikeDown);
} else {
add(&mut objs, base + 8, 0, ObjKind::Spike);
add(&mut objs, base + 9, 0, ObjKind::Spike);
add(&mut objs, base + 16, 0, ObjKind::Block);
add(&mut objs, base + 16, 1, ObjKind::Block);
add(&mut objs, base + 17, 2, ObjKind::Spike);
}
}
add(&mut objs, 172, 2, ObjKind::Portal(GameMode::Cube));
add(&mut objs, 178, 0, ObjKind::Spike);
(
"3. HYPER OVERDRIVE".to_string(),
egui::Color32::from_rgb(112, 24, 48),
objs,
)
}
}
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum ScreenState {
Menu,
Playing,
Editor,
}
struct NeonDashApp {
screen: ScreenState,
level_idx: usize,
level_name: String,
bg_tint: egui::Color32,
objects: Vec<LevelObj>,
end_x: f32,
// Oyuncu fiziği
px: f32,
py: f32,
vy: f32,
mode: GameMode,
grav_dir: f32,
speed_mult: f32,
angle: f32,
grounded: bool,
attempt: usize,
best_pct: [f32; 4],
dead_timer: f32,
won: bool,
jump_buffer_used: bool,
wave_trail: Vec<egui::Pos2>,
particles: Vec<Particle>,
// Practice Mode & Debug
practice_mode: bool,
checkpoints: Vec<Checkpoint>,
show_hitboxes: bool,
noclip: bool,
// Level Editor
selected_tool: usize,
editor_scroll_x: f32,
// Ses
bgm_wav: Arc<Vec<u8>>,
music_on: Arc<AtomicBool>,
}
impl NeonDashApp {
fn new() -> Self {
let bgm_wav = Arc::new(build_bgm_wav());
let music_on = Arc::new(AtomicBool::new(true));
let wav_clone = bgm_wav.clone();
unsafe {
PlaySoundW(
wav_clone.as_ptr(),
0,
SND_MEMORY | SND_ASYNC | SND_LOOP,
);
}
let (level_name, bg_tint, objects) = build_builtin_level(0);
let max_gx = objects.iter().map(|o| o.gx).max().unwrap_or(180) + 16;
let mut app = Self {
screen: ScreenState::Menu,
level_idx: 0,
level_name,
bg_tint,
objects,
end_x: max_gx as f32 * TILE,
px: 2.0 * TILE,
py: 0.0,
vy: 0.0,
mode: GameMode::Cube,
grav_dir: 1.0,
speed_mult: 1.0,
angle: 0.0,
grounded: true,
attempt: 1,
best_pct: [0.0; 4],
dead_timer: 0.0,
won: false,
jump_buffer_used: false,
wave_trail: Vec::new(),
particles: Vec::new(),
practice_mode: false,
checkpoints: Vec::new(),
show_hitboxes: false,
noclip: false,
selected_tool: 0,
editor_scroll_x: 0.0,
bgm_wav,
music_on,
};
app.reset_run(true);
app
}
fn load_level(&mut self, idx: usize) {
self.level_idx = idx;
if idx < 3 {
let (name, tint, objs) = build_builtin_level(idx);
self.level_name = name;
self.bg_tint = tint;
self.objects = objs;
} else {
self.level_name = "4. CUSTOM EDITOR LEVEL".to_string();
self.bg_tint = egui::Color32::from_rgb(18, 68, 72);
}
let max_gx = self.objects.iter().map(|o| o.gx).max().unwrap_or(120) + 16;
self.end_x = max_gx as f32 * TILE;
self.checkpoints.clear();
self.reset_run(true);
}
fn reset_run(&mut self, full_restart: bool) {
if full_restart {
self.attempt = 1;
self.checkpoints.clear();
} else {
self.attempt += 1;
}
self.dead_timer = 0.0;
self.won = false;
self.particles.clear();
self.wave_trail.clear();
self.jump_buffer_used = false;
if self.practice_mode && !full_restart {
if let Some(cp) = self.checkpoints.last() {
self.px = cp.x;
self.py = cp.y;
self.vy = cp.vy;
self.mode = cp.mode;
self.grav_dir = cp.grav_dir;
self.speed_mult = cp.speed_mult;
self.angle = cp.angle;
self.grounded = false;
return;
}
}
self.px = 2.0 * TILE;
self.py = 0.0;
self.vy = 0.0;
self.mode = GameMode::Cube;
self.grav_dir = 1.0;
self.speed_mult = 1.0;
self.angle = 0.0;
self.grounded = true;
}
fn save_checkpoint(&mut self) {
self.checkpoints.push(Checkpoint {
x: self.px,
y: self.py,
vy: self.vy,
mode: self.mode,
grav_dir: self.grav_dir,
speed_mult: self.speed_mult,
angle: self.angle,
});
}
fn kill_player(&mut self) {
if self.noclip || self.dead_timer > 0.0 {
return;
}
self.dead_timer = 0.55;
let col = self.mode.color();
for i in 0..26 {
let a = (i as f32) * std::f32::consts::TAU / 26.0;
let spd = 140.0 + ((i * 37) % 260) as f32;
self.particles.push(Particle {
x: self.px + TILE * 0.5,
y: self.py + TILE * 0.5,
vx: a.cos() * spd,
vy: a.sin() * spd + 120.0,
life: 0.55,
color: col,
});
}
}
fn step_physics(&mut self, dt: f32, held: bool, just_pressed: bool) {
for p in &mut self.particles {
p.x += p.vx * dt;
p.y += p.vy * dt;
p.vy -= 900.0 * dt;
p.life -= dt;
}
self.particles.retain(|p| p.life > 0.0);
if self.dead_timer > 0.0 {
self.dead_timer -= dt;
if self.dead_timer <= 0.0 {
self.reset_run(false);
}
return;
}
if self.won {
return;
}
let base_speed = 435.0 * self.speed_mult;
self.px += base_speed * dt;
let pct = ((self.px / self.end_x) * 100.0).clamp(0.0, 100.0);
if !self.practice_mode && !self.noclip && pct > self.best_pct[self.level_idx] {
self.best_pct[self.level_idx] = pct;
}
if self.px >= self.end_x {
self.won = true;
return;
}
if !held {
self.jump_buffer_used = false;
}
let grav = 2850.0 * self.grav_dir;
match self.mode {
GameMode::Cube => {
if held && self.grounded {
self.vy = 845.0 * self.grav_dir;
self.grounded = false;
self.jump_buffer_used = true;
}
self.vy -= grav * dt;
self.py += self.vy * dt;
if !self.grounded {
self.angle += 7.2 * self.grav_dir * dt;
} else {
let snap = (self.angle / std::f32::consts::FRAC_PI_2).round()
* std::f32::consts::FRAC_PI_2;
self.angle += (snap - self.angle) * (dt * 25.0).min(1.0);
}
}
GameMode::Ship => {
let thrust = if held { 2200.0 * self.grav_dir } else { -1450.0 * self.grav_dir };
self.vy = (self.vy + thrust * dt).clamp(-580.0, 580.0);
self.py += self.vy * dt;
self.angle = (self.vy / 750.0).clamp(-0.65, 0.65);
}
GameMode::Ball => {
if just_pressed && self.grounded {
self.grav_dir = -self.grav_dir;
self.vy = 260.0 * self.grav_dir;
self.grounded = false;
}
self.vy -= grav * 0.9 * dt;
self.py += self.vy * dt;
self.angle += 8.5 * self.grav_dir * dt;
}
GameMode::Ufo => {
if just_pressed {
self.vy = 560.0 * self.grav_dir;
self.grounded = false;
}
self.vy -= grav * 0.72 * dt;
self.py += self.vy * dt;
self.angle = (self.vy / 950.0).clamp(-0.45, 0.45);
}
GameMode::Wave => {
let dir = if held { 1.0 } else { -1.0 };
self.vy = base_speed * dir * self.grav_dir;
self.py += self.vy * dt;
self.angle = if held { 0.72 * self.grav_dir } else { -0.72 * self.grav_dir };
self.wave_trail
.push(egui::pos2(self.px + TILE * 0.5, self.py + TILE * 0.5));
if self.wave_trail.len() > 260 {
self.wave_trail.remove(0);
}
}
GameMode::Spider => {
if just_pressed && self.grounded {
self.grav_dir = -self.grav_dir;
for _ in 0..14 {
self.particles.push(Particle {
x: self.px + TILE * 0.5,
y: self.py + TILE * 0.5,
vx: -80.0,
vy: 0.0,
life: 0.25,
color: GameMode::Spider.color(),
});
}
let mut target_y = if self.grav_dir < 0.0 {
CEIL_Y - TILE
} else {
GROUND_Y
};
for obj in &self.objects {
if obj.kind == ObjKind::Block {
let bx = obj.gx as f32 * TILE;
let by = obj.gy as f32 * TILE;
if self.px + TILE * 0.85 > bx && self.px + TILE * 0.15 < bx + TILE {
if self.grav_dir < 0.0 && by >= self.py + TILE {
target_y = target_y.min(by - TILE);
} else if self.grav_dir > 0.0 && by + TILE <= self.py {
target_y = target_y.max(by + TILE);
}
}
}
}
self.py = target_y;
self.vy = 0.0;
self.grounded = true;
} else {
self.vy -= grav * dt;
self.py += self.vy * dt;
}
}
}
self.grounded = false;
if self.py <= GROUND_Y {
self.py = GROUND_Y;
if self.grav_dir > 0.0 {
self.vy = 0.0;
self.grounded = true;
} else if self.mode == GameMode::Wave {
self.kill_player();
return;
}
}
if self.py + TILE >= CEIL_Y {
self.py = CEIL_Y - TILE;
if self.grav_dir < 0.0 {
self.vy = 0.0;
self.grounded = true;
} else if self.mode == GameMode::Wave {
self.kill_player();
return;
}
}
let p_left = self.px + 5.0;
let p_right = self.px + TILE - 5.0;
let p_bot = self.py + 3.0;
let p_top = self.py + TILE - 3.0;
let objs_copy = self.objects.clone();
for obj in &objs_copy {
let bx = obj.gx as f32 * TILE;
let by = obj.gy as f32 * TILE;
if bx + TILE < p_left - TILE || bx > p_right + TILE {
continue;
}
match obj.kind {
ObjKind::Block => {
if p_right > bx && p_left < bx + TILE && p_top > by && p_bot < by + TILE {
if self.mode == GameMode::Wave {
self.kill_player();
return;
}
let overlap_top = (by + TILE) - self.py;
let overlap_bot = (self.py + TILE) - by;
if self.grav_dir > 0.0 && self.vy <= 0.0 && overlap_top < 18.0 {
self.py = by + TILE;
self.vy = 0.0;
self.grounded = true;
} else if self.grav_dir < 0.0 && self.vy >= 0.0 && overlap_bot < 18.0 {
self.py = by - TILE;
self.vy = 0.0;
self.grounded = true;
} else {
self.kill_player();
return;
}
}
}
ObjKind::Spike | ObjKind::SpikeDown => {
let sx1 = bx + TILE * 0.28;
let sx2 = bx + TILE * 0.72;
let sy1 = by + TILE * 0.15;
let sy2 = by + TILE * 0.78;
if p_right > sx1 && p_left < sx2 && p_top > sy1 && p_bot < sy2 {
self.kill_player();
return;
}
}
ObjKind::YellowPad => {
if p_right > bx && p_left < bx + TILE && p_top > by && p_bot < by + TILE * 0.45
{
self.vy = 1120.0 * self.grav_dir;
self.grounded = false;
}
}
ObjKind::YellowOrb | ObjKind::PinkOrb => {
if just_pressed
&& p_right > bx - 8.0
&& p_left < bx + TILE + 8.0
&& p_top > by - 8.0
&& p_bot < by + TILE + 8.0
{
let power = if obj.kind == ObjKind::YellowOrb {
840.0
} else {
620.0
};
self.vy = power * self.grav_dir;
self.grounded = false;
self.jump_buffer_used = true;
}
}
ObjKind::GravFlip => {
if p_right > bx && p_left < bx + TILE && p_top > by && p_bot < by + TILE {
self.grav_dir = -1.0;
}
}
ObjKind::GravNormal => {
if p_right > bx && p_left < bx + TILE && p_top > by && p_bot < by + TILE {
self.grav_dir = 1.0;
}
}
ObjKind::Portal(m) => {
if p_right > bx && p_left < bx + TILE && p_top > by && p_bot < by + TILE {
if self.mode != m {
self.mode = m;
self.wave_trail.clear();
}
}
}
ObjKind::Speed(s) => {
if p_right > bx && p_left < bx + TILE && p_top > by && p_bot < by + TILE {
self.speed_mult = match s {
0 => 0.8,
2 => 1.32,
_ => 1.0,
};
}
}
}
}
}
}
impl NeonDashApp {
fn draw_world(&self, painter: &egui::Painter, rect: egui::Rect, cam_x: f32) {
let ground_screen_y = rect.bottom() - 78.0;
let to_screen = |wx: f32, wy: f32| -> egui::Pos2 {
egui::pos2(rect.left() + (wx - cam_x), ground_screen_y - wy)
};
// Arka plan ve nabız gibi atan neon ızgara
painter.rect_filled(rect, 0.0, self.bg_tint);
let grid_step = TILE * 2.0;
let start_gx = ((cam_x / grid_step).floor() as i32) - 1;
let end_gx = start_gx + (rect.width() / grid_step) as i32 + 3;
let line_col = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 18);
for gx in start_gx..end_gx {
let sx = rect.left() + (gx as f32 * grid_step - cam_x * 0.5).rem_euclid(rect.width() + grid_step) - grid_step;
painter.line_segment(
[egui::pos2(sx, rect.top()), egui::pos2(sx, ground_screen_y)],
egui::Stroke::new(1.0, line_col),
);
}
// Zemin ve tavan
let floor_rect = egui::Rect::from_min_max(
egui::pos2(rect.left(), ground_screen_y),
egui::pos2(rect.right(), rect.bottom()),
);
painter.rect_filled(floor_rect, 0.0, egui::Color32::from_rgb(12, 14, 24));
painter.line_segment(
[
egui::pos2(rect.left(), ground_screen_y),
egui::pos2(rect.right(), ground_screen_y),
],
egui::Stroke::new(2.5, egui::Color32::from_rgb(90, 220, 255)),
);
let ceil_sy = ground_screen_y - CEIL_Y;
if ceil_sy > rect.top() {
painter.line_segment(
[
egui::pos2(rect.left(), ceil_sy),
egui::pos2(rect.right(), ceil_sy),
],
egui::Stroke::new(2.0, egui::Color32::from_rgb(90, 220, 255)),
);
}
// Objeler
for obj in &self.objects {
let wx = obj.gx as f32 * TILE;
let wy = obj.gy as f32 * TILE;
if wx + TILE < cam_x - TILE || wx > cam_x + rect.width() + TILE {
continue;
}
let p_min = to_screen(wx, wy + TILE);
let p_max = to_screen(wx + TILE, wy);
let r = egui::Rect::from_min_max(p_min, p_max);
match obj.kind {
ObjKind::Block => {
painter.rect_filled(r, 2.0, egui::Color32::from_rgb(16, 18, 30));
painter.rect_stroke(
r,
2.0,
egui::Stroke::new(2.0, egui::Color32::from_rgb(110, 235, 255)),
);
}
ObjKind::Spike => {
let pts = vec![
egui::pos2(r.left() + 2.0, r.bottom()),
egui::pos2(r.center().x, r.top() + 3.0),
egui::pos2(r.right() - 2.0, r.bottom()),
];
painter.add(egui::Shape::convex_polygon(
pts,
egui::Color32::from_rgb(20, 12, 24),
egui::Stroke::new(2.0, egui::Color32::from_rgb(255, 75, 110)),
));
}
ObjKind::SpikeDown => {
let pts = vec![
egui::pos2(r.left() + 2.0, r.top()),
egui::pos2(r.center().x, r.bottom() - 3.0),
egui::pos2(r.right() - 2.0, r.top()),
];
painter.add(egui::Shape::convex_polygon(
pts,
egui::Color32::from_rgb(20, 12, 24),
egui::Stroke::new(2.0, egui::Color32::from_rgb(255, 75, 110)),
));
}
ObjKind::YellowPad => {
let pad = egui::Rect::from_min_max(
egui::pos2(r.left() + 4.0, r.bottom() - 10.0),
egui::pos2(r.right() - 4.0, r.bottom()),
);
painter.rect_filled(pad, 3.0, egui::Color32::from_rgb(255, 225, 50));
}
ObjKind::YellowOrb | ObjKind::PinkOrb => {
let col = if obj.kind == ObjKind::YellowOrb {
egui::Color32::from_rgb(255, 225, 50)
} else {
egui::Color32::from_rgb(255, 105, 210)
};
painter.circle_filled(r.center(), TILE * 0.34, col);
painter.circle_stroke(
r.center(),
TILE * 0.44,
egui::Stroke::new(2.0, egui::Color32::WHITE),
);
}
ObjKind::GravFlip | ObjKind::GravNormal => {
let col = if obj.kind == ObjKind::GravFlip {
egui::Color32::from_rgb(255, 210, 45)
} else {
egui::Color32::from_rgb(65, 175, 255)
};
painter.rect_stroke(r.expand2(egui::vec2(-6.0, 14.0)), 8.0, egui::Stroke::new(3.5, col));
}
ObjKind::Portal(m) => {
let pr = r.expand2(egui::vec2(-4.0, 18.0));
painter.rect_stroke(pr, 10.0, egui::Stroke::new(4.0, m.color()));
painter.text(
pr.center(),
egui::Align2::CENTER_CENTER,
m.label(),
egui::FontId::monospace(10.0),
egui::Color32::WHITE,
);
}
ObjKind::Speed(s) => {
let (lbl, col) = match s {
0 => ("0.8x", egui::Color32::from_rgb(255, 170, 60)),
2 => ("1.3x", egui::Color32::from_rgb(80, 255, 140)),
_ => ("1.0x", egui::Color32::from_rgb(90, 200, 255)),
};
painter.circle_stroke(r.center(), TILE * 0.42, egui::Stroke::new(3.0, col));
painter.text(
r.center(),
egui::Align2::CENTER_CENTER,
lbl,
egui::FontId::monospace(11.0),
col,
);
}
}
if self.show_hitboxes {
painter.rect_stroke(
r,
0.0,
egui::Stroke::new(1.0, egui::Color32::from_rgb(255, 50, 50)),
);
}
}
// Bitiş duvarı
let end_sx = rect.left() + (self.end_x - cam_x);
if end_sx >= rect.left() && end_sx <= rect.right() {
painter.line_segment(
[egui::pos2(end_sx, rect.top()), egui::pos2(end_sx, ground_screen_y)],
egui::Stroke::new(5.0, egui::Color32::from_rgb(90, 255, 140)),
);
}
// Practice Checkpoint elmasları
for cp in &self.checkpoints {
let cpos = to_screen(cp.x + TILE * 0.5, cp.y + TILE * 0.5);
let d = 10.0;
let pts = vec![
egui::pos2(cpos.x, cpos.y - d),
egui::pos2(cpos.x + d, cpos.y),
egui::pos2(cpos.x, cpos.y + d),
egui::pos2(cpos.x - d, cpos.y),
];
painter.add(egui::Shape::convex_polygon(
pts,
egui::Color32::from_rgb(70, 255, 130),
egui::Stroke::new(1.5, egui::Color32::WHITE),
));
}
// Wave izi
if self.wave_trail.len() >= 2 {
let pts: Vec<egui::Pos2> = self
.wave_trail
.iter()
.map(|p| to_screen(p.x, p.y))
.collect();
painter.add(egui::Shape::line(
pts,
egui::Stroke::new(4.0, GameMode::Wave.color()),
));
}
// Oyuncu ikonu
if self.dead_timer <= 0.0 && self.screen == ScreenState::Playing {
let center = to_screen(self.px + TILE * 0.5, self.py + TILE * 0.5);
let half = TILE * 0.48;
let (sin_a, cos_a) = self.angle.sin_cos();
let rot = |dx: f32, dy: f32| -> egui::Pos2 {
egui::pos2(
center.x + dx * cos_a - dy * sin_a,
center.y - (dx * sin_a + dy * cos_a),
)
};
let quad = vec![
rot(-half, -half),
rot(half, -half),
rot(half, half),
rot(-half, half),
];
painter.add(egui::Shape::convex_polygon(
quad,
self.mode.color(),
egui::Stroke::new(2.2, egui::Color32::WHITE),
));
painter.circle_filled(center, 6.0, egui::Color32::from_rgb(18, 22, 34));
if self.show_hitboxes {
let hb = egui::Rect::from_center_size(center, egui::vec2(TILE - 8.0, TILE - 6.0));
painter.rect_stroke(hb, 0.0, egui::Stroke::new(1.5, egui::Color32::GREEN));
}
}
// Patlama parçacıkları
for p in &self.particles {
let pos = to_screen(p.x, p.y);
painter.rect_filled(
egui::Rect::from_center_size(pos, egui::vec2(8.0, 8.0)),
1.0,
p.color,
);
}
}
}
impl eframe::App for NeonDashApp {
fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
ctx.request_repaint();
let dt = ctx.input(|i| i.unstable_dt).clamp(0.001, 0.033);
// Kısayollar
if ctx.input(|i| i.key_pressed(egui::Key::H)) {
self.show_hitboxes = !self.show_hitboxes;
}
if ctx.input(|i| i.key_pressed(egui::Key::N)) {
self.noclip = !self.noclip;
}
egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
ui.horizontal(|ui| {
ui.label(
egui::RichText::new("⚡ NEON DASH (RUST 60 FPS ENGINE)")
.strong()
.color(egui::Color32::from_rgb(90, 235, 255)),
);
ui.separator();
if ui.button("🏠 MENÜ").clicked() {
self.screen = ScreenState::Menu;
}
if ui.button("🛠 EDITOR").clicked() {
self.screen = ScreenState::Editor;
self.editor_scroll_x = 0.0;
}
ui.separator();
let prac_lbl = if self.practice_mode {
"💎 PRACTICE: AÇIK"
} else {
"💎 PRACTICE: KAPALI"
};
if ui.selectable_label(self.practice_mode, prac_lbl).clicked() {
self.practice_mode = !self.practice_mode;
self.reset_run(true);
}
ui.checkbox(&mut self.show_hitboxes, "Hitbox (H)");
ui.checkbox(&mut self.noclip, "Noclip (N)");
ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
let m_on = self.music_on.load(Ordering::Relaxed);
if ui
.button(if m_on { "🔊 MÜZİK: AÇIK" } else { "🔇 MÜZİK: KAPALI" })
.clicked()
{
if m_on {
self.music_on.store(false, Ordering::Relaxed);
unsafe {
PlaySoundW(std::ptr::null(), 0, 0);
}
} else {
self.music_on.store(true, Ordering::Relaxed);
let wav = self.bgm_wav.clone();
unsafe {
PlaySoundW(wav.as_ptr(), 0, SND_MEMORY | SND_ASYNC | SND_LOOP);
}
}
}
});
});
});
match self.screen {
ScreenState::Menu => {
egui::CentralPanel::default().show(ctx, |ui| {
ui.vertical_centered(|ui| {
ui.add_space(45.0);
ui.label(
egui::RichText::new("NEON DASH")
.size(48.0)
.strong()
.color(egui::Color32::from_rgb(90, 235, 255)),
);
ui.label("Saf Rust 60 FPS Ritim & Platform Motoru • 6 Oyun Modu + Level Editor");
ui.add_space(30.0);
let levels = [
(0, "1. NEON GENESIS", "Cube • Ship • Ball • Wave"),
(1, "2. GRAVITY VORTEX", "UFO • Spider • Ters Yerçekimi"),
(2, "3. HYPER OVERDRIVE", "6 Modun Tamamı + Hız Portalları"),
(3, "4. CUSTOM EDITOR LEVEL", "Kendi Tasarladığın Bölümü Oyna"),
];
for (idx, title, desc) in levels {
let best = self.best_pct[idx];
let btn = egui::Button::new(
egui::RichText::new(format!(
"▶  {}   —   {}   [Rekor: %{:.0}]",
title, desc, best
))
.size(17.0),
)
.min_size(egui::vec2(640.0, 52.0));
if ui.add(btn).clicked() {
self.load_level(idx);
self.screen = ScreenState::Playing;
}
ui.add_space(10.0);
}
ui.add_space(20.0);
ui.label("Kontroller: Space / W / Yukarı Ok / Sol Tık = Zıpla  |  Z = Checkpoint  |  X = Sil  |  R = Yeniden Başla");
});
});
}
ScreenState::Playing => {
let held = ctx.input(|i| {
i.key_down(egui::Key::Space)
|| i.key_down(egui::Key::W)
|| i.key_down(egui::Key::ArrowUp)
|| i.pointer.primary_down()
});
let just_pressed = ctx.input(|i| {
i.key_pressed(egui::Key::Space)
|| i.key_pressed(egui::Key::W)
|| i.key_pressed(egui::Key::ArrowUp)
|| i.pointer.primary_pressed()
});
if ctx.input(|i| i.key_pressed(egui::Key::R)) {
self.reset_run(true);
}
if self.practice_mode && ctx.input(|i| i.key_pressed(egui::Key::Z)) {
self.save_checkpoint();
}
if self.practice_mode && ctx.input(|i| i.key_pressed(egui::Key::X)) {
self.checkpoints.pop();
}
self.step_physics(dt, held, just_pressed);
egui::CentralPanel::default()
.frame(egui::Frame::none())
.show(ctx, |ui| {
let rect = ui.available_rect_before_wrap();
let painter = ui.painter_at(rect);
let cam_x = (self.px - 220.0).max(0.0);
self.draw_world(&painter, rect, cam_x);
// Üst ilerleme çubuğu ve Attempt yazısı
let pct = ((self.px / self.end_x) * 100.0).clamp(0.0, 100.0);
let bar_w = 360.0;
let bar_rect = egui::Rect::from_center_size(
egui::pos2(rect.center().x, rect.top() + 22.0),
egui::vec2(bar_w, 12.0),
);
painter.rect_stroke(bar_rect, 4.0, egui::Stroke::new(1.5, egui::Color32::WHITE));
let fill_rect = egui::Rect::from_min_size(
bar_rect.min,
egui::vec2(bar_w * (pct / 100.0), 12.0),
);
painter.rect_filled(fill_rect, 4.0, egui::Color32::from_rgb(80, 245, 130));
painter.text(
egui::pos2(bar_rect.right() + 12.0, bar_rect.center().y),
egui::Align2::LEFT_CENTER,
format!("%{:.0}  [{}]", pct, self.mode.label()),
egui::FontId::monospace(13.0),
egui::Color32::WHITE,
);
let att_x = rect.left() + (80.0 - cam_x);
if att_x > rect.left() - 200.0 {
painter.text(
egui::pos2(att_x, rect.center().y - 80.0),
egui::Align2::LEFT_CENTER,
format!("ATTEMPT {}", self.attempt),
egui::FontId::monospace(28.0),
egui::Color32::from_rgba_unmultiplied(255, 255, 255, 160),
);
}
if self.won {
let card = egui::Rect::from_center_size(rect.center(), egui::vec2(440.0, 150.0));
painter.rect_filled(card, 10.0, egui::Color32::from_rgba_unmultiplied(12, 16, 28, 240));
painter.rect_stroke(card, 10.0, egui::Stroke::new(2.0, egui::Color32::from_rgb(80, 245, 130)));
painter.text(
egui::pos2(card.center().x, card.top() + 45.0),
egui::Align2::CENTER_CENTER,
"LEVEL COMPLETE! %100",
egui::FontId::monospace(24.0),
egui::Color32::from_rgb(80, 245, 130),
);
painter.text(
egui::pos2(card.center().x, card.top() + 95.0),
egui::Align2::CENTER_CENTER,
format!("Toplam Deneme: {}  •  Tekrar için R tuşuna bas", self.attempt),
egui::FontId::monospace(13.0),
egui::Color32::WHITE,
);
}
});
}
ScreenState::Editor => {
egui::TopBottomPanel::bottom("editor_palette").show(ctx, |ui| {
ui.horizontal_wrapped(|ui| {
let pal = ObjKind::palette();
for (i, &(_k, name)) in pal.iter().enumerate() {
if ui.selectable_label(self.selected_tool == i, name).clicked() {
self.selected_tool = i;
}
}
ui.separator();
if ui.button("🗑 TÜMÜNÜ TEMİZLE").clicked() {
self.objects.clear();
}
if ui.button("▶ TEST PLAY").clicked() {
self.level_idx = 3;
self.load_level(3);
self.screen = ScreenState::Playing;
}
});
});
egui::CentralPanel::default()
.frame(egui::Frame::none())
.show(ctx, |ui| {
let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
if resp.dragged_by(egui::PointerButton::Secondary) {
self.editor_scroll_x = (self.editor_scroll_x - resp.drag_delta().x).max(0.0);
}
let wheel = ctx.input(|i| i.smooth_scroll_delta.x - i.smooth_scroll_delta.y);
if wheel.abs() > 0.1 {
self.editor_scroll_x = (self.editor_scroll_x + wheel).max(0.0);
}
let painter = ui.painter_at(rect);
self.draw_world(&painter, rect, self.editor_scroll_x);
let ground_screen_y = rect.bottom() - 78.0;
if let Some(pos) = resp.interact_pointer_pos() {
let gx = ((pos.x - rect.left() + self.editor_scroll_x) / TILE).floor() as i32;
let gy = ((ground_screen_y - pos.y) / TILE).floor() as i32;
if gx >= 0 && gy >= 0 && gy <= 10 {
if resp.clicked() || resp.dragged_by(egui::PointerButton::Primary) {
let kind = ObjKind::palette()[self.selected_tool].0;
self.objects.retain(|o| !(o.gx == gx && o.gy == gy));
self.objects.push(LevelObj { gx, gy, kind });
} else if resp.middle_clicked() {
self.objects.retain(|o| !(o.gx == gx && o.gy == gy));
}
}
}
painter.text(
egui::pos2(rect.left() + 14.0, rect.top() + 16.0),
egui::Align2::LEFT_CENTER,
"EDITOR: Sol Tık = Koy | Orta Tık = Sil | Sağ Tık Sürükle / Tekerlek = Kaydır",
egui::FontId::monospace(13.0),
egui::Color32::WHITE,
);
});
}
}
}
}
fn main() -> eframe::Result<()> {
let options = eframe::NativeOptions {
viewport: egui::ViewportBuilder::default()
.with_title("Neon Dash — Saf Rust 60 FPS Engine")
.with_inner_size([1200.0, 680.0]),
..Default::default()
};
eframe::run_native(
"Neon Dash",
options,
Box::new(|_cc| Ok(Box::new(NeonDashApp::new()))),
)
}




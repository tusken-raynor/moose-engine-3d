//! The Moose test app: fly through a level.
//!
//! cargo run --release -p moose-app -- [options]
//!
//! Options (all but the screenshot ones can also be changed in the options menu, Esc):
//!   --level NAME          level in assets/levels (default shiny_rooms.mmp)
//!   --assets DIR          the asset directory (levels, models, textures, materials and
//!                         sounds), in place of the repository's assets/: converted game
//!                         data kept outside the repository
//!   --size WxH            framebuffer size (default 1280x720)
//!   --bump SHADER         bump mapping, for materials that have it: normal (the default)
//!                         or off
//!   --specular ON         specular highlights, for materials that have them: on (the
//!                         default) or off
//!   --sky STYLE           sky materials: box (the default) or flat (their simple_sky
//!                         variant)
//!   --bloom MODE          glow around light past white: sun (the sun's, the default),
//!                         bright (and any near-white pixel's), or off
//!   --fps N               frame rate cap (default 60; 0 starts uncapped)
//!   --screenshot FILE     render one frame from the spawn point to a PNG and exit,
//!                         without opening a window
//!   --at X,Y,Z,YAW,PITCH[,ROLL]  camera for --screenshot (degrees)
//!   --edit                start in the level editor (Tab switches)
//!   --view V, --wire, --zoom S  the editor's view (3d, top, bottom, front, back, left,
//!                         right, or a 2D view turned YAW,PITCH degrees from front), wireframe
//!                         over the 3D view (F5), and 2D views' pixels per meter
//!   --select NAME         in the editor, start with the entity NAME (or surface:N,
//!                         sector:N, vertex:N, light:N) selected, in its mode
//!   --mode M, --panel P   in the editor, the mode (sector, face or vertex) and a menu open
//!                         on the panel (add, world, controls, lights, meta, materials,
//!                         material-editor, material-editor:shader, material-editor:texture)
//!   --edit-model          in the editor, open the mesh editor on the selected entity's
//!                         model; --polygon N also selects its polygon N
//!   --lock-flashlight X,Y,Z,YAW,PITCH  start with the flashlight locked where it would be
//!                         on a player standing there
//!   --flashlight-at X,Y,Z,DX,DY,DZ  start with the flashlight locked at X,Y,Z, aimed along
//!                         DX,DY,DZ
//!   --translucent-crates, --per-pixel-crates, --unlit  start with translucent or
//!                         per-pixel crates, or with lighting off
//!   --bounces N           how many reflections deep mirrors go (default 1)
//!   --f0 X                reflectance of shiny surfaces seen head-on, 0-1 (default 0.15)
//!   --fade M              how far past a textured shiny surface its reflection fades out,
//!                         in meters (default 5; 0 for no fade)
//!   --water               shiny floors start as water, not plain reflective tiles;
//!                         water ripples like Half-Life's software renderer's
//!   --no-flashlight       start with the player's flashlight off
//!   --fullscreen          start fullscreen (Alt+Enter switches)
//!   --cone MODE           how the flashlight's cone is drawn: beam (faded pixel by pixel
//!                         with its shadow; the default), sampled (lit at sample points)
//!                         or soft (lit at sample points as they are, fading over all 20
//!                         degrees: the cheapest)
//!   --no-shadows          start with shadows off
//!   --no-sun              start with the level's directional lights off
//!   --softness K          every light's source size (its shadows' softness) times K: its
//!                         own size at 1 (the default), hard shadows at 0
//!   --dynamic-softness K  the same for shadows carved every frame, dynamic lights' (the
//!                         flashlight's) and moving occluders', at most --softness (default 1)
//!   --no-shadow-cache     carve static lights' shadows every frame (to compare)
//!   --blur-scale N        pixels per cell of the grid blurred shadows are blurred on, each
//!                         way (default 8; it must divide 8, the rows per band)
//!   --blur-half-rate      blur grid cells twice as wide as they are tall
//!   --no-dynamic-shadows  only baked shadows: none from the flashlight or moving lights,
//!                         moving occluders, or on moving surfaces (no carving per frame)
//!   --hud, --menu PAGE    for --screenshot: draw the debug HUD, or a menu page (main,
//!                         lighting, flashlight, rendering, sampling, controls), over it
//!   --flashlight-fade D   how wide the flashlight's cone fades, in degrees, inside its 20
//!                         degree edge (default 8; 0 is a hard edge)
//!   --dither-beam         draw the flashlight beam's fade as a stipple (an ordered dither)
//!   --probes M            bake ambient light probes M meters apart at load (0, the
//!                         default: none): light bounced off what the lights reach, added
//!                         to the ambient light
//!   --probe-fade S        how long a probe drawn again fades to its new light, in seconds
//!                         (default 0.1)
//!   --all-far-probes      far from the eye, draw every probe again, not every other one
//!   --drawn-probes        draw probes again whole each time, not relit from a buffer of
//!                         what they see (to compare)
//!   --smooth-probes       blend the 27 probes around a point by a quadratic B-spline: no
//!                         bands where the cells meet
//!   --probe-size N        each face of a probe's cube map N pixels each way (8, 16, the
//!                         default, or 32)
//!   --basic-ambient       the ambient light the level's one color, everywhere and from
//!                         every way: none of the above, nor its shape by direction
//!   --contact-shadows X   how much entities darken the ambient light where they touch or
//!                         nearly touch surfaces, 0 (the default: none) to 1
//!   --probe-rate N        draw the probes near the eye again N times a second (farther
//!                         ones 8 times less often), blending them to their new light
//!                         (0, the default: never)
//!   --flat-ambient-bumps  the ambient light bumps normal-mapped surfaces the same whichever
//!                         way they face, not from the way it is brightest (cheaper where
//!                         the ambient light alone reaches)
//!   --smooth-edges        smooth the edges between surfaces (anti-aliasing)
//!   --fly                 start flying (no gravity; Space/C rise and sink) rather than
//!                         walking (see the Physics Spec)
//!   --no-sound            don't open a sound device (see the Sound Spec)
//!   --volume X            the loudness of everything, 0-1 (default 1)
//!   --no-level-lights     start with the level's own lights off, leaving the flashlight and
//!                         the ambient light (on by default; --level-lights is accepted too)
//!   --time T              seconds into the water's animation (and the day), for --screenshot
//!   --time-of-day F       for a level with a day and night: the time of day at the start
//!                         (0 midnight, 0.25 sunrise, 0.5 noon, 0.75 sunset)
//!   --weather W           the clouds' weather, 0 clear to 1 overcast (the level's otherwise)
//!   --cycle MODE          the day and night: running (the default), held or off
//!   --bench N             for --screenshot: render the frame N more times and print the
//!                         average view and raster times (for measuring)
//!   --views FILE          for --screenshot: first render a frame from each camera in FILE
//!                         (one X,Y,Z,YAW,PITCH[,ROLL] a line), printing each before it's
//!                         drawn (for sweeping views for crashes)
//!   --show-shadow-mesh    overlay the shadow pieces' outlines (F4; see `draw_shadow_mesh`)
//!   --show-samples        overlay where shading is sampled (sample rows red, sample
//!                         points green)
//!   --min-step N          smallest sample spacing, in pixels: on steep surfaces, and where
//!                         probing puts sample points closer (see --refine)
//!   --light-spacing N     widest sample spacing on lit surfaces, in pixels
//!   --steep-limit X       how much depth may change across a cell held to the minimum
//!                         spacing before steep surfaces go finer anyway (default 0.25;
//!                         "off" never does)
//!   --penumbra-threshold X  how much a spot light's cone may fade across a cell of sample
//!                         points where its penumbra crosses (default 0.125; 0 for no
//!                         limit)
//!   --refine X            probe and refine: how far off, in levels, the light may be in the
//!                         middle of a polygon's part of a tile before its sample points
//!                         are put closer together (default 2; 0 for off)
//!   --penumbra X          spot lights' penumbra as a multiple of their own (default 1)
//!   --step-threshold X    how much depth may change across a cell before perspective asks
//!                         for finer spacing (default 1/16 = 0.0625)
//!
//! Controls: WASD walk, Space jump, C crouch, Shift run (flying, in the menu's Controls:
//! Space/C up and down, Shift faster), mouse/trackpad or arrows look, E use what you look at (a hotkey: bind another on the Controls page), U lock the flashlight in place (again: back on the shoulder), Esc options menu
//! (arrows choose and change, Enter picks, Backspace goes back), F1 print a command line that
//! reproduces this view, F3 debug HUD, F4 shadow mesh, Alt+Enter fullscreen, F12 screenshot. Every other setting
//! is in the menu, where B on a setting binds a key to it (pressed while playing, it does
//! what Enter does there; kept in ~/.config/moose/keys.txt), and Delete unbinds it. While playing, the cursor is locked (hidden) for mouse look; in the menu
//! it is free.

mod daynight;
mod editor;
mod editor_keys;
mod editor_panel;
mod gui;
mod material_edit;
mod material_screen;
mod probes;
use moose_materials as materials;
mod mesh_edit;
mod scripts;
mod ui;
mod wire;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use glam::Vec3;
use moose_assets::{Assets, LevelDoc, Light, MATERIAL_SLOTS, MaterialLibrary, ModelDoc, Ripples, SoundId, Texture, TextureId};
use moose_audio::{Audio, Listener, Play, Playing};
use moose_physics::{CharacterConfig, CharacterId, Physics};
use moose_present::{Display, Key, MouseButton};
use materials::{FrameSettings, Materials, ShaderIds};
use moose_raster::post::{Bloom, BloomConfig};
use moose_raster::{Params, RasterConfig, RasterPath, Renderer, Surface, Target};
use moose_scene::{Camera, Viewport, World};
use moose_view::{MAX_SHADOW_SLOTS, PolygonSource, ViewGeometry};

const EYE_HEIGHT: f32 = 1.7;
/// Time kept back from drawing probes before a frame is due (see `App::idle_probes`).
const IDLE_MARGIN: Duration = Duration::from_millis(1);
const MOVE_SPEED: f32 = 3.0; // m/s
const FAST: f32 = 3.0;
/// Running (Shift, while walking) is this many times walking speed, and crouching this many.
const RUN: f32 = 2.0;
const CROUCH: f32 = 0.5;
const TURN_SPEED: f32 = 2.0; // rad/s
/// Mouse look, as in v1: radians per pixel the pointer moves (pi * 1.5 / 1000).
const MOUSE_TURN: f32 = std::f32::consts::PI * 1.5 / 1000.0;
/// Mouse look smoothing, cycled with M: a window in seconds (0 for none). The pointer's
/// motion reaches each frame unevenly (the system reports it at its own rate, not the
/// frame's), so each frame's motion is turned evenly over the window after it, and a frame
/// turns by the parts of all the windows it overlaps: a moving average of the pointer's
/// speed. Steady hand movement becomes steady turning at any frame rate, all of it is
/// turned in the end, and it lags by half the window on average.
const MOUSE_SMOOTHING: [f64; 4] = [0.0, 0.05, 0.1, 0.15];
const RADIUS: f32 = 0.25; // how close the camera may get to a wall
/// Default frame rate cap (`--fps`).
const MAX_FPS: u32 = 60;
/// Reflectance of shiny surfaces seen head-on (Schlick's F0), cycled with F. 0.04 is about
/// glass or polished stone; 1 is a perfect mirror.
const REFLECTANCE: [f32; 4] = [0.04, 0.15, 0.4, 1.0];
/// The Volume setting's choices.
const VOLUMES: [f32; 6] = [0.0, 0.1, 0.25, 0.5, 0.75, 1.0];
/// How far the player walks between footsteps, in meters.
const STRIDE: f32 = 1.3;
/// Footsteps' pitches, in turn, so no two in a row sound the same.
const STEP_PITCHES: [f32; 4] = [1.0, 0.92, 1.06, 0.97];
/// How far past a textured shiny surface its reflection fades out, in meters (0 = no fade),
/// cycled with G.
const FADE_RANGE: [f32; 5] = [0.0, 1.0, 2.5, 5.0, 10.0];

/// Heights the Resolution setting steps through (widths from the starting size's shape).
const HEIGHTS: [u32; 8] = [360, 480, 540, 720, 900, 1080, 1440, 2160];
/// Penumbra thresholds the menu steps through (see `RasterConfig::penumbra_threshold`; 0 is
/// off).
const PENUMBRA_THRESHOLDS: [f32; 4] = [0.25, 0.125, 0.0625, 0.0];

/// How much the menu shrinks and grows spot lights' penumbra, each step.
const PENUMBRA_STEP: f32 = 1.25;

/// The player's flashlight: a spot light mounted on their right shoulder, at
/// this offset from the eye in camera space (x right, y up, -z forward), aimed where they
/// look.
const FLASHLIGHT_OFFSET: Vec3 = Vec3::new(0.25, -0.2, 0.0);
const FLASHLIGHT_COLOR: Vec3 = Vec3::new(3.4, 3.5, 3.9);
/// How far it reaches, in meters.
const FLASHLIGHT_RANGE: f32 = 16.0;
/// Its cone's outer half-angle, in degrees.
const FLASHLIGHT_OUTER: f32 = 20.0;
/// How the flashlight's cone is drawn: a beam (its cone drawn pixel by pixel with its
/// shadow; see `Light::beam`), lit at sample points, or lit at them as they are and fading
/// over all of it (see `Light::coarse`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cone {
    Beam,
    Sampled,
    Soft,
}

/// How wide its cone fades inside that, in degrees, as the menu steps through them
/// (`--flashlight-fade`): the inner half-angle is the outer less this. 0 is a hard edge.
const FLASHLIGHT_FADES: [f32; 6] = [0.0, 2.0, 4.0, 8.0, 14.0, 20.0];
/// Multiples of every light's own source size the menu steps through, for all shadows and
/// again for those carved every frame (`--softness`, `--dynamic-softness`): shadows soften
/// over the part of the source an occluder covers; 0 casts hard shadows, 1 is the light's
/// own size. Each light's size is its own: a level light's `radius=`, the sun's angle in
/// the level, the flashlight's `FLASHLIGHT_RADIUS`.
const SOFTNESS: [f32; 5] = [0.0, 1.0, 2.0, 4.0, 6.0];
/// How much entities darken the ambient light where they touch surfaces, to choose from
/// (see `RasterConfig::contact_strength`).
const CONTACT_STRENGTHS: [f32; 4] = [0.0, 0.25, 0.5, 1.0];
/// The radius of the flashlight's source, in meters.
const FLASHLIGHT_RADIUS: f32 = 0.05;

/// Steep surface limits the menu steps through (see `RasterConfig::steep_limit`).
const STEEP_LIMITS: [f32; 5] = [0.125, 0.25, 0.5, 1.0, f32::INFINITY];

/// How much wider the sun's disk is drawn than its light's angle (the real sun's 0.53
/// degrees is two pixels across at 720p).
const SUN_DISK_SCALE: f32 = 2.5;
/// Bloom: how strong the glow is, of light past white alone and with the bright pass, and
/// where the bright pass starts (the brightest channel, 0 to 1).
const BLOOM_STRENGTH: f32 = 1.0;
const BLOOM_BRIGHT_STRENGTH: f32 = 0.45;
const BLOOM_THRESHOLD: f32 = 0.85;
/// Entities drawn with a material that reads their own cube map (`@cube`, mirror balls)
/// get one baked at load, of their surroundings, faces this many texels across.
const CUBE_SIZE: u32 = 128;

#[derive(Clone)]
struct Options {
    level: String,
    /// The asset directory, if not the repository's `assets/`.
    assets: Option<String>,
    width: u32,
    height: u32,
    screenshot: Option<String>,
    /// Start in the editor, with an entity (by name) or a surface (`surface:N`) selected.
    edit: bool,
    select: Option<String>,
    /// Open the mesh editor on the selected entity's model, with polygon N selected.
    edit_model: Option<Option<usize>>,
    /// The editor's view, its wireframe over the 3D view, and its 2D views' scale.
    view: editor::ViewMode,
    /// The editor's mode and the menu open on its panel (`--mode`, `--panel`).
    mode: Option<String>,
    panel: Option<String>,
    wire: bool,
    zoom: Option<f32>,
    at: Option<[f32; 6]>,
    lock_flashlight: Option<[f32; 6]>,
    /// The flashlight locked at this position, aimed this way.
    flashlight_at: Option<[f32; 6]>,
    translucent_crates: bool,
    per_pixel_crates: bool,
    unlit: bool,
    bounces: u8,
    f0: f32,
    fade: f32,
    fps: u32,
    bump: Bump,
    specular: bool,
    sky: SkyStyle,
    bloom: BloomMode,
    water: bool,
    no_flashlight: bool,
    fullscreen: bool,
    cone: Cone,
    level_lights: bool,
    no_shadows: bool,
    no_sun: bool,
    softness: f32,
    dynamic_softness: f32,
    /// For screenshots: draw the debug HUD, or a menu page, over the frame.
    hud: bool,
    menu: Option<Page>,
    no_shadow_cache: bool,
    no_dynamic_shadows: bool,
    blur_scale: Option<u32>,
    blur_half_rate: bool,
    flashlight_fade: f32,
    time: f32,
    /// The day's start and the weather (`--time-of-day`, `--weather`), and how the day goes
    /// (`--cycle`).
    time_of_day: Option<f32>,
    weather: Option<f32>,
    cycle: CycleMode,
    /// For --screenshot: render the frame this many times more, and report the average.
    bench: u32,
    /// For --screenshot: cameras to render a frame from first, one a line.
    views: Option<String>,
    show_samples: bool,
    /// Draw the shadow pieces' outlines over the frame (F4).
    show_shadow_mesh: bool,
    dither_beam: bool,
    flat_ambient_bumps: bool,
    probes: f32,
    smooth_probes: bool,
    drawn_probes: bool,
    probe_fade: f32,
    all_far_probes: bool,
    probe_rate: f32,
    contact_shadows: f32,
    probe_size: u32,
    basic_ambient: bool,
    smooth_edges: bool,
    /// Start flying rather than walking.
    fly: bool,
    /// Don't open a sound device; and the loudness of everything.
    no_sound: bool,
    volume: f32,
    /// `RasterConfig` spacing limits, if given.
    min_step: Option<u32>,
    light_spacing: Option<u32>,
    steep_limit: Option<f32>,
    step_threshold: Option<f32>,
    penumbra_threshold: Option<f32>,
    refine: Option<f32>,
    penumbra: f32,
}

/// `X,Y,Z,YAW,PITCH[,ROLL]` for `option` (roll 0 if not given).
fn pose(text: &str, option: &str) -> Result<[f32; 6], String> {
    let mut v = numbers(text, option)?;
    if v.len() == 5 {
        v.push(0.0);
    }
    v.try_into().map_err(|_| format!("{option} is X,Y,Z,YAW,PITCH[,ROLL]"))
}

/// Comma-separated numbers for `option`.
fn numbers(text: &str, option: &str) -> Result<Vec<f32>, String> {
    text.split(',')
        .map(|n| n.trim().parse::<f32>())
        .collect::<Result<_, _>>()
        .map_err(|_| format!("bad {option}"))
}

fn parse_args() -> Result<Options, String> {
    parse_options(std::env::args().skip(1))
}

/// Options from command-line arguments (without the program's name).
fn parse_options(args: impl IntoIterator<Item = String>) -> Result<Options, String> {
    let mut o = Options {
        level: "shiny_rooms.mmp".into(),
        assets: None,
        width: 1280,
        height: 720,
        screenshot: None,
        edit: false,
        select: None,
        edit_model: None,
        view: editor::ViewMode::Perspective,
        mode: None,
        panel: None,
        wire: false,
        zoom: None,
        at: None,
        lock_flashlight: None,
        flashlight_at: None,
        translucent_crates: false,
        per_pixel_crates: false,
        unlit: false,
        bounces: 2,
        f0: 0.15,
        fade: 5.0,
        fps: MAX_FPS,
        bump: Bump::Normal,
        sky: SkyStyle::Box,
        bloom: BloomMode::Sun,
        specular: true,
        water: false,
        no_flashlight: false,
        fullscreen: false,
        cone: Cone::Beam,
        no_shadows: false,
        no_sun: false,
        softness: 1.0,
        dynamic_softness: 1.0,
        hud: false,
        menu: None,
        no_shadow_cache: false,
        no_dynamic_shadows: false,
        blur_scale: None,
        blur_half_rate: false,
        flashlight_fade: FLASHLIGHT_FADES[3],
        level_lights: true,
        time: 0.0,
        time_of_day: None,
        weather: None,
        cycle: CycleMode::Running,
        bench: 0,
        views: None,
        show_samples: false,
        show_shadow_mesh: false,
        dither_beam: false,
        flat_ambient_bumps: false,
        probes: 0.0,
        smooth_probes: false,
        drawn_probes: false,
        probe_fade: 0.1,
        all_far_probes: false,
        probe_rate: 0.0,
        contact_shadows: 0.0,
        probe_size: 16,
        basic_ambient: false,
        smooth_edges: false,
        fly: false,
        no_sound: false,
        volume: 1.0,
        min_step: None,
        light_spacing: None,
        steep_limit: None,
        step_threshold: None,
        penumbra_threshold: None,
        refine: None,
        penumbra: 1.0,
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--level" => o.level = value()?,
            "--assets" => o.assets = Some(value()?),
            "--size" => {
                let v = value()?;
                let (w, h) = v.split_once('x').ok_or("--size is WxH, like 1280x720")?;
                o.width = w.parse().map_err(|_| "bad width")?;
                o.height = h.parse().map_err(|_| "bad height")?;
            }
            "--screenshot" => o.screenshot = Some(value()?),
            "--edit" => o.edit = true,
            "--wire" => o.wire = true,
            "--view" => {
                let name = value()?;
                o.view = match name.as_str() {
                    "3d" => editor::ViewMode::Perspective,
                    // (`side` as it was: along -X.)
                    "side" => editor::ViewMode::Ortho(wire::Axis::RIGHT),
                    _ => editor::ViewMode::Ortho(match wire::Axis::named(&name) {
                        Some(axis) => axis,
                        // A turned one: YAW,PITCH (degrees).
                        None => match numbers(&name, "--view")?[..] {
                            [yaw, pitch] => wire::Axis::FRONT.turned(yaw, pitch),
                            _ => return Err("--view is 3d, top, bottom, front, back, left, right or YAW,PITCH".into()),
                        },
                    }),
                }
            }
            "--zoom" => o.zoom = Some(value()?.parse().map_err(|_| "bad --zoom")?),
            "--select" => o.select = Some(value()?),
            "--mode" => o.mode = Some(value()?),
            "--panel" => o.panel = Some(value()?),
            "--edit-model" => o.edit_model = Some(None),
            "--polygon" => {
                o.edit_model = Some(Some(value()?.parse().map_err(|_| "bad --polygon")?));
            }
            "--at" => o.at = Some(pose(&value()?, "--at")?),
            "--lock-flashlight" => o.lock_flashlight = Some(pose(&value()?, "--lock-flashlight")?),
            "--flashlight-at" => {
                let v = numbers(&value()?, "--flashlight-at")?;
                o.flashlight_at =
                    Some(v.try_into().map_err(|_| "--flashlight-at is X,Y,Z,DX,DY,DZ")?);
            }
            "--translucent-crates" => o.translucent_crates = true,
            "--per-pixel-crates" => o.per_pixel_crates = true,
            "--unlit" => o.unlit = true,
            "--bounces" => o.bounces = value()?.parse().map_err(|_| "bad --bounces")?,
            "--f0" => o.f0 = value()?.parse().map_err(|_| "bad --f0")?,
            "--fade" => o.fade = value()?.parse().map_err(|_| "bad --fade")?,
            "--fps" => o.fps = value()?.parse().map_err(|_| "bad --fps")?,
            "--bump" => {
                let name = value()?;
                o.bump = Bump::ALL.into_iter().find(|b| b.name() == name).ok_or_else(|| {
                    format!("--bump is one of {}", Bump::ALL.map(Bump::name).join(", "))
                })?;
            }
            "--sky" => {
                let name = value()?;
                o.sky = SkyStyle::ALL.into_iter().find(|v| v.name() == name).ok_or_else(|| {
                    format!("--sky is one of {}", SkyStyle::ALL.map(SkyStyle::name).join(", "))
                })?;
            }
            "--bloom" => {
                let name = value()?;
                o.bloom = BloomMode::ALL.into_iter().find(|v| v.name() == name).ok_or_else(|| {
                    format!("--bloom is one of {}", BloomMode::ALL.map(BloomMode::name).join(", "))
                })?;
            }
            "--specular" => {
                o.specular = match value()?.as_str() {
                    "on" => true,
                    "off" => false,
                    _ => return Err("--specular is on or off".into()),
                }
            }
            "--water" => o.water = true,
            "--no-flashlight" => o.no_flashlight = true,
            "--fullscreen" => o.fullscreen = true,
            "--cone" => {
                o.cone = match value()?.as_str() {
                    "beam" => Cone::Beam,
                    "sampled" => Cone::Sampled,
                    "soft" => Cone::Soft,
                    _ => return Err("--cone is beam, sampled or soft".into()),
                }
            }
            "--no-shadows" => o.no_shadows = true,
            "--no-sun" => o.no_sun = true,
            "--hud" => o.hud = true,
            "--menu" => {
                let name = value()?;
                o.menu = Some(Page::named(&name).ok_or(format!(
                    "--menu is one of {}",
                    Page::ALL.map(Page::name).join(", ")
                ))?);
            }
            "--softness" => o.softness = value()?.parse().map_err(|_| "bad --softness")?,
            "--dynamic-softness" => {
                o.dynamic_softness = value()?.parse().map_err(|_| "bad --dynamic-softness")?
            }
            "--no-shadow-cache" => o.no_shadow_cache = true,
            "--no-dynamic-shadows" => o.no_dynamic_shadows = true,
            "--blur-scale" => o.blur_scale = Some(value()?.parse().map_err(|_| "bad --blur-scale")?),
            "--blur-half-rate" => o.blur_half_rate = true,
            "--flashlight-fade" => {
                o.flashlight_fade = value()?.parse().map_err(|_| "bad --flashlight-fade")?
            }
            "--level-lights" => o.level_lights = true,
            "--no-level-lights" => o.level_lights = false,
            "--show-samples" => o.show_samples = true,
            "--show-shadow-mesh" => o.show_shadow_mesh = true,
            "--dither-beam" => o.dither_beam = true,
            "--flat-ambient-bumps" => o.flat_ambient_bumps = true,
            "--probes" => o.probes = value()?.parse().map_err(|_| "bad --probes")?,
            "--smooth-probes" => o.smooth_probes = true,
            "--drawn-probes" => o.drawn_probes = true,
            "--probe-fade" => o.probe_fade = value()?.parse().map_err(|_| "bad --probe-fade")?,
            "--all-far-probes" => o.all_far_probes = true,
            "--probe-rate" => o.probe_rate = value()?.parse().map_err(|_| "bad --probe-rate")?,
            "--contact-shadows" => o.contact_shadows = value()?.parse().map_err(|_| "bad --contact-shadows")?,
            "--probe-size" => o.probe_size = value()?.parse().map_err(|_| "bad --probe-size")?,
            "--basic-ambient" => o.basic_ambient = true,
            "--smooth-edges" => o.smooth_edges = true,
            "--fly" => o.fly = true,
            "--no-sound" => o.no_sound = true,
            "--volume" => {
                o.volume = value()?.parse().ok().filter(|v| (0.0..=1.0).contains(v)).ok_or("--volume is 0 to 1")?;
            }
            "--min-step" => o.min_step = Some(value()?.parse().map_err(|_| "bad --min-step")?),
            "--light-spacing" => {
                o.light_spacing = Some(value()?.parse().map_err(|_| "bad --light-spacing")?)
            }
            "--steep-limit" => {
                let v = value()?;
                o.steep_limit = Some(if v == "off" {
                    f32::INFINITY
                } else {
                    v.parse().map_err(|_| "bad --steep-limit")?
                })
            }
            "--penumbra" => o.penumbra = value()?.parse().map_err(|_| "bad --penumbra")?,
            "--refine" => o.refine = Some(value()?.parse().map_err(|_| "bad --refine")?),
            "--penumbra-threshold" => {
                o.penumbra_threshold =
                    Some(value()?.parse().map_err(|_| "bad --penumbra-threshold")?)
            }
            "--step-threshold" => {
                o.step_threshold = Some(value()?.parse().map_err(|_| "bad --step-threshold")?)
            }
            "--time" => o.time = value()?.parse().map_err(|_| "bad --time")?,
            "--time-of-day" => {
                o.time_of_day = Some(value()?.parse::<f32>().map_err(|_| "bad --time-of-day")?.rem_euclid(1.0))
            }
            "--weather" => o.weather = Some(value()?.parse::<f32>().map_err(|_| "bad --weather")?.clamp(0.0, 1.0)),
            "--cycle" => {
                o.cycle = match value()?.as_str() {
                    "running" => CycleMode::Running,
                    "held" => CycleMode::Held,
                    "off" => CycleMode::Off,
                    _ => return Err("--cycle is running, held or off".into()),
                }
            }
            "--bench" => o.bench = value()?.parse().map_err(|_| "bad --bench")?,
            "--views" => o.views = Some(value()?),
            other => return Err(format!("unknown option {other}")),
        }
    }
    Ok(o)
}

/// Runtime settings toggled from the keyboard.
struct Settings {
    translucent_crates: bool,
    per_pixel_crates: bool,
    /// F0 of shiny surfaces, one of `REFLECTANCE`.
    reflectance: f32,
    /// Fade range of textured shiny surfaces' reflections, one of `FADE_RANGE`.
    fade_range: f32,
    /// Bump mapping and specular highlights, for materials that have them (their
    /// features).
    bump: Bump,
    specular: bool,
    /// Sky materials draw their `simple_sky` variant when flat.
    sky: SkyStyle,
    bloom: BloomMode,
    /// Materials draw their `water` variant (shiny floors are water).
    water: bool,
    /// Lighting is on (off, surfaces show their full color).
    lit: bool,
    /// Spot lights' penumbra (the angle over which their cone fades) as a multiple of the
    /// level's, around the middle of the fade.
    penumbra: f32,
    /// The player's flashlight is on.
    flashlight: bool,
    /// The level's own lights are on (the flashlight and ambient light aside).
    level_lights: bool,
    /// Lights cast shadows.
    shadows: bool,
    /// The level's directional lights (the sun) are on.
    sun: bool,
    /// How the level's day and night goes, and the weather asked for (an index into
    /// `WEATHERS`: the level's, or a cover).
    cycle: CycleMode,
    weather: usize,
    /// Every light's source size, as a multiple of its own (one of `SOFTNESS`).
    softness: f32,
    /// How far apart the ambient light probes are, in meters (one of
    /// `probes::PROBE_SPACINGS`; 0, none).
    probe_spacing: f32,
    /// How often the probes near the eye are drawn again, a second (one of
    /// `probes::PROBE_RATES`; 0, never).
    probe_rate: f32,
    /// Each face of a probe's cube map, in pixels each way (one of `probes::PROBE_SIZES`).
    probe_size: u32,
    /// How long a probe drawn again fades to its new light, in seconds (one of
    /// `probes::PROBE_FADES`).
    probe_fade: f32,
    /// Probes are relit from a buffer of what they see, filled once (see `probes::Seen`),
    /// rather than drawn again whole.
    probe_relight: bool,
    /// Far from the eye, only every other probe along each axis is drawn again, and those
    /// between are blended from them (see `probes::fill_between`).
    sparse_far_probes: bool,
    /// The same for shadows carved every frame (dynamic lights' and moving occluders'), at
    /// most `softness`: hard wherever that is.
    dynamic_softness: f32,
    /// How wide the flashlight's cone fades inside its edge, in degrees (one of
    /// `FLASHLIGHT_FADES`).
    flashlight_fade: f32,
    /// How the flashlight's cone is drawn.
    cone: Cone,
    /// Where the flashlight was left when it was locked in place (sector, position,
    /// direction); `None` while it is on the player's shoulder.
    flashlight_lock: Option<(u32, Vec3, Vec3)>,
    /// Mouse look smoothing, an index into `MOUSE_SMOOTHING`.
    smoothing: usize,
    /// The frame rate is capped, at `cap` frames a second.
    capped: bool,
    cap: u32,
    /// The cap it started with (`--fps`), among the menu's choices (see `fps_choices`).
    start_cap: u32,
    /// The debug HUD is showing; F3 toggles.
    hud: bool,
    /// The shadow pieces' outlines are drawn over the frame; F4 toggles.
    shadow_mesh: bool,
    /// The player flies (no gravity, kept clear of walls only) rather than walks.
    fly: bool,
    /// The loudness of everything, 0 to 1.
    volume: f32,
    /// The player's footsteps are played (off unless switched on: Esc > Sound).
    footsteps: bool,
}

/// The sounds the app itself plays (files in assets/sounds), where they could be loaded.
#[derive(Clone, Copy, Default)]
struct Sounds {
    /// A footstep, and landing from a jump or a fall.
    step: Option<SoundId>,
    land: Option<SoundId>,
    /// A hum that loops, for the Test sound setting.
    test: Option<SoundId>,
}

/// A mirror ball's baked surroundings.
#[derive(Clone, Copy)]
struct CubeMap {
    texture: TextureId,
    /// The ball's radius, for picking the cube map's level of detail.
    radius: f32,
}

/// Bump mapping, for materials with a `bump` feature (see `moose_raster::shaders::textured_lit`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bump {
    Off,
    /// From the material's normal map.
    Normal,
}

impl Bump {
    const ALL: [Bump; 2] = [Bump::Off, Bump::Normal];

    fn name(self) -> &'static str {
        match self {
            Bump::Off => "off",
            Bump::Normal => "normal",
        }
    }
}

/// How sky surfaces are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SkyStyle {
    /// Their vertex colors, unlit.
    Flat,
    /// The sky cube map (`SKY_FACES`) seen from the eye, with the sun in it: `SkyBox`.
    Box,
}

impl SkyStyle {
    const ALL: [SkyStyle; 2] = [SkyStyle::Box, SkyStyle::Flat];

    fn name(self) -> &'static str {
        match self {
            SkyStyle::Flat => "flat",
            SkyStyle::Box => "box",
        }
    }
}

/// What glows (see `moose_raster::post::Bloom`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BloomMode {
    Off,
    /// Light past white: the sun's.
    Sun,
    /// That, and any pixel's brightest channel past `BLOOM_THRESHOLD`.
    Bright,
}

impl BloomMode {
    const ALL: [BloomMode; 3] = [BloomMode::Off, BloomMode::Sun, BloomMode::Bright];

    fn name(self) -> &'static str {
        match self {
            BloomMode::Off => "off",
            BloomMode::Sun => "sun",
            BloomMode::Bright => "bright",
        }
    }
}



struct App {
    assets: Assets,
    world: World,
    /// The level's colliders and the player's body in them (see the Physics Spec), and
    /// where walking last left the camera: anywhere else, something else moved it, and the
    /// player is put there.
    physics: Physics,
    player: CharacterId,
    walked_to: Option<Vec3>,
    /// Physics has moved the level's bodies since they were last where the level has them
    /// (see `App::rest_bodies`).
    bodies_moved: bool,
    /// The sound engine (see the Sound Spec): silent until `run` opens a device.
    audio: Audio,
    sounds: Sounds,
    /// The Test sound setting's sound, while it is on.
    test_sound: Option<Playing>,
    /// For footsteps: how far the player has walked since the last one, how many there
    /// have been, and whether the player was on the ground a frame ago.
    stride: f32,
    steps: usize,
    was_grounded: bool,
    /// The level's lights and ambient light, for switching them back on (K).
    lights: (Vec<Light>, Vec3),
    camera: Camera,
    geometry: ViewGeometry,
    renderer: Renderer,
    /// The shaders materials can name, and the materials (`assets/materials`), checked
    /// and with their textures loaded.
    shaders: ShaderIds,
    materials: Materials,
    /// Sampler overrides (`filterN=`) of the level's bindings, and of each entity's.
    level_filters: Vec<[Option<u8>; MATERIAL_SLOTS]>,
    entity_filters: Vec<[Option<u8>; MATERIAL_SLOTS]>,
    /// The water's ripples, which the rippling textures (`@water:FILE`) follow.
    ripples: Ripples,
    /// Hotkeys: each key does what Enter does on its setting in the menu (see
    /// `App::bind`), kept in `bindings_path()`.
    bindings: Vec<(Key, Setting)>,
    /// A note shown at the bottom of the screen for a moment, and when it was made.
    toast: Option<(String, Instant)>,
    /// The bloom pass, and how long it took last frame (ms).
    bloom: Bloom,
    post_ms: f64,
    /// How long drawing ambient light probes again took last frame (ms; see
    /// `probes::Updates`).
    probe_ms: f64,
    /// Per entity, its cube map if it is a mirror ball.
    cube_maps: Vec<Option<CubeMap>>,
    /// Cube map textures no longer used (the level was rebuilt), to draw the next ones in.
    spare_cubes: Vec<TextureId>,
    /// What keeps the ambient light probes up to date, if there are probes.
    probe_updates: Option<probes::Updates>,
    /// The level editor (Tab), with the level's tables.
    editor: editor::Editor,
    /// The model files in assets/models, for the editor.
    models: Vec<String>,
    /// Files to reload when they change (the level, loaded models and textures), and when
    /// each was last changed as far as the app knows.
    watched: std::collections::HashMap<PathBuf, std::time::SystemTime>,
    settings: Settings,
    /// The levels in assets/levels (file names, sorted), and the one loaded.
    levels: Vec<String>,
    level: String,
    /// The material being made or changed on the Material page (Esc > Materials).
    material: Option<material_edit::Draft>,
    /// The material editor (the editor's material icon), while it's open.
    material_screen: Option<material_screen::MaterialScreen>,
    /// The level's day and night and its clouds, if its sun has them; and a weather asked for
    /// on the command line that isn't one of the menu's.
    day: Option<daynight::DayNight>,
    asked_weather: Option<f32>,
    /// Seconds since the start: for the water's ripples and moving lights.
    time: f32,
    /// The level's scripts (see the Scripting Spec), run each frame while playing.
    scripts: scripts::Scripts,
    /// The player pressed Use (`Setting::Use`'s key) this frame.
    using: bool,
    pixels: Vec<u32>,
    width: u32,
    height: u32,
    /// The size the app started at (`--size`): its shape is the Resolution setting's.
    start_size: (u32, u32),
}

impl App {
    fn new(options: &Options) -> Result<App, String> {
        App::open(options, None)
    }

    /// The app on `options.level`: its file in assets/levels, or `src` (a new level, not
    /// saved yet, to be saved there).
    fn open(options: &Options, src: Option<String>) -> Result<App, String> {
        let root: &str = options.assets.as_deref().unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
        let mut assets = Assets::new(root);
        assets.load_materials().map_err(|e| e.to_string())?;
        let level_path = Path::new(root).join("levels").join(&options.level);
        let level_src = match src {
            Some(src) => src,
            None => std::fs::read_to_string(&level_path).map_err(|e| format!("{}: {e}", level_path.display()))?,
        };
        let level = assets
            .parse_level(&options.level, &level_src)
            .map_err(|e| name_the_problem(&level_path, &level_src, &e.to_string()))?;
        let world = World::new(level, &assets);
        let viewport = Viewport {
            x: 0,
            y: 0,
            width: options.width,
            height: options.height,
        };
        let spawn = world
            .spawn_points
            .first()
            .ok_or("the level has no spawn point")?;
        let mut camera = Camera::at_spawn(spawn, viewport);
        camera.move_to(&world, camera.position + Vec3::Y * EYE_HEIGHT);
        let defaults = RasterConfig::default();
        let mut renderer = Renderer::new(RasterConfig {
            show_samples: options.show_samples,
            beam_dither: options.dither_beam,
            ambient_bumps: !options.flat_ambient_bumps,
            contact_strength: options.contact_shadows.clamp(0.0, 1.0),
            probe_blend: if options.smooth_probes {
                moose_assets::ProbeBlend::Smooth
            } else {
                moose_assets::ProbeBlend::Trilinear
            },
            smooth_edges: options.smooth_edges,
            blur_scale: options.blur_scale.unwrap_or(defaults.blur_scale),
            blur_half_rate: options.blur_half_rate,
            min_step: options.min_step.unwrap_or(defaults.min_step),
            light_spacing: options.light_spacing.unwrap_or(defaults.light_spacing),
            steep_limit: options.steep_limit.unwrap_or(defaults.steep_limit),
            step_threshold: options.step_threshold.unwrap_or(defaults.step_threshold),
            penumbra_threshold: options
                .penumbra_threshold
                .unwrap_or(defaults.penumbra_threshold),
            refine_threshold: options.refine.unwrap_or(defaults.refine_threshold),
            ..defaults
        });
        let shaders = ShaderIds::register(&mut renderer);
        let ripples = Ripples::new(1);
        let materials = Materials::compile(&mut assets, &ripples)?;
        // The inputs its materials read per vertex, from its vertices' meta values.
        materials.fill_vertex_inputs(&mut assets, &world);
        let materials_names = materials.names().to_vec();
        let textures = material_textures(&assets, &materials_names);
        let (level_filters, entity_filters) = binding_filters_of(&world)?;
        let cube_maps = vec![None; world.entities.len()];
        let doc = LevelDoc::parse(&level_path, &level_src).map_err(|e| e.to_string())?;
        let mut physics = Physics::new(&world, &assets);
        let player = physics.add_character(camera.position - Vec3::Y * EYE_HEIGHT, CharacterConfig::default());
        // (A sound that can't be loaded just isn't played.)
        let sounds = Sounds {
            step: assets.load_sound("step.wav").ok(),
            land: assets.load_sound("land.wav").ok(),
            test: assets.load_sound("test_hum.wav").ok(),
        };
        let mut app = App {
            assets,
            lights: (world.lights().to_vec(), world.ambient),
            world,
            physics,
            player,
            walked_to: None,
            bodies_moved: false,
            audio: Audio::silent(),
            sounds,
            test_sound: None,
            stride: 0.0,
            steps: 0,
            was_grounded: true,
            camera,
            geometry: {
                let mut g = ViewGeometry::new();
                g.config.max_reflections = options.bounces;
                g.config.cache_shadows = !options.no_shadow_cache;
                g.config.dynamic_shadows = !options.no_dynamic_shadows;
                g.config.basic_ambient = options.basic_ambient;
                g
            },
            renderer,
            shaders,
            materials,
            level_filters,
            entity_filters,
            ripples,
            bindings: load_bindings(),
            toast: None,
            bloom: Bloom::default(),
            post_ms: 0.0,
            probe_ms: 0.0,
            cube_maps,
            spare_cubes: Vec::new(),
            probe_updates: None,
            editor: {
                let mut editor = editor::Editor::new(doc, level_path);
                editor.materials = materials_names.clone();
                editor.material_textures = textures;
                editor.keys = editor_keys::Keys::load();
                editor
            },
            models: model_files(root),
            watched: std::collections::HashMap::new(),
            settings: Settings {
                translucent_crates: options.translucent_crates,
                per_pixel_crates: options.per_pixel_crates,
                reflectance: options.f0.clamp(0.0, 1.0),
                fade_range: options.fade.max(0.0),
                bump: options.bump,
                sky: options.sky,
                bloom: options.bloom,
                specular: options.specular,
                water: options.water,
                lit: !options.unlit,
                penumbra: options.penumbra.clamp(1.0 / 64.0, 64.0),
                flashlight: !options.no_flashlight,
                level_lights: true,
                shadows: !options.no_shadows,
                sun: !options.no_sun,
                softness: options.softness.max(0.0),
                probe_spacing: options.probes.max(0.0),
                probe_rate: options.probe_rate.max(0.0),
                probe_size: options.probe_size.clamp(1, 64),
                probe_fade: options.probe_fade.max(0.0),
                sparse_far_probes: !options.all_far_probes,
                probe_relight: !options.drawn_probes,
                dynamic_softness: options.dynamic_softness.max(0.0),
                flashlight_fade: options.flashlight_fade.clamp(0.0, FLASHLIGHT_OUTER),
                cone: options.cone,
                flashlight_lock: None,
                smoothing: 2,
                cycle: options.cycle,
                weather: options.weather.map_or(0, |w| {
                    // The nearest of the menu's, or the one asked for (made the menu's last).
                    WEATHERS.iter().position(|c| c.is_some_and(|c| (c - w).abs() < 1e-3)).unwrap_or(WEATHERS.len())
                }),
                capped: options.fps != 0,
                cap: if options.fps == 0 { MAX_FPS } else { options.fps },
                start_cap: if options.fps == 0 { MAX_FPS } else { options.fps },
                hud: options.hud,
                shadow_mesh: options.show_shadow_mesh,
                fly: options.fly,
                volume: options.volume,
                footsteps: false,
            },
            time: 0.0,
            scripts: scripts::Scripts::new(Path::new(root).join("scripts")),
            using: false,
            levels: level_files(root),
            level: options.level.clone(),
            material: None,
            material_screen: None,
            day: None,
            asked_weather: options.weather,
            pixels: vec![0; (options.width * options.height) as usize],
            width: options.width,
            height: options.height,
            start_size: (options.width, options.height),
        };
        app.editor.learn_animations(&app.world, &app.assets);
        // Mirror balls' cube maps see the level's lights only, not the flashlight where the
        // player happens to start.
        app.apply_lights(false);
        // The static lights' shadows on static surfaces, carved now rather than as each
        // surface is first seen.
        let started = Instant::now();
        let baked = app.geometry.bake_shadows(&app.world, &app.assets);
        println!(
            "baked {baked} static light shadows in {:.1} ms",
            started.elapsed().as_secs_f64() * 1000.0
        );
        app.bake_cube_maps()?;
        app.bake_probes()?;
        app.settings.level_lights = options.level_lights;
        app.day = app.day_of(options.time_of_day);
        app.show_clouds();
        app.place_scripts(false);
        Ok(app)
    }

    /// Draws the frame: the 3D view, or the editor's 2D view (a wireframe on a grid).
    /// Returns the view and raster times (none for a 2D view).
    fn frame(&mut self) -> Result<(f64, f64), String> {
        let (w, h) = (self.width as usize, self.height as usize);
        if self.editor.on
            && let Some(ortho) = self.editor.ortho(w, h)
        {
            let mut canvas = ui::Canvas {
                pixels: &mut self.pixels,
                width: w,
                height: h,
            };
            self.editor.draw_2d(&mut canvas, &ortho, &self.world, &self.assets);
            return Ok((0.0, 0.0));
        }
        self.render()
    }

    /// Rebuilds the level from the editor's tables: loads their text (which checks it),
    /// and redoes what depends on the level (its lights, baked shadows and cube maps).
    /// The camera stays where it is. On an error the level is left as it was.
    fn rebuild(&mut self) -> Result<(), String> {
        let text = self.editor.doc.to_text();
        let level = self
            .assets
            .parse_level(&self.level, &text)
            .map_err(|e| e.to_string())?;
        let mut world = World::new(level, &self.assets);
        // The inputs its materials read per vertex, from its vertices' meta values.
        self.materials.fill_vertex_inputs(&mut self.assets, &world);
        self.world.hand_over_copies(&mut world);
        world.animate(&mut self.assets, self.time);
        self.camera.sector = world
            .find_sector(self.camera.position)
            .or_else(|| world.spawn_points.first().map(|s| s.sector))
            .unwrap_or(0);
        self.world = world;
        // Its colliders, and the player put back in them where the camera is.
        self.physics = Physics::new(&self.world, &self.assets);
        self.player = self.physics.add_character(self.camera.position - Vec3::Y * EYE_HEIGHT, CharacterConfig::default());
        self.walked_to = None;
        self.bodies_moved = false;
        self.lights = (self.world.lights().to_vec(), self.world.ambient);
        // The day goes on from where it was, with the sun's options as they are now.
        let mut day = self.day_of(None);
        if let (Some(day), Some(old)) = (&mut day, &self.day) {
            day.carry_on(old);
        }
        self.day = day;
        self.show_clouds();
        (self.level_filters, self.entity_filters) = binding_filters_of(&self.world)?;
        self.spare_cubes
            .extend(self.cube_maps.drain(..).flatten().map(|c| c.texture));
        self.cube_maps = vec![None; self.world.entities.len()];
        // Baked as at load: with the level's lights, and no flashlight.
        let level_lights = self.settings.level_lights;
        self.settings.level_lights = true;
        self.apply_lights(false);
        self.geometry.clear_shadows();
        self.geometry.bake_shadows(&self.world, &self.assets);
        let baked = self.bake_cube_maps().and_then(|()| self.bake_probes());
        self.settings.level_lights = level_lights;
        self.editor.learn_animations(&self.world, &self.assets);
        // Its scripts start over, with the level's things as they are now.
        self.place_scripts(false);
        baked
    }

    /// An edit of the editor's selection (see `editor::Editor::change`): made in the
    /// tables and the level rebuilt, or undone with the reason if the level rejects it.
    fn edit(&mut self, field: editor::Field, dir: f32) {
        if field == editor::Field::EditModel {
            self.toggle_model();
            return;
        }
        if self.editor.model.is_some() {
            self.edit_model(field, dir);
            return;
        }
        if !field.is_edit() {
            self.editor.command(field, dir);
            return;
        }
        let before = self.editor.begin();
        let changed = self.editor.change(field, dir, &self.world, &self.models);
        self.settle(before, changed, field.moves_geometry());
    }

    /// After a change to the editor's tables (`changed`: what it did, or why it couldn't):
    /// rebuilds the level from them. A change the level loads is kept; one it won't is
    /// undone with the loader's reason, unless it only moved geometry (`keep`) or the
    /// tables didn't load before either: those are kept, the level drawn as it last loaded
    /// and the problem shown (and named, `surface 40`) for the artist to fix.
    fn settle(&mut self, before: editor::Snapshot, changed: Result<String, String>, keep: bool) {
        let what = match changed {
            Ok(what) => what,
            Err(why) => {
                self.editor.revert(before, &why);
                return;
            }
        };
        match self.rebuild() {
            Ok(()) => {
                self.editor.broken = None;
                self.editor.commit(before, &what);
            }
            Err(why) => {
                self.editor.find_problem(&why);
                if keep || self.editor.broken.is_some() {
                    eprintln!("editor error (kept, the level won't load): {why}");
                    self.editor.broken = Some(self.named_problem(&why));
                    self.editor.commit(before, &format!("{what} (the level won't load until it's fixed)"));
                } else {
                    self.editor.revert(before, &why);
                }
            }
        }
    }

    /// The loader's message `why`, with what it's about named (`face 40 of sector 3`) and
    /// without the file and line it starts with.
    fn named_problem(&self, why: &str) -> String {
        let reason = why.rsplit_once(": ").map_or(why, |(_, r)| r).to_string();
        match self.editor.problem_selection() {
            Some(editor::Selection::Surface(f)) => {
                format!("face {f} of sector {}: {reason}", self.editor.doc.surfaces[f].sector)
            }
            Some(s) => format!("{}: {reason}", editor_panel::describe(s)),
            None => reason,
        }
    }

    /// An edit made by `f` on the editor (with the world, to find sectors), as `edit`'s.
    fn edit_with(&mut self, f: impl FnOnce(&mut editor::Editor, &World) -> Result<String, String>) {
        let before = self.editor.begin();
        let changed = f(&mut self.editor, &self.world);
        self.settle(before, changed, false);
    }

    /// Cuts with the line drawn (`Editor::cutting`'s two points): the selected face, or the
    /// selected sectors the cut crosses.
    fn cut(&mut self) {
        let Some(points) = self.editor.cutting.clone().filter(|p| p.len() == 2) else {
            return;
        };
        if let Some(editor::Selection::Surface(_)) = self.editor.selection {
            self.editor.cutting = None;
            self.editor.face_cut = Some(editor::FaceCut { from: points[0], to: points[1], pressed: glam::Vec2::ZERO });
            self.edit(editor::Field::CutFace, 1.0);
        } else {
            self.edit(editor::Field::Cut, 1.0);
        }
    }

    /// Moves the selection being dragged by `delta` more, and the level with it (kept where
    /// it won't load, as a move: see `settle`; the drag is one undo, when it's let go).
    fn drag_to(&mut self, delta: Vec3) {
        if let Err(e) = self.editor.move_selection(delta, &self.world) {
            self.editor.warn(e);
            return;
        }
        match self.rebuild() {
            Ok(()) => self.editor.broken = None,
            Err(why) => {
                self.editor.find_problem(&why);
                self.editor.broken = Some(self.named_problem(&why));
            }
        }
    }

    /// What's in the box from `a` to `b` on screen, by mode: the corners that can be picked,
    /// the faces whose middles are in it, or the sectors whose middles or one of whose faces'
    /// middles are (in the 3D view, only what's drawn this frame: what's seen).
    fn boxed(&self, a: glam::Vec2, b: glam::Vec2, projection: &wire::Projection, two_d: bool) -> Vec<editor::Selection> {
        use editor::{Mode, Selection};
        let (lo, hi) = (a.min(b), a.max(b));
        let inside = |p: Vec3| projection.point(p).is_some_and(|s| s.cmpge(lo).all() && s.cmple(hi).all());
        let e = &self.editor;
        let seen: Vec<usize> = if two_d {
            (0..e.doc.surfaces.len()).collect()
        } else {
            let mut seen: Vec<usize> = self
                .geometry
                .polygons
                .iter()
                .filter(|p| p.mirror.is_none())
                .filter_map(|p| match e.selection_of(p.source) {
                    Some(Selection::Surface(i)) => Some(i),
                    _ => None,
                })
                .collect();
            seen.sort_unstable();
            seen.dedup();
            seen
        };
        match e.mode {
            Mode::Vertex => e
                .pickable_vertices()
                .into_iter()
                .filter(|&v| inside(e.doc.vertices[v]))
                .map(Selection::Vertex)
                .collect(),
            Mode::Face => seen
                .into_iter()
                .filter(|&f| inside(e.place_of(Selection::Surface(f))))
                .map(Selection::Surface)
                .collect(),
            // A sector whose middle, or one of whose seen faces' middles, is in it.
            Mode::Sector => {
                let mut sectors: Vec<usize> = seen
                    .iter()
                    .filter(|&&f| inside(e.place_of(Selection::Surface(f))))
                    .map(|&f| e.doc.surfaces[f].sector)
                    .collect();
                let mut all: Vec<usize> = seen.iter().map(|&f| e.doc.surfaces[f].sector).collect();
                all.sort_unstable();
                all.dedup();
                sectors.extend(all.into_iter().filter(|&s| inside(e.place_of(Selection::Sector(s)))));
                sectors.sort_unstable();
                sectors.dedup();
                sectors.into_iter().map(Selection::Sector).collect()
            }
        }
    }

    /// Selects `s` (in its mode) and brings the view to it: a 2D view centered on it, the
    /// 3D view backed off from it along where it looks (or, if that's outside the level,
    /// turned to it from where it is).
    fn go_to(&mut self, s: editor::Selection) {
        use editor::Selection;
        self.go_to_quietly(s);
        let e = &mut self.editor;
        e.menus.clear();
        let target = e.place_of(s);
        let size = match s {
            Selection::Sector(k) => {
                let (lo, hi) = e.sector_bounds(k);
                (hi - lo).length()
            }
            _ => 2.0,
        };
        e.say(editor_panel::describe(s));
        if e.view != editor::ViewMode::Perspective {
            e.ortho_center = target;
            return;
        }
        let back = target - self.camera.forward() * (size * 0.8).max(2.5);
        if let Some(sector) = self.world.find_sector(back) {
            (self.camera.position, self.camera.sector) = (back, sector);
        } else {
            let f = (target - self.camera.position).normalize_or_zero();
            self.camera.yaw = (-f.x).atan2(-f.z);
            self.camera.pitch = f.y.clamp(-1.0, 1.0).asin();
        }
    }

    /// Selects `s` in its mode, the view left where it is.
    fn go_to_quietly(&mut self, s: editor::Selection) {
        use editor::{Mode, Selection};
        let e = &mut self.editor;
        let mode = match s {
            Selection::Sector(_) => Mode::Sector,
            Selection::Surface(_) => Mode::Face,
            Selection::Vertex(_) => Mode::Vertex,
            _ => e.mode,
        };
        if let Selection::Vertex(v) = s {
            e.vertex_faces = (0..e.doc.surfaces.len()).filter(|&f| e.doc.surfaces[f].corners.iter().any(|c| c.0 == v)).collect();
        }
        e.set_mode(mode);
        (e.selection, e.multi) = (Some(s), Vec::new());
    }

    /// What typing `t` comes to when Enter is pressed on `text`.
    fn finish_typing(&mut self, t: editor_panel::Typing, text: &str) {
        use editor_panel::Typing;
        match t {
            Typing::Number(field) => self.type_value(field, text),
            Typing::Search => self.editor.search = text.to_string(),
            Typing::Find => match self.editor.find(text) {
                Ok(s) => self.go_to(s),
                Err(e) => self.editor.warn(e),
            },
            Typing::MetaKey(k) | Typing::MetaValue(k) => {
                let owner = meta_owner(&self.editor);
                let text = text.trim().to_string();
                let key = matches!(t, Typing::MetaKey(_));
                self.edit_with(move |e, _| {
                    if key {
                        e.set_meta(owner, Some(k), Some(&text), None)
                    } else {
                        e.set_meta(owner, Some(k), None, Some(&text))
                    }
                });
            }
        }
    }

    /// Opens the material editor, on the selected face's material if it has one.
    fn open_material_screen(&mut self) {
        let face_material = match self.editor.selection {
            Some(editor::Selection::Surface(f)) => {
                self.editor.doc.surfaces[f].options.iter().find_map(|o| o.strip_prefix("material=")).map(String::from)
            }
            _ => None,
        };
        if let Some(id) = face_material.and_then(|m| self.assets.materials().id(&m)) {
            self.material = Some(self.material_draft(id));
        }
        self.material_screen = Some(material_screen::MaterialScreen::default());
    }

    /// The library's materials, for the material editor: id, name and shader.
    fn material_list(&self) -> Vec<(u32, String, String)> {
        let library = self.assets.materials();
        (0..library.len() as u32).map(|i| (i, library.get(i).name.clone(), library.get(i).shader.clone())).collect()
    }

    /// The editor's panels, laid out for this frame.
    fn editor_layout(&self) -> editor_panel::Laid {
        self.editor.layout(&editor_panel::Ctx { models: &self.models, width: self.width as usize, height: self.height as usize })
    }

    /// Makes the previews the panel wants (the picked material's textures) that aren't made.
    fn make_thumbs(&mut self) {
        let mut wanted: Vec<String> = Vec::new();
        if let Some(screen) = &self.material_screen
            && let (Some(material_screen::Picker::Texture(_)), Some(pick)) = (screen.picker, &screen.pick)
        {
            wanted.push(pick.clone());
        }
        if let Some(k) = self.editor.material_pick.as_ref().and_then(|m| self.editor.materials.iter().position(|n| n == m)) {
            wanted.extend(self.editor.material_textures.get(k).cloned().unwrap_or_default());
        }
        for name in wanted {
            if self.editor.thumbs.contains_key(&name) {
                continue;
            }
            let thumb = thumb_of(&mut self.assets, &name);
            self.editor.thumbs.insert(name, thumb);
        }
    }

    /// Sets editor field `field` to the number typed, `text` (a unit after it, `m` or `°`,
    /// is let be), as an edit: undone in one step, refused if the level refuses it.
    fn type_value(&mut self, field: editor::Field, text: &str) {
        let number = text.trim().trim_end_matches(['m', '°']).trim();
        if number.is_empty() {
            self.editor.say("not set");
            return;
        }
        let Some(value) = number.parse::<f32>().ok().filter(|v| v.is_finite()) else {
            self.editor.warn(format!("'{number}' is not a number"));
            return;
        };
        // Not an edit: how far the next extrude goes.
        if field == editor::Field::ExtrudeBy {
            match self.editor.set_typed(field, value, &self.world) {
                Ok(said) => self.editor.say(said),
                Err(e) => self.editor.warn(e),
            }
            return;
        }
        let before = self.editor.begin();
        let changed = self.editor.set_typed(field, value, &self.world);
        self.settle(before, changed, field.moves_geometry());
    }

    /// Opens the mesh editor on the selected entity's model, or leaves it. Leaving with
    /// unsaved changes is refused once; the second time drops them (the model is read from
    /// its file again).
    fn toggle_model(&mut self) {
        if let Some(model) = &mut self.editor.model {
            if model.dirty() && !model.warned {
                model.warned = true;
                self.editor.say("the model has unsaved changes: Ctrl+S saves them, leaving again drops them");
                return;
            }
            let (file, dirty) = (model.file.clone(), model.dirty());
            self.editor.model = None;
            if dirty {
                let result = self
                    .assets
                    .reload_mesh(&file)
                    .map_err(|e| e.to_string())
                    .and_then(|_| self.rebuild());
                match result {
                    Ok(()) => self.editor.say(format!("dropped the changes to {file}")),
                    Err(e) => self.editor.warn(e),
                }
            }
            return;
        }
        let Some(editor::Selection::Entity(row)) = self.editor.selection else {
            self.editor.say("select an entity with a .mmdl model first");
            return;
        };
        let doc = &self.editor.doc;
        let Some(file) = doc.model_file(&doc.entities[row]).filter(|m| m.ends_with(".mmdl")).map(String::from) else {
            self.editor.say("the mesh editor edits .mmdl models (export one from Blender)");
            return;
        };
        let Some(entity) = self.editor.world_entity(row) else {
            return;
        };
        let path = self.assets.root().join("models").join(&file);
        let doc = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|src| ModelDoc::parse(&path, &src).map_err(|e| e.to_string()));
        match doc {
            Ok(doc) => {
                self.editor.model = Some(mesh_edit::ModelEdit::new(file.clone(), path, doc, entity));
                self.editor.say(format!("editing {file}"));
            }
            Err(e) => self.editor.warn(e),
        }
    }

    /// A mesh editor change: made in the model's tables, loaded (which checks them) and the
    /// level rebuilt with it; or undone, with the reason.
    fn edit_model(&mut self, field: editor::Field, dir: f32) {
        let Some(model) = &mut self.editor.model else {
            return;
        };
        if !field.is_edit() {
            model.command(field, dir);
            return;
        }
        let before = model.begin();
        let changed = model.change(field, dir);
        let (file, text) = (model.file.clone(), model.doc.to_text());
        let mut loaded = false;
        let result = changed.and_then(|what| {
            self.assets.set_model_text(&file, &text).map_err(|e| e.to_string())?;
            loaded = true;
            self.rebuild()?;
            Ok(what)
        });
        let model = self.editor.model.as_mut().unwrap();
        match result {
            Ok(what) => {
                model.commit(before);
                self.editor.say(what);
            }
            Err(why) => {
                let old = before.0.to_text();
                model.revert(before);
                if loaded {
                    // The model loaded, but the level refused it: back as it was.
                    let _ = self.assets.set_model_text(&file, &old);
                    let _ = self.rebuild();
                }
                self.editor.warn(why);
            }
        }
    }

    /// Writes the mesh editor's model to its file.
    fn save_model(&mut self) {
        let Some(model) = &mut self.editor.model else {
            return;
        };
        let path = model.path.clone();
        match std::fs::write(&path, model.doc.to_text()) {
            Ok(()) => {
                if let Ok(modified) = std::fs::metadata(&path).and_then(|m| m.modified()) {
                    self.watched.insert(path.clone(), modified);
                }
                model.mark_saved();
                self.editor.say(format!("saved {}", path.display()));
            }
            Err(e) => self.editor.warn(format!("cannot save {}: {e}", path.display())),
        }
    }

    /// Undoes (or redoes) the last edit (of the model, in the mesh editor).
    fn travel(&mut self, redo: bool) {
        if let Some(model) = &mut self.editor.model {
            if !model.travel(redo) {
                self.editor.say(if redo { "nothing to redo" } else { "nothing to undo" });
                return;
            }
            let (file, text) = (model.file.clone(), model.doc.to_text());
            let result = self
                .assets
                .set_model_text(&file, &text)
                .map_err(|e| e.to_string())
                .and_then(|()| self.rebuild());
            match result {
                Ok(()) => self.editor.say(if redo { "redone" } else { "undone" }),
                Err(e) => self.editor.warn(e),
            }
            return;
        }
        if !self.editor.travel(redo) {
            self.editor.say(if redo { "nothing to redo" } else { "nothing to undo" });
            return;
        }
        match self.rebuild() {
            Ok(()) => {
                self.editor.broken = None;
                self.editor.say(if redo { "redone" } else { "undone" });
            }
            Err(why) => {
                // Back (or on) to tables that don't load: kept, and said why.
                self.editor.find_problem(&why);
                self.editor.broken = Some(self.named_problem(&why));
                self.editor.say(if redo { "redone (the level won't load)" } else { "undone (the level won't load)" });
            }
        }
    }

    /// Reloads what changed on disk since the last look: the materials, models and
    /// textures (then rebuilds the level, as entities' shapes may have changed), and the
    /// level's own file unless the editor has changes of its own.
    fn hot_reload(&mut self) {
        self.reload_scripts();
        let root = self.assets.root().to_path_buf();
        let material_files: Vec<PathBuf> = std::fs::read_dir(root.join("materials"))
            .map(|entries| {
                entries
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| p.extension().is_some_and(|x| x == "mmat"))
                    .collect()
            })
            .unwrap_or_default();
        let mut materials_changed = false;
        for path in material_files {
            let Ok(modified) = std::fs::metadata(&path).and_then(|m| m.modified()) else {
                continue;
            };
            if self.watched.insert(path, modified).is_some_and(|before| before != modified) {
                materials_changed = true;
            }
        }
        if materials_changed {
            match self.reload_materials() {
                Ok(()) => self.editor.say("reloaded the materials"),
                Err(e) => self.editor.warn(e),
            }
        }
        for name in self.assets.loaded_sounds() {
            let path = root.join("sounds").join(&name);
            let Ok(modified) = std::fs::metadata(&path).and_then(|m| m.modified()) else {
                continue;
            };
            if self.watched.insert(path, modified).is_some_and(|before| before != modified) {
                match self.assets.reload_sound(&name) {
                    Ok(_) => self.editor.say(format!("reloaded {name}")),
                    Err(e) => self.editor.warn(e.to_string()),
                }
            }
        }
        let (models, textures) = self.assets.loaded_files();
        let files = models
            .iter()
            .map(|m| (root.join("models").join(m), Some((m.clone(), true))))
            .chain(textures.iter().map(|t| (root.join("textures").join(t), Some((t.clone(), false)))))
            .chain(std::iter::once((self.editor.path.clone(), None)));
        let mut changed = Vec::new();
        for (path, what) in files {
            let Ok(modified) = std::fs::metadata(&path).and_then(|m| m.modified()) else {
                continue;
            };
            match self.watched.insert(path.clone(), modified) {
                Some(before) if before != modified => changed.push((path, what)),
                _ => {}
            }
        }
        let mut rebuild = false;
        for (path, what) in changed {
            let result = match what {
                Some((name, true)) => self.assets.reload_mesh(&name).map(|_| rebuild = true),
                Some((name, false)) => self.assets.reload_texture(&name).map(|_| ()),
                None if self.editor.dirty() => {
                    self.editor.say("the level's file changed on disk; your edits here are kept");
                    continue;
                }
                None => match std::fs::read_to_string(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|src| LevelDoc::parse(&path, &src).map_err(|e| e.to_string()))
                {
                    Ok(doc) => {
                        self.editor.doc = doc;
                        self.editor.mark_saved();
                        self.editor.selection = None;
                        rebuild = true;
                        Ok(())
                    }
                    Err(e) => {
                        self.editor.warn(e);
                        continue;
                    }
                },
            };
            match result {
                Ok(()) => self.editor.say(format!("reloaded {}", path.display())),
                Err(e) => self.editor.warn(e.to_string()),
            }
        }
        if rebuild && let Err(e) = self.rebuild() {
            self.editor.warn(e);
        }
    }

    /// Reads the material files anew, and rebuilds the level with them; if they are refused
    /// (or the level is, with them), keeps the materials as they were.
    fn reload_materials(&mut self) -> Result<(), String> {
        let library = MaterialLibrary::load(&self.assets.root().join("materials")).map_err(|e| e.to_string())?;
        self.apply_materials(library)
    }

    /// Draws with `library` from now on, and rebuilds the level with it; if it is refused
    /// (or the level is, with it), keeps the materials as they were.
    fn apply_materials(&mut self, library: MaterialLibrary) -> Result<(), String> {
        let old = self.assets.materials().clone();
        self.assets.set_materials(library);
        let result = Materials::compile(&mut self.assets, &self.ripples).and_then(|materials| {
            let before = std::mem::replace(&mut self.materials, materials);
            self.rebuild().inspect_err(|_| self.materials = before)
        });
        match result {
            Ok(()) => {
                self.editor.materials = self.materials.names().to_vec();
                self.editor.material_textures = material_textures(&self.assets, &self.editor.materials);
                self.editor.thumbs.clear();
                Ok(())
            }
            Err(e) => {
                self.assets.set_materials(old);
                // The level as it was (it built with them before).
                let _ = self.rebuild();
                Err(e)
            }
        }
    }

    /// Saves the Material page's draft as its file, `NAME.mmat`: checked first with every
    /// other material (the files beside it), as they would be with it (an error leaves the
    /// files as they were), then drawn with from then on.
    fn save_material(&mut self) -> Result<String, String> {
        let draft = self.material.as_ref().ok_or("no material to save")?;
        let (def, comments, new) = (draft.cleaned(), draft.comments.clone(), draft.new);
        moose_assets::check_material_name(&def.name)?;
        if new && def.file.exists() {
            return Err(format!("there is already a material '{}' ({})", def.name, def.file.display()));
        }
        let text = def.to_text(&comments);
        let mut library = MaterialLibrary::default();
        let dir = def.file.parent().unwrap_or(Path::new("."));
        for file in material_files_in(dir).into_iter().filter(|f| *f != def.file) {
            let src = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            library.add_file(&file, &src).map_err(|e| e.to_string())?;
        }
        library.add_file(&def.file, &text).map_err(|e| e.to_string())?;
        self.apply_materials(library)?;
        std::fs::write(&def.file, &text).map_err(|e| format!("{}: {e}", def.file.display()))?;
        // Not a change to reload.
        if let Ok(modified) = std::fs::metadata(&def.file).and_then(|m| m.modified()) {
            self.watched.insert(def.file.clone(), modified);
        }
        // The draft as the file now has it.
        let library = self.assets.materials();
        let saved = library.get(library.id(&def.name).ok_or("the material went missing")?);
        let said = format!("saved {}.mmat", saved.name);
        self.material = Some(material_edit::Draft::of(saved, comments));
        Ok(said)
    }

    /// A draft of material `id`, for the Material page, with its file's top comments.
    fn material_draft(&self, id: u32) -> material_edit::Draft {
        let def = self.assets.materials().get(id);
        let comments = std::fs::read_to_string(&def.file).map(|src| moose_assets::material_comments(&src)).unwrap_or_default();
        material_edit::Draft::of(def, comments)
    }

    /// The meta keys and light names the level has, for the Material page's hints.
    fn known(&self) -> material_edit::Known {
        let keys = &self.world.meta_keys;
        material_edit::Known {
            keys: (0..keys.len() as u16).map(|k| keys.name(k).to_string()).collect(),
            lights: self.world.light_names.iter().flatten().cloned().collect(),
        }
    }

    /// Writes the editor's tables to the level's file, and says how it went.
    fn save_level(&mut self) -> String {
        let path = self.editor.path.clone();
        let said = match std::fs::write(&path, self.editor.doc.to_text()) {
            Ok(()) => {
                // Not a change to reload.
                if let Ok(modified) = std::fs::metadata(&path).and_then(|m| m.modified()) {
                    self.watched.insert(path.clone(), modified);
                }
                self.editor.mark_saved();
                // A new level is in the list now.
                self.levels = level_files(&self.assets.root().to_string_lossy());
                format!("saved {}", path.display())
            }
            Err(e) => format!("cannot save {}: {e}", path.display()),
        };
        self.editor.say(said.clone());
        said
    }

    /// Moves the animated models and the water to `time` seconds, redrawing the water's
    /// textures if the ripples moved.
    fn set_time(&mut self, time: f32) {
        self.time = time;
        self.world.animate(&mut self.assets, time);
        // The rippling textures (`@water:FILE`, `@water_heights`), redrawn as the ripples move.
        let waters = &self.materials.waters;
        if (!waters.is_empty() || self.materials.heights.is_some()) && self.ripples.advance_to(time as f64) {
            for &(water, base) in waters {
                let rippled = self.ripples.texture("water", self.assets.texture(base).base());
                *self.assets.texture_mut(water) = rippled;
            }
            if let Some(heights) = self.materials.heights {
                *self.assets.texture_mut(heights) = self.ripples.heights("water heights");
            }
        }
        // The day and the clouds.
        let (running, weather) = (self.settings.cycle == CycleMode::Running, self.weather_now());
        if let Some(day) = &mut self.day
            && day.advance(time, running, weather)
        {
            self.show_clouds();
        }
    }

    /// The level's day and night and clouds, if its sun has them (`time_of_day`: when the
    /// day starts, over the level's).
    fn day_of(&self, time_of_day: Option<f32>) -> Option<daynight::DayNight> {
        let d = self.world.directional.first().filter(|d| d.sky.cycle > 0.0 || d.sky.clouds.is_some())?;
        let mut sky = d.sky;
        if let Some(t) = time_of_day {
            sky.time = t;
        }
        Some(daynight::DayNight::new(d.direction, d.color, d.angle, sky, self.lights.1, self.time))
    }

    /// Puts the clouds' field into their texture (`@clouds`), if there are both.
    fn show_clouds(&mut self) {
        if let (Some(id), Some(clouds)) = (self.materials.clouds, self.day.as_ref().and_then(|d| d.clouds.as_ref())) {
            *self.assets.texture_mut(id) = clouds.texture("clouds");
        }
    }

    /// The weather asked for: the menu's, the command line's, or none (the level's).
    fn weather_now(&self) -> Option<f32> {
        match WEATHERS.get(self.settings.weather) {
            Some(w) => *w,
            None => self.asked_weather,
        }
    }

    /// What the day and clouds come to now, if the level has them.
    fn day_now(&self) -> Option<daynight::Now> {
        self.day.as_ref().map(|d| d.now(self.time, self.settings.cycle == CycleMode::Off))
    }

    /// Starts baking the ambient light probes again (see `bake_probes`).
    fn rebake_probes(&mut self) {
        if let Err(e) = self.bake_probes() {
            self.toast = Some((e, Instant::now()));
        }
    }

    /// Bakes a cube map for each mirror ball: the level rendered six times from the ball's
    /// center, a 90 degree square view down each axis. The ball itself is not in them: from
    /// inside, all of its faces face away.
    fn bake_cube_maps(&mut self) -> Result<(), String> {
        for i in 0..self.world.entities.len() {
            let e = &self.world.entities[i];
            // Those drawn with their own cube map (`@cube`).
            if !e.binding.as_ref().is_some_and(|b| self.materials.uses_entity_cube(b.material)) {
                continue;
            }
            let (name, position, sector) = (e.name.clone(), e.position, e.sector);
            let radius = (e.bounds.max.x - e.bounds.min.x) / 2.0;
            let t0 = Instant::now();
            let mut faces: [Vec<u32>; 6] = Default::default();
            for (face, pixels) in faces.iter_mut().enumerate() {
                let camera = Camera::cube_face(position, sector, face, CUBE_SIZE);
                *pixels = vec![0; (CUBE_SIZE * CUBE_SIZE) as usize];
                self.draw(&camera, pixels, CUBE_SIZE, CUBE_SIZE)?;
            }
            let texture = Texture::cube(&name, CUBE_SIZE, faces)?;
            let texture = match self.spare_cubes.pop() {
                Some(id) => {
                    *self.assets.texture_mut(id) = texture;
                    id
                }
                None => self.assets.add_texture(texture),
            };
            self.cube_maps[i] = Some(CubeMap { texture, radius });
            println!(
                "baked a {CUBE_SIZE}x{CUBE_SIZE} cube map for {name} in {:.1} ms",
                t0.elapsed().as_secs_f64() * 1000.0
            );
        }
        Ok(())
    }

    /// Gives the world the level's lights and, if `flashlight` and it is on, the player's
    /// flashlight; or no lights (K). Spot lights' penumbra is scaled by the setting: their
    /// fade keeps its middle angle and spans `penumbra` times their own angle, within 0 to
    /// 180 degrees.
    fn apply_lights(&mut self, flashlight: bool) {
        if !self.settings.lit {
            self.world.set_lights(Vec::new(), Vec3::ONE);
            return;
        }
        let k = self.settings.penumbra;
        let scaled = |l: Light| {
            if l.is_point() {
                return l;
            }
            let (inner, outer) = (
                l.cos_inner.clamp(-1.0, 1.0).acos().to_degrees(),
                l.cos_outer.clamp(-1.0, 1.0).acos().to_degrees(),
            );
            let (middle, half) = ((inner + outer) / 2.0, (outer - inner) / 2.0 * k);
            let cos = |degrees: f32| degrees.clamp(0.0, 180.0).to_radians().cos();
            Light {
                cos_inner: cos(middle - half),
                cos_outer: cos(middle + half),
                ..l
            }
        };
        // The level's lights (N) and its directional lights (I), their sources' sizes
        // scaled by the softness setting.
        // Those that cast shadows have fixed shadow slots after the flashlight's (their
        // place in the level plus 1), so their cached shadows stay theirs whatever is on.
        let s = &self.settings;
        // Shadows carved every frame: their own softness, at most the one for all (the
        // view scales the lights' sizes below by this).
        self.geometry.config.dynamic_softness =
            if s.softness > 0.0 { s.dynamic_softness.min(s.softness) / s.softness } else { 0.0 };
        // The day: where the sun is, how it lights, the ambient light.
        let day = self.day_now();
        let moving = self.day.as_ref().is_some_and(|d| (d.cycles() && s.cycle == CycleMode::Running) || d.clouds.is_some());
        let mut lights: Vec<Light> = Vec::new();
        for (i, &l) in self.lights.0.iter().enumerate() {
            let mut l = scaled(l);
            // A moving light where it is now, in the sector it is in.
            if l.motion.is_some() {
                l.position = l.at_time(self.time);
                l.sector = self.world.find_sector(l.position).unwrap_or(l.sector);
            }
            if l.directional {
                if !s.sun {
                    continue;
                }
                if let Some(now) = &day {
                    // Down: no sunlight, no shadows.
                    if now.sun.max_element() < 1e-3 {
                        continue;
                    }
                    let sun = Light::directional(-now.toward, now.sun, now.angle);
                    (l.direction, l.position, l.color, l.radius) = (sun.direction, sun.position, sun.color, sun.radius);
                    // Carved every frame while it moves (or its size does, with the clouds),
                    // rather than cached and thrown away each frame.
                    if moving {
                        l.is_static = false;
                    }
                }
                // Its radius is the sine of its angular radius: the angle is scaled, up to
                // 22.5 degrees (45 across).
                let angle = l.radius.clamp(0.0, 1.0).asin() * s.softness;
                l.radius = angle.min(std::f32::consts::FRAC_PI_8).sin();
            } else if !s.level_lights {
                continue;
            } else {
                l.radius *= s.softness;
            }
            if s.shadows && l.shadows && i + 1 < MAX_SHADOW_SLOTS as usize {
                l.shadow = Some(i as u8 + 1);
            }
            lights.push(l);
        }
        if flashlight && self.settings.flashlight {
            let mut light = scaled(self.flashlight());
            // Shadow slot 0: the view carves its shadows into polygons.
            light.shadow = self.settings.shadows.then_some(0);
            light.radius = FLASHLIGHT_RADIUS * self.settings.softness;
            light.beam = self.settings.cone == Cone::Beam;
            light.coarse = self.settings.cone == Cone::Soft;
            light.id = moose_assets::FLASHLIGHT_ID;
            lights.push(light);
        }
        self.world.set_lights(lights, day.map_or(self.lights.1, |now| now.ambient));
    }

    /// The player's flashlight: where it was locked, or on their shoulder.
    fn flashlight(&self) -> Light {
        let (sector, position, direction) = self.settings.flashlight_lock.unwrap_or_else(|| self.mount());
        Light::spot(
            sector,
            position,
            FLASHLIGHT_COLOR,
            FLASHLIGHT_RANGE,
            direction,
            FLASHLIGHT_OUTER - self.flashlight_fade(),
            FLASHLIGHT_OUTER,
        )
    }

    /// How the flashlight's cone is drawn, as `--cone` names it.
    fn cone_name(&self) -> &'static str {
        match self.settings.cone {
            Cone::Beam => "beam",
            Cone::Sampled => "sampled",
            Cone::Soft => "soft",
        }
    }

    /// How wide the flashlight's cone fades, in degrees: all of it for a soft cone.
    fn flashlight_fade(&self) -> f32 {
        match self.settings.cone {
            Cone::Soft => FLASHLIGHT_OUTER,
            _ => self.settings.flashlight_fade,
        }
    }

    /// Puts the camera at `[x, y, z, yaw, pitch]` (degrees); `option` names it in errors.
    fn place_camera(&mut self, [x, y, z, yaw, pitch, roll]: [f32; 6], option: &str) -> Result<(), String> {
        self.camera.position = Vec3::new(x, y, z);
        self.camera.sector = self
            .world
            .find_sector(self.camera.position)
            .ok_or(format!("{option} is outside the level"))?;
        (self.camera.yaw, self.camera.pitch, self.camera.roll) =
            (yaw.to_radians(), pitch.to_radians(), roll.to_radians());
        Ok(())
    }

    /// A menu page's rows: each item's label and, for a setting, its value now.
    fn rows(&self, page: Page) -> Vec<ui::Row> {
        self.items(page)
            .iter()
            .map(|&item| match item {
                Item::NewLevel => ui::Row { label: "New level".into(), value: Some("10x5x10 m room".into()) },
                Item::SaveLevel => {
                    let file = self.editor.path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                    let state = if !self.editor.path.exists() {
                        "new, not saved"
                    } else if self.editor.dirty() {
                        "unsaved changes"
                    } else {
                        "saved"
                    };
                    ui::Row { label: format!("Save level ({file})"), value: Some(state.into()) }
                }
                Item::NewMaterial => ui::Row { label: "New material".into(), value: None },
                Item::EditMaterial(i) => {
                    let def = self.assets.materials().get(i as u32);
                    ui::Row { label: def.name.clone(), value: Some(def.shader.clone()) }
                }
                Item::MaterialRow(row) => match &self.material {
                    Some(draft) => ui::Row { label: draft.label(row), value: draft.value(row, &self.known()) },
                    None => ui::Row { label: String::new(), value: None },
                },
                Item::Load(i) => {
                    let name = &self.levels[i as usize];
                    ui::Row {
                        label: name.trim_end_matches(".mmp").to_string(),
                        value: (*name == self.level).then(|| "loaded".to_string()),
                    }
                }
                _ => ui::Row {
                    label: item.label().to_string(),
                    value: match item {
                        Item::Set(s) => Some(match self.binding(s) {
                            Some(key) => format!("{}  [{}]", self.value(s), key.name()),
                            None => self.value(s),
                        }),
                        _ => None,
                    },
                },
            })
            .collect()
    }

    /// A menu page's items: the page's own, or for the level list, one per level file.
    fn items(&self, page: Page) -> Vec<Item> {
        match page {
            Page::Levels => [Item::NewLevel, Item::SaveLevel]
                .into_iter()
                .chain((0..self.levels.len() as u16).map(Item::Load))
                .collect(),
            Page::Materials => std::iter::once(Item::NewMaterial)
                .chain((0..self.assets.materials().len() as u16).map(Item::EditMaterial))
                .collect(),
            Page::Material => self
                .material
                .as_ref()
                .map_or(Vec::new(), |d| d.rows().into_iter().map(Item::MaterialRow).collect()),
            _ => page.items().to_vec(),
        }
    }

    /// The resolutions the menu steps through: [`HEIGHTS`] in the shape the app started
    /// with (widths rounded to even), and the size it started at, smallest first.
    fn resolutions(&self) -> Vec<(u32, u32)> {
        let (w, h) = self.start_size;
        let mut sizes: Vec<(u32, u32)> = HEIGHTS
            .iter()
            .map(|&y| (((w as f32 * y as f32 / h as f32) / 2.0).round() as u32 * 2, y))
            .chain([(w, h)])
            .collect();
        sizes.sort_by_key(|&(w, h)| (h, w));
        sizes.dedup_by_key(|&mut (_, h)| h);
        sizes
    }

    /// Renders at `width` x `height` from the next frame (the window keeps its size).
    fn set_size(&mut self, width: u32, height: u32) {
        (self.width, self.height) = (width, height);
        self.pixels = vec![0; (width * height) as usize];
        self.camera.viewport = Viewport { x: 0, y: 0, width, height };
    }

    /// A setting's value, as the menu shows it.
    fn value(&self, setting: Setting) -> String {
        let (s, cfg) = (&self.settings, &self.renderer.config);
        let on = |b: bool| if b { "on" } else { "off" }.to_string();
        let fraction = |t: f32| if t > 0.0 { format!("1/{}", (1.0 / t).round()) } else { "off".into() };
        let softness = |k: f32| if k > 0.0 { format!("x{k}") } else { "hard".into() };
        match setting {
            Setting::Lit => on(s.lit),
            Setting::LevelLights => {
                let n = self.lights.0.iter().filter(|l| !l.directional).count();
                format!("{} ({n})", on(s.level_lights))
            }
            Setting::Sun => match self.lights.0.iter().any(|l| l.directional) {
                true => on(s.sun),
                false => "none here".into(),
            },
            Setting::DayNight => match &self.day {
                Some(day) if day.cycles() => {
                    let mode = match s.cycle {
                        CycleMode::Running => "running",
                        CycleMode::Held => "held",
                        CycleMode::Off => "off",
                    };
                    format!("{mode} ({})", daynight::clock(day.time_of_day(self.time)))
                }
                _ => "none here".into(),
            },
            Setting::Weather => match (&self.day, self.weather_now()) {
                (Some(day), _) if day.clouds.is_none() => "no clouds here".into(),
                (None, _) => "no clouds here".into(),
                (Some(_), None) => "the level's".into(),
                (Some(_), Some(w)) => match w {
                    w if w <= 0.01 => "clear".into(),
                    w if (w - 0.35).abs() < 0.01 => "fair".into(),
                    w if (w - 0.65).abs() < 0.01 => "cloudy".into(),
                    w if w >= 0.99 => "overcast".into(),
                    w => format!("{w:.2}"),
                },
            },
            Setting::Softness => softness(s.softness),
            Setting::DynamicSoftness => softness(s.dynamic_softness),
            Setting::SpotPenumbra => format!("x{:.2}", s.penumbra),
            Setting::Shadows => on(s.shadows),
            Setting::DynamicShadows => on(self.geometry.config.dynamic_shadows),
            Setting::Flashlight => on(s.flashlight),
            Setting::FlashlightMount => {
                if s.flashlight_lock.is_some() { "locked here" } else { "shoulder" }.into()
            }
            Setting::FlashlightFade => match (s.cone, s.flashlight_fade) {
                (Cone::Soft, _) => format!("{FLASHLIGHT_OUTER}° (soft)"),
                (_, 0.0) => "hard".into(),
                (_, fade) => format!("{fade}°"),
            },
            Setting::FlashlightDither => on(cfg.beam_dither),
            Setting::AmbientBumps => if cfg.ambient_bumps { "directional" } else { "flat" }.into(),
            Setting::AmbientProbes => match s.probe_spacing {
                0.0 => "off".into(),
                m => format!("{m} m apart"),
            },
            Setting::AmbientLight => if self.geometry.config.basic_ambient { "basic" } else { "full" }.into(),
            Setting::ProbeSize => format!("{0}x{0} a face", s.probe_size),
            Setting::DistantProbes => if s.sparse_far_probes { "every other" } else { "all" }.into(),
            Setting::ProbeDrawing => if s.probe_relight { "relit" } else { "drawn whole" }.into(),

            Setting::ProbeFade => match s.probe_fade {
                0.0 => "at once".into(),
                f => format!("{f} s"),
            },
            Setting::ContactShadows => match cfg.contact_strength {
                0.0 => "off".into(),
                k => format!("{:.0}%", k * 100.0),
            },
            Setting::ProbeRate => match s.probe_rate {
                0.0 => "never".into(),
                r => format!("{r} a second near"),
            },
            Setting::ProbeBlend => match cfg.probe_blend {
                moose_assets::ProbeBlend::Trilinear => "8 probes",
                moose_assets::ProbeBlend::Smooth => "27 probes, smooth",
            }
            .into(),
            Setting::FlashlightBeam => self.cone_name().into(),
            Setting::Bump => s.bump.name().into(),
            Setting::Sky => s.sky.name().into(),
            Setting::Bloom => s.bloom.name().into(),
            Setting::Specular => on(s.specular),
            Setting::Water => on(s.water),
            Setting::Bounces => self.geometry.config.max_reflections.to_string(),
            Setting::Reflectance => s.reflectance.to_string(),
            Setting::Fade => if s.fade_range > 0.0 { format!("{} m", s.fade_range) } else { "off".into() },
            Setting::TranslucentCrates => on(s.translucent_crates),
            Setting::PerPixelCrates => on(s.per_pixel_crates),
            Setting::FrameCap => if s.capped { format!("{} fps", s.cap) } else { "off".into() },
            Setting::Resolution => format!("{}x{}", self.width, self.height),
            Setting::Overlay => on(cfg.show_samples),
            Setting::SmoothEdges => on(cfg.smooth_edges),
            Setting::ShadowMesh => on(s.shadow_mesh),
            Setting::MinStep => format!("{} px", cfg.min_step),
            Setting::LightSpacing => format!("{} px", cfg.light_spacing),
            Setting::SteepLimit => {
                if cfg.steep_limit.is_finite() { cfg.steep_limit.to_string() } else { "off".into() }
            }
            Setting::StepThreshold => fraction(cfg.step_threshold),
            Setting::PenumbraThreshold => fraction(cfg.penumbra_threshold),
            Setting::MouseSmoothing => match MOUSE_SMOOTHING[s.smoothing] {
                0.0 => "off".into(),
                w => format!("{} ms", (w * 1000.0).round()),
            },
            Setting::Hud => on(s.hud),
            Setting::Fly => on(s.fly),
            Setting::Use => match self.bindings.iter().find(|(_, s)| *s == Setting::Use) {
                Some((key, _)) => key.name().to_string(),
                None => "no key".into(),
            },
            Setting::Volume => match s.volume {
                0.0 => "off".into(),
                v => format!("{:.0}%", v * 100.0),
            },
            Setting::Footsteps => on(s.footsteps),
            Setting::TestSound => match (self.sounds.test, self.test_sound) {
                (None, _) => "no assets/sounds/test_hum.wav".into(),
                (_, playing) => on(playing.is_some()),
            },
        }
    }

    /// Changes a setting one step (`dir` +1 or -1; on/off settings just toggle).
    fn change(&mut self, setting: Setting, dir: i32) {
        let (s, cfg) = (&mut self.settings, &mut self.renderer.config);
        let wrap = |i: usize, n: usize| (i as i32 + dir).rem_euclid(n as i32) as usize;
        match setting {
            Setting::Lit => s.lit = !s.lit,
            Setting::LevelLights => s.level_lights = !s.level_lights,
            Setting::Sun => s.sun = !s.sun,
            Setting::DayNight => {
                s.cycle = match (s.cycle, dir > 0) {
                    (CycleMode::Running, true) | (CycleMode::Off, false) => CycleMode::Held,
                    (CycleMode::Held, true) | (CycleMode::Running, false) => CycleMode::Off,
                    _ => CycleMode::Running,
                }
            }
            Setting::Weather => {
                // The level's, then clear to overcast (and one asked for on the command line,
                // while it's chosen).
                let n = WEATHERS.len();
                s.weather = wrap(s.weather.min(n - 1), n);
            }
            Setting::Softness => s.softness = cycle(&SOFTNESS, s.softness, dir),
            Setting::DynamicSoftness => s.dynamic_softness = cycle(&SOFTNESS, s.dynamic_softness, dir),
            Setting::SpotPenumbra => {
                s.penumbra = if dir > 0 {
                    (s.penumbra * PENUMBRA_STEP).min(64.0)
                } else {
                    (s.penumbra / PENUMBRA_STEP).max(1.0 / 64.0)
                }
            }
            Setting::Shadows => s.shadows = !s.shadows,
            Setting::DynamicShadows => {
                let d = &mut self.geometry.config.dynamic_shadows;
                *d = !*d;
            }
            Setting::Flashlight => s.flashlight = !s.flashlight,
            Setting::FlashlightMount => {
                let mount = self.mount();
                let s = &mut self.settings;
                s.flashlight_lock = match s.flashlight_lock {
                    Some(_) => None,
                    None => Some(mount),
                };
            }
            Setting::FlashlightFade => {
                s.flashlight_fade = cycle(&FLASHLIGHT_FADES, s.flashlight_fade, dir)
            }
            Setting::FlashlightBeam => {
                const CONES: [Cone; 3] = [Cone::Beam, Cone::Sampled, Cone::Soft];
                let i = CONES.iter().position(|&c| c == s.cone).unwrap_or(0);
                s.cone = CONES[wrap(i, CONES.len())];
            }
            Setting::FlashlightDither => cfg.beam_dither = !cfg.beam_dither,
            Setting::AmbientBumps => cfg.ambient_bumps = !cfg.ambient_bumps,
            Setting::AmbientProbes => {
                s.probe_spacing = cycle(&probes::PROBE_SPACINGS, s.probe_spacing, dir);
                self.rebake_probes();
            }
            Setting::ProbeRate => s.probe_rate = cycle(&probes::PROBE_RATES, s.probe_rate, dir),
            Setting::ContactShadows => cfg.contact_strength = cycle(&CONTACT_STRENGTHS, cfg.contact_strength, dir),
            Setting::AmbientLight => {
                let basic = &mut self.geometry.config.basic_ambient;
                *basic = !*basic;
            }
            Setting::ProbeFade => s.probe_fade = cycle(&probes::PROBE_FADES, s.probe_fade, dir),
            Setting::DistantProbes => s.sparse_far_probes = !s.sparse_far_probes,
            Setting::ProbeDrawing => {
                s.probe_relight = !s.probe_relight;
                self.rebake_probes();
            }

            Setting::ProbeSize => {
                s.probe_size = cycle(&probes::PROBE_SIZES, s.probe_size as f32, dir) as u32;
                self.rebake_probes();
            }
            Setting::ProbeBlend => {
                const BLENDS: [moose_assets::ProbeBlend; 2] = [
                    moose_assets::ProbeBlend::Trilinear,
                    moose_assets::ProbeBlend::Smooth,
                ];
                let i = BLENDS.iter().position(|&b| b == cfg.probe_blend).unwrap_or(0);
                cfg.probe_blend = BLENDS[wrap(i, BLENDS.len())];
            }
            Setting::Sky => {
                let i = SkyStyle::ALL.iter().position(|&v| v == s.sky).unwrap_or(0);
                s.sky = SkyStyle::ALL[wrap(i, SkyStyle::ALL.len())];
            }
            Setting::Bloom => {
                let i = BloomMode::ALL.iter().position(|&v| v == s.bloom).unwrap_or(0);
                s.bloom = BloomMode::ALL[wrap(i, BloomMode::ALL.len())];
            }
            Setting::Bump => {
                let i = Bump::ALL.iter().position(|&b| b == s.bump).unwrap_or(0);
                s.bump = Bump::ALL[wrap(i, Bump::ALL.len())];
            }
            Setting::Specular => s.specular = !s.specular,
            Setting::Water => s.water = !s.water,
            Setting::Bounces => {
                let b = &mut self.geometry.config.max_reflections;
                *b = wrap(*b as usize, 5) as u8;
            }
            Setting::Reflectance => s.reflectance = cycle(&REFLECTANCE, s.reflectance, dir),
            Setting::Fade => s.fade_range = cycle(&FADE_RANGE, s.fade_range, dir),
            Setting::TranslucentCrates => s.translucent_crates = !s.translucent_crates,
            Setting::PerPixelCrates => s.per_pixel_crates = !s.per_pixel_crates,
            Setting::FrameCap => {
                // Off, then each choice up.
                let choices: Vec<u32> = std::iter::once(0).chain(fps_choices(s.start_cap)).collect();
                let now = if s.capped { choices.iter().position(|&c| c == s.cap).unwrap_or(0) } else { 0 };
                let next = choices[wrap(now, choices.len())];
                s.capped = next != 0;
                if next != 0 {
                    s.cap = next;
                }
            }
            Setting::Resolution => {
                let sizes = self.resolutions();
                let i = sizes.iter().position(|&wh| wh == (self.width, self.height)).unwrap_or(0);
                let (w, h) = sizes[wrap(i, sizes.len())];
                self.set_size(w, h);
            }
            Setting::Overlay => cfg.show_samples = !cfg.show_samples,
            Setting::SmoothEdges => cfg.smooth_edges = !cfg.smooth_edges,
            Setting::ShadowMesh => s.shadow_mesh = !s.shadow_mesh,
            Setting::MinStep => {
                cfg.min_step = cycle(&PIXEL_STEPS, cfg.min_step as f32, dir) as u32;
            }
            Setting::LightSpacing => {
                cfg.light_spacing = cycle(&PIXEL_STEPS, cfg.light_spacing as f32, dir) as u32;
            }
            Setting::SteepLimit => cfg.steep_limit = cycle(&STEEP_LIMITS, cfg.steep_limit, dir),
            Setting::StepThreshold => {
                cfg.step_threshold = cycle(&STEP_THRESHOLDS, cfg.step_threshold, dir);
            }
            Setting::PenumbraThreshold => {
                cfg.penumbra_threshold = cycle(&PENUMBRA_THRESHOLDS, cfg.penumbra_threshold, -dir);
            }
            Setting::MouseSmoothing => s.smoothing = wrap(s.smoothing, MOUSE_SMOOTHING.len()),
            Setting::Hud => s.hud = !s.hud,
            Setting::Fly => s.fly = !s.fly,
            Setting::Use => self.using = true,
            Setting::Volume => {
                s.volume = cycle(&VOLUMES, s.volume, dir);
                self.audio.set_volume(s.volume);
            }
            Setting::Footsteps => s.footsteps = !s.footsteps,
            // Left where the player is, to walk away from and round corners.
            Setting::TestSound => match self.test_sound.take() {
                Some(playing) => self.audio.stop(playing),
                None => {
                    let here = (self.camera.sector, self.camera.position);
                    self.test_sound = self.sounds.test.map(|hum| self.audio.play(Play::new(hum).at(here.0, here.1).looped()));
                }
            },
        }
    }

    /// The debug HUD's lines: frame rate and times, where the camera is, and what's on.
    /// `present_ms` is showing the last frames (see `PresentTimes`: copying, handing it to
    /// the system, and the window's events, without the frame rate cap's wait).
    fn hud(&self, fps: f64, view_ms: f64, raster_ms: f64, present_ms: f64) -> Vec<String> {
        let (c, s) = (&self.camera, &self.settings);
        let on = |b: bool, name: &str| if b { name.to_string() } else { format!("{name} off") };
        vec![
            format!(
                "{fps:.0} fps{}   view {view_ms:.2} ms   raster {raster_ms:.2} ms   post {:.2} ms   present {present_ms:.2} ms{}",
                if s.capped { format!(" (cap {})", s.cap) } else { String::new() },
                self.post_ms,
                if self.probe_updates.is_some() { format!("   probes {:.2} ms", self.probe_ms) } else { String::new() },
            ),
            format!(
                "{}  ({:.1}, {:.1}, {:.1})  yaw {:.0}  pitch {:.0}",
                self.world.sectors[c.sector as usize].name,
                c.position.x,
                c.position.y,
                c.position.z,
                c.yaw.to_degrees().rem_euclid(360.0),
                c.pitch.to_degrees(),
            ),
            format!(
                "{} polygons   {} mirrors{}",
                self.geometry.polygons.len(),
                self.geometry.mirrors.len(),
                match self.world.terrain.is_empty() && self.world.blockers.is_empty() {
                    true => String::new(),
                    false => {
                        let v = &self.geometry.stats;
                        format!(
                            "   terrain {} drawn, {} blocked   {} entities blocked",
                            v.terrain_drawn, v.terrain_blocked, v.entities_blocked
                        )
                    }
                },
            ),
            if s.lit {
                format!(
                    "{}   {}   {}{}   {}",
                    on(s.level_lights, "level lights"),
                    on(s.sun, "sun"),
                    on(s.flashlight, "flashlight"),
                    if s.flashlight_lock.is_some() { " (locked)" } else { "" },
                    on(s.shadows, "shadows"),
                )
            } else {
                "lighting off".into()
            },
            match self.audio.counts() {
                (0, _) => "no sounds".into(),
                (playing, mixed) => format!("{playing} sounds, {mixed} mixed"),
            },
        ]
    }

    /// A command line that starts the app (as a screenshot) exactly where the camera is,
    /// with the current settings and the water at `time` seconds: for reporting what's on
    /// screen. Options the app can't be started with are listed after it.
    fn command_line(&self, options: &Options, time: f32) -> String {
        let (c, s, cfg) = (&self.camera, &self.settings, &self.renderer.config);
        let mut line = format!(
            "cargo run --release -p moose-app -- --level {} --size {}x{} --at {},{},{},{},{},{}",
            options.level,
            self.width,
            self.height,
            c.position.x,
            c.position.y,
            c.position.z,
            c.yaw.to_degrees(),
            c.pitch.to_degrees(),
            c.roll.to_degrees(),
        );
        let mut add = |option: String| {
            line.push(' ');
            line.push_str(&option);
        };
        if let Some((_, p, d)) = s.flashlight_lock {
            add(format!("--flashlight-at {},{},{},{},{},{}", p.x, p.y, p.z, d.x, d.y, d.z));
        }
        if s.bump != Bump::Normal {
            add(format!("--bump {}", s.bump.name()));
        }
        if !s.specular {
            add("--specular off".into());
        }
        if s.sky != SkyStyle::Box {
            add(format!("--sky {}", s.sky.name()));
        }
        if s.bloom != BloomMode::Sun {
            add(format!("--bloom {}", s.bloom.name()));
        }
        add(format!("--bounces {}", self.geometry.config.max_reflections));
        add(format!("--f0 {} --fade {}", s.reflectance, s.fade_range));
        add(format!(
            "--softness {} --dynamic-softness {} --flashlight-fade {} --penumbra {}",
            s.softness, s.dynamic_softness, s.flashlight_fade, s.penumbra
        ));
        add(format!(
            "--min-step {} --light-spacing {} --steep-limit {} --step-threshold {} --penumbra-threshold {} --refine {}",
            cfg.min_step,
            cfg.light_spacing,
            if cfg.steep_limit.is_finite() { cfg.steep_limit.to_string() } else { "off".into() },
            cfg.step_threshold,
            cfg.penumbra_threshold,
            cfg.refine_threshold,
        ));
        add(format!("--cone {}", self.cone_name()));
        if s.probe_spacing > 0.0 {
            add(format!(
                "--probes {} --probe-size {} --probe-rate {} --probe-fade {}",
                s.probe_spacing, s.probe_size, s.probe_rate, s.probe_fade
            ));
            if !s.sparse_far_probes {
                add("--all-far-probes".into());
            }
        }
        if cfg.contact_strength > 0.0 {
            add(format!("--contact-shadows {}", cfg.contact_strength));
        }
        add(format!("--time {time}"));
        if let Some(day) = &self.day {
            // The day's start that makes it this time of day at `time`, and the cover now
            // (as the weather, which a screenshot starts at).
            if day.cycles() {
                let start = (day.time_of_day(time) - time / day.sky.cycle).rem_euclid(1.0);
                add(format!("--time-of-day {start:.5}"));
            }
            if day.clouds.is_some() {
                add(format!("--weather {:.3}", day.cover(time)));
            }
        }
        for (on, flag) in [
            (s.water, "--water"),
            (!s.flashlight, "--no-flashlight"),
            (!s.level_lights, "--no-level-lights"),
            (!s.shadows, "--no-shadows"),
            (!self.geometry.config.dynamic_shadows, "--no-dynamic-shadows"),
            (!s.sun, "--no-sun"),
            (!s.lit, "--unlit"),
            (s.translucent_crates, "--translucent-crates"),
            (s.per_pixel_crates, "--per-pixel-crates"),
            (cfg.show_samples, "--show-samples"),
            (s.shadow_mesh, "--show-shadow-mesh"),
            (cfg.beam_dither, "--dither-beam"),
            (!cfg.ambient_bumps, "--flat-ambient-bumps"),
            (cfg.probe_blend == moose_assets::ProbeBlend::Smooth, "--smooth-probes"),
            (!s.probe_relight, "--drawn-probes"),
            (self.geometry.config.basic_ambient, "--basic-ambient"),
            (cfg.smooth_edges, "--smooth-edges"),
            (s.fly, "--fly"),
        ] {
            if on {
                add(flag.to_string());
            }
        }
        add("--screenshot report.png".to_string());
        line
    }

    /// Where the flashlight sits on the player's shoulder (or as far toward it as the walls
    /// let it go, so it stays in the level), and where it points: where they look. As
    /// (sector, position, direction).
    fn mount(&self) -> (u32, Vec3, Vec3) {
        let c = &self.camera;
        let mount = self
            .world
            .trace(c.sector, c.position, c.position + c.rotation() * FLASHLIGHT_OFFSET);
        (mount.sector, mount.position, c.forward())
    }

    fn reset(&mut self) {
        let spawn = &self.world.spawn_points[0];
        self.camera = Camera::at_spawn(spawn, self.camera.viewport);
        self.camera
            .move_to(&self.world, self.camera.position + Vec3::Y * EYE_HEIGHT);
    }

    /// The key bound to `setting`, if any.
    fn binding(&self, setting: Setting) -> Option<Key> {
        self.bindings.iter().find(|&&(_, s)| s == setting).map(|&(k, _)| k)
    }

    /// Binds `key` to `setting` (each key does one setting, each setting has one key),
    /// unless the game uses it; saves the bindings. Returns what happened, to show.
    fn bind(&mut self, setting: Setting, key: Key) -> String {
        if RESERVED.contains(&key) {
            return format!("{} is taken: the game uses it", key.name());
        }
        self.bindings.retain(|&(k, s)| k != key && s != setting);
        self.bindings.push((key, setting));
        let mut said = format!("{} bound to {}", key.name(), Item::Set(setting).label());
        if let Err(e) = save_bindings(&self.bindings) {
            said = format!("{said} (not saved: {e})");
        }
        said
    }

    /// Unbinds `setting`'s key, if it has one, and saves the bindings.
    fn unbind(&mut self, setting: Setting) {
        let before = self.bindings.len();
        self.bindings.retain(|&(_, s)| s != setting);
        if self.bindings.len() != before {
            let said = match save_bindings(&self.bindings) {
                Ok(()) => format!("{} unbound", Item::Set(setting).label()),
                Err(e) => format!("not saved: {e}"),
            };
            self.toast = Some((said, Instant::now()));
        }
    }

    /// Renders one frame into `pixels`, returning (view ms, raster ms). The lights are set
    /// first, so the flashlight follows the camera.
    fn render(&mut self) -> Result<(f64, f64), String> {
        self.apply_lights(true);
        let probes = Instant::now();
        self.update_probes()?;
        self.probe_ms = probes.elapsed().as_secs_f64() * 1000.0;
        let mut pixels = std::mem::take(&mut self.pixels);
        let camera = self.camera.clone();
        let times = self.draw(&camera, &mut pixels, self.width, self.height);
        // The glow, over the finished frame (not cube maps).
        let post = Instant::now();
        if self.settings.bloom != BloomMode::Off {
            let bright = self.settings.bloom == BloomMode::Bright;
            let config = BloomConfig {
                strength: if bright { BLOOM_BRIGHT_STRENGTH } else { BLOOM_STRENGTH },
                threshold: if bright { BLOOM_THRESHOLD } else { 1.0 },
            };
            self.bloom.apply(&mut pixels, self.width as usize, self.height as usize, &config);
        }
        self.post_ms = post.elapsed().as_secs_f64() * 1000.0;
        self.pixels = pixels;
        times
    }

    /// What the player's settings say this frame, for resolving materials.
    fn frame_settings(&self) -> FrameSettings {
        let s = &self.settings;
        // The sky box's params (see `moose_raster::shaders::sky_box`): the sun (toward it, its
        // tint and size, how much shows, whether to write how far past white for the
        // bloom), and with a day and night, the night and the stars' turn, and the clouds.
        let day = self.day_now();
        let sun = self.world.directional.first().filter(|_| s.sun);
        let (toward, tint, radius, disk) = match (sun, &day) {
            // The disk as big as the level has it (a cloudy day softens shadows, not it).
            (Some(d), Some(now)) => (
                now.toward,
                now.sun / now.sun.max_element().max(1e-6),
                (d.angle * 0.5).to_radians() * SUN_DISK_SCALE,
                now.disk,
            ),
            (Some(d), None) => (
                -d.direction.normalize(),
                d.color / d.color.max_element().max(1e-6),
                (d.angle * 0.5).to_radians() * SUN_DISK_SCALE,
                1.0,
            ),
            (None, _) => (Vec3::Y, Vec3::ONE, 0.0, 0.0),
        };
        let mut sky = [0.0f32; 31];
        sky[..9].copy_from_slice(&[
            toward.x,
            toward.y,
            toward.z,
            tint.x,
            tint.y,
            tint.z,
            radius,
            disk,
            if s.bloom != BloomMode::Off { 1.0 } else { 0.0 },
        ]);
        sky[28..31].copy_from_slice(&[1.0; 3]);
        if let Some(now) = &day {
            sky[10] = now.night;
            sky[11..14].copy_from_slice(&now.pole.to_array());
            // The view turned back by the stars' turn.
            (sky[14], sky[15]) = (now.turn.cos(), -now.turn.sin());
            if let Some(c) = &now.clouds {
                sky[16] = 1.0;
                sky[17] = c.cut;
                (sky[18], sky[19]) = (c.slide.x, c.slide.y);
                sky[20] = daynight::DayNight::layer_scale();
                sky[21] = c.blend;
                sky[22..25].copy_from_slice(&c.sunlit.to_array());
                sky[25..28].copy_from_slice(&c.shaded.to_array());
            }
            sky[28..31].copy_from_slice(&now.day_tint.to_array());
        }
        FrameSettings {
            water: s.water,
            translucent: s.translucent_crates,
            simple_sky: s.sky == SkyStyle::Flat,
            bump: s.bump == Bump::Normal,
            specular: s.specular,
            reflectance: s.reflectance,
            fade: s.fade_range,
            sun: Params::new(&sky),
            // The level's lights as they are now: black while they're off (the sun with
            // its own setting).
            lights: self
                .lights
                .0
                .iter()
                .take(self.world.light_names.len())
                .map(|l| if s.lit && if l.directional { s.sun } else { s.level_lights } { l.color } else { Vec3::ZERO })
                .collect(),
        }
    }

    /// Renders what `camera` sees into `pixels` (`width` x `height`, holding the camera's
    /// viewport), returning (view ms, raster ms).
    fn draw(
        &mut self,
        camera: &Camera,
        pixels: &mut [u32],
        width: u32,
        height: u32,
    ) -> Result<(f64, f64), String> {
        let t0 = Instant::now();
        // Each material's surface this frame, under the player's settings.
        let table = self.materials.table(&self.shaders, &self.frame_settings(), &self.world);
        let scene = Scene {
            world: &self.world,
            assets: &self.assets,
            shaders: &self.shaders,
            table: &table,
            cube_maps: &self.cube_maps,
            level_filters: &self.level_filters,
            entity_filters: &self.entity_filters,
            per_pixel: self.settings.per_pixel_crates,
            time: self.time,
            plain_copies: false,
            draw: SceneDraw::Lit,
        };
        let (view, raster) = draw_scene(&scene, &mut self.renderer, &mut self.geometry, camera, pixels, width, height)?;
        Ok((view, raster + t0.elapsed().as_secs_f64() * 1000.0 - view - raster))
    }


    /// Moves the camera by `delta` (world space), one axis at a time so it slides along
    /// walls, then keeps it clear of them.
    fn fly(&mut self, delta: Vec3) {
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            let step = axis * delta.dot(axis);
            if step != Vec3::ZERO {
                self.camera
                    .move_to(&self.world, self.camera.position + step);
            }
        }
        let clear = self
            .world
            .keep_clear(self.camera.sector, self.camera.position, RADIUS);
        self.camera.move_to(&self.world, clear);
    }

    /// Plays the player's footsteps for a frame of `dt` seconds of walking: one each
    /// `STRIDE` across the ground (quieter crouched), and a thump on landing.
    fn footsteps(&mut self, dt: f32) {
        let player = self.physics.character(self.player);
        let (grounded, crouching) = (player.grounded(), player.crouching());
        let speed = (player.velocity() * Vec3::new(1.0, 0.0, 1.0)).length();
        let landed = grounded && !self.was_grounded;
        self.was_grounded = grounded;
        if grounded {
            self.stride += speed * dt;
        }
        if !self.settings.footsteps {
            self.stride = 0.0;
            return;
        }
        let sound = if landed { self.sounds.land } else { self.sounds.step };
        if let Some(sound) = sound
            && (landed || self.stride >= STRIDE)
        {
            self.stride = 0.0;
            self.steps += 1;
            let play = if landed {
                Play::new(sound)
            } else {
                let pitch = STEP_PITCHES[self.steps % STEP_PITCHES.len()];
                Play::new(sound).pitch(pitch).volume(if crouching { 0.5 } else { 1.0 })
            };
            self.audio.play(play);
        }
    }

    /// Walks the player for a frame of `dt` seconds (see the Physics Spec): `wish` is the
    /// velocity wanted across the ground, and `jump` and `crouch` whether jumping and
    /// crouching are. The camera's eye follows, traced from where it was so its sector is
    /// kept; it is as far under the top of the player's head crouched as standing.
    fn walk(&mut self, wish: Vec3, jump: bool, crouch: bool, dt: f32) {
        let eye = Vec3::Y * EYE_HEIGHT;
        // (To a centimeter: by a portal, the camera's trace keeps it a hair clear of it.)
        if self.walked_to.is_none_or(|eye| eye.distance(self.camera.position) > 0.01) {
            // Something else put the camera here: the player stands under it, or on the
            // floor if that is nearer than the eye is high (it is never put into the floor,
            // which it would fall through).
            let floor = self.physics.ray(self.camera.position, Vec3::NEG_Y, EYE_HEIGHT, Some(self.player));
            let feet = floor.map_or(self.camera.position - eye, |hit| hit.point);
            self.physics.teleport(self.player, feet);
        }
        let player = self.physics.character_mut(self.player);
        (player.wish, player.jump, player.crouch, player.ghost) = (wish, jump, crouch, false);
        let standing = player.config.height;
        self.physics.advance(dt);
        self.follow_bodies();
        self.footsteps(dt);
        let lowered = Vec3::Y * (standing - self.physics.height(self.player));
        let target = self.physics.feet(self.player) + eye - lowered;
        self.walked_to = Some(target);
        if self.camera.move_to(&self.world, target) {
            // The eye was stopped short: it cut a corner the player went around, so its
            // sector is found from scratch. Outside every sector, the player has left the
            // level (through a gap in it), and is put back where the eye stopped.
            match self.world.find_sector(target) {
                Some(sector) => (self.camera.position, self.camera.sector) = (target, sector),
                None => self.walked_to = None,
            }
        }
    }

    /// A frame of `dt` seconds of physics while the player flies: the level's bodies go on
    /// moving, and the player's own isn't there for them to meet.
    fn drift(&mut self, dt: f32) {
        self.physics.character_mut(self.player).ghost = true;
        self.physics.advance(dt);
        self.follow_bodies();
    }

    /// Moves the entities physics moves to where their bodies are now.
    fn follow_bodies(&mut self) {
        self.bodies_moved = true;
        for (entity, position, rotation) in self.physics.bodies() {
            let e = &self.world.entities[entity as usize];
            if e.position != position || e.rotation != rotation {
                self.world.move_entity(entity as usize, position, rotation, &self.assets);
            }
        }
    }

    /// Puts the level's bodies back where the level has them, at rest: in the editor, which
    /// shows the level as it is written.
    fn rest_bodies(&mut self) {
        if self.bodies_moved {
            self.physics.reset_bodies();
            self.follow_bodies();
            self.bodies_moved = false;
        }
    }

    fn save_png(&self, path: &Path) -> Result<(), String> {
        let file = std::fs::File::create(path)
            .map_err(|e| format!("cannot create {}: {e}", path.display()))?;
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), self.width, self.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let rgb: Vec<u8> = self
            .pixels
            .iter()
            .flat_map(|&c| [(c >> 16) as u8, (c >> 8) as u8, c as u8])
            .collect();
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&rgb).map_err(|e| e.to_string())
    }
}

/// The level files (`.mmp`) in the assets' levels folder, sorted.
/// The model files in assets/models (sorted).
/// What a material change says: what it did, or what went wrong (printed to the console
/// too, to copy).
fn material_status(said: Result<String, String>) -> String {
    said.unwrap_or_else(|e| {
        if !cfg!(test) {
            eprintln!("material warning: {e}");
        }
        e
    })
}

/// The level loader's message `why` about the level at `path` (its text `src`), with what
/// it's about named by number where its line is a table row (`face 40 of sector 3`), for
/// finding it in the editor (World > Find by number).
fn name_the_problem(path: &Path, src: &str, why: &str) -> String {
    let line = why.split(':').find_map(|part| part.trim().parse::<usize>().ok());
    let Ok(doc) = LevelDoc::parse(path, src) else {
        return why.to_string();
    };
    // The row of the file's line: counted in the file itself, whose comments and blank
    // lines the tables' own text (`LevelDoc::row_at_line`'s) doesn't have.
    let Some((section, row)) = line.and_then(|l| row_in_file(src, l)) else {
        return why.to_string();
    };
    let named = match section.as_str() {
        "surfaces" => match doc.surfaces.get(row) {
            Some(s) => format!("face {row} of sector {}", s.sector),
            None => format!("face {row}"),
        },
        "sectors" => format!("sector {row}"),
        "vertices" => format!("vertex {row}"),
        "entities" => format!("entity {row}"),
        "lights" => format!("light {row}"),
        _ => return why.to_string(),
    };
    format!("{why} ({named}: find it in the editor, World > Find by number)")
}

/// The table and row a level file's line `line` (1 first) is in: a table starts at a line
/// of its name and a count (`surfaces 24`), and its rows are the lines after it that aren't
/// blank or comments.
fn row_in_file(src: &str, line: usize) -> Option<(String, usize)> {
    let mut table: Option<(String, usize)> = None;
    for (k, text) in src.lines().enumerate().take(line) {
        let words: Vec<&str> = text.split_whitespace().collect();
        if words.is_empty() || words[0].starts_with('#') {
            continue;
        }
        if words.len() == 2 && words[0].chars().all(|c| c.is_ascii_alphabetic()) && words[1].parse::<usize>().is_ok() {
            table = Some((words[0].to_string(), 0));
            continue;
        }
        if k + 1 == line {
            return table;
        }
        if let Some((_, row)) = &mut table {
            *row += 1;
        }
    }
    None
}

/// Per material named in `names`, the textures in its slots (as a material file writes
/// them), for the editor's previews.
fn material_textures(assets: &Assets, names: &[String]) -> Vec<Vec<String>> {
    let library = assets.materials();
    let defs: Vec<&moose_assets::MaterialDef> = (0..library.len() as u32).map(|i| library.get(i)).collect();
    names
        .iter()
        .map(|name| {
            defs.iter()
                .find(|d| d.name == *name)
                .map(|d| d.textures.iter().flatten().map(|t| t.to_text()).collect())
                .unwrap_or_default()
        })
        .collect()
}

/// A preview of texture `name` (a file, or a rippled one's file), 128 texels square from its
/// mip level nearest that; `None` for one the engine makes (a cube map, the ripples).
fn thumb_of(assets: &mut Assets, name: &str) -> Option<gui::Thumb> {
    let file = name.strip_prefix("@water:").unwrap_or(name);
    if file.starts_with('@') || file.starts_with("cube:") {
        return None;
    }
    let id = assets.load_texture(file).ok()?;
    let texture = assets.texture(id);
    let size = 128;
    let level = texture.levels.iter().rev().find(|l| l.width as usize >= size && l.height as usize >= size).or(texture.levels.first())?;
    let (w, h) = (level.width as usize, level.height as usize);
    let pixels = (0..size * size)
        .map(|k| {
            let (x, y) = (k % size * w / size, k / size * h / size);
            level.texels[y * w + x] & 0xFF_FFFF
        })
        .collect();
    Some(gui::Thumb { size, pixels })
}

/// The way from the eye through framebuffer point `(x, y)` of `view` (unit length).
fn screen_ray(view: &moose_scene::View, x: f32, y: f32) -> Vec3 {
    let d = Vec3::new((x - view.center.x) / view.focal, -(y - view.center.y) / view.focal, -1.0);
    (view.rotation * d).normalize()
}

fn model_files(assets: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(Path::new(assets).join("models"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".obj") || n.ends_with(".mmdl"))
        .collect();
    names.sort();
    names
}

/// The material files (`.mmat`) in `dir`, sorted.
fn material_files_in(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "mmat"))
        .collect();
    files.sort();
    files
}

fn level_files(assets: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(Path::new(assets).join("levels"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".mmp"))
        .collect();
    names.sort();
    names
}

/// Numbers the menu steps through for pixel spacings.
const PIXEL_STEPS: [f32; 6] = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0];
/// Perspective thresholds the menu steps through (see `RasterConfig::step_threshold`).
const STEP_THRESHOLDS: [f32; 9] = [
    1.0 / 256.0,
    1.0 / 128.0,
    1.0 / 64.0,
    1.0 / 32.0,
    1.0 / 16.0,
    1.0 / 8.0,
    1.0 / 4.0,
    1.0 / 2.0,
    1.0,
];

/// The value `dir` steps from `now` in `list`, wrapping around: from `now`'s place in it,
/// or if it isn't there, from the nearest value beyond it that way.
fn cycle(list: &[f32], now: f32, dir: i32) -> f32 {
    let same = |x: f32| x == now || (x - now).abs() <= 1e-4 * x.abs().max(1e-3);
    let n = list.len() as i32;
    let i = match list.iter().position(|&x| same(x)) {
        Some(i) => i as i32 + dir,
        None if dir > 0 => list.iter().position(|&x| x > now).map_or(n, |i| i as i32),
        None => list.iter().rposition(|&x| x < now).map_or(-1, |i| i as i32),
    };
    list[i.rem_euclid(n) as usize]
}

/// The frame caps the menu offers: multiples of 30 up to 120, and the one it started with
/// (`--fps`) where it falls among them.
fn fps_choices(start: u32) -> Vec<u32> {
    let mut choices = vec![30, 60, 90, 120, start];
    choices.sort_unstable();
    choices.dedup();
    choices
}

/// How a level's day and night goes (the Lighting page's Day and night).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CycleMode {
    Running,
    /// The time of day stands still.
    Held,
    /// The sun stays as the level has it, and the sky as at its noon.
    Off,
}

/// The weathers the menu steps through: the level's, then clear to overcast.
const WEATHERS: [Option<f32>; 5] = [None, Some(0.0), Some(0.35), Some(0.65), Some(1.0)];

/// A page of the options menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Main,
    Levels,
    /// The materials, to change one or make a new one.
    Materials,
    /// The material creator, on `App::material`.
    Material,
    Lighting,
    Flashlight,
    Rendering,
    Sampling,
    Sound,
    Controls,
}

/// A row of a menu page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Resume,
    Respawn,
    Open(Page),
    Quit,
    Set(Setting),
    /// Load a level: an index into `App::levels`.
    Load(u16),
    /// Make a new level (named by typing), and save the one loaded.
    NewLevel,
    SaveLevel,
    /// Open the material creator on a new material, or on one in the library (an id).
    NewMaterial,
    EditMaterial(u16),
    /// A row of the material creator.
    MaterialRow(material_edit::Row),
}

/// A setting the menu shows and changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Setting {
    Lit,
    LevelLights,
    Sun,
    DayNight,
    Weather,
    Softness,
    DynamicSoftness,
    SpotPenumbra,
    Shadows,
    DynamicShadows,
    Flashlight,
    FlashlightMount,
    FlashlightBeam,
    FlashlightFade,
    FlashlightDither,
    AmbientBumps,
    AmbientLight,
    AmbientProbes,
    ProbeSize,
    ProbeFade,
    DistantProbes,
    ProbeDrawing,
    ContactShadows,
    ProbeRate,
    ProbeBlend,
    Bump,
    Sky,
    Bloom,
    Specular,
    Water,
    Bounces,
    Reflectance,
    Fade,
    TranslucentCrates,
    PerPixelCrates,
    FrameCap,
    Resolution,
    SmoothEdges,
    Overlay,
    ShadowMesh,
    MinStep,
    LightSpacing,
    SteepLimit,
    StepThreshold,
    PenumbraThreshold,
    MouseSmoothing,
    Hud,
    Fly,
    /// Not a setting but a key to bind: uses what the player looks at (see `App::using`).
    Use,
    Volume,
    Footsteps,
    TestSound,
}

impl Page {
    const ALL: [Page; 10] = [
        Page::Main,
        Page::Levels,
        Page::Materials,
        Page::Material,
        Page::Lighting,
        Page::Flashlight,
        Page::Rendering,
        Page::Sampling,
        Page::Sound,
        Page::Controls,
    ];

    fn name(self) -> &'static str {
        match self {
            Page::Main => "main",
            Page::Levels => "levels",
            Page::Materials => "materials",
            Page::Material => "material",
            Page::Lighting => "lighting",
            Page::Flashlight => "flashlight",
            Page::Rendering => "rendering",
            Page::Sampling => "sampling",
            Page::Sound => "sound",
            Page::Controls => "controls",
        }
    }

    fn named(name: &str) -> Option<Page> {
        Page::ALL.into_iter().find(|p| p.name() == name)
    }

    fn title(self) -> &'static str {
        match self {
            Page::Main => "Moose",
            Page::Levels => "Levels",
            Page::Materials => "Materials",
            Page::Material => "Material",
            Page::Lighting => "Lighting",
            Page::Flashlight => "Flashlight",
            Page::Rendering => "Rendering",
            Page::Sampling => "Sampling (debug)",
            Page::Sound => "Sound",
            Page::Controls => "Controls",
        }
    }

    fn items(self) -> &'static [Item] {
        use Item::*;
        use Setting::*;
        match self {
            Page::Main => &[
                Resume,
                Open(Page::Levels),
                Open(Page::Lighting),
                Open(Page::Flashlight),
                Open(Page::Rendering),
                Open(Page::Sampling),
                Open(Page::Sound),
                Open(Page::Controls),
                Respawn,
                Quit,
            ],
            Page::Lighting => &[
                Set(Lit),
                Set(Shadows),
                Set(DynamicShadows),
                Set(AmbientLight),
                Set(AmbientProbes),
                Set(ProbeSize),
                Set(ProbeRate),
                Set(ProbeFade),
                Set(DistantProbes),
                Set(ProbeDrawing),
                Set(ContactShadows),
                Set(ProbeBlend),
                Set(Softness),
                Set(DynamicSoftness),
                Set(LevelLights),
                Set(Sun),
                Set(DayNight),
                Set(Weather),
                Set(SpotPenumbra),
            ],
            Page::Flashlight => &[
                Set(Flashlight),
                Set(FlashlightMount),
                Set(FlashlightBeam),
                Set(FlashlightFade),
                Set(FlashlightDither),
            ],
            Page::Rendering => &[
                Set(Resolution),
                Set(SmoothEdges),
                Set(Bump),
                Set(AmbientBumps),
                Set(Specular),
                Set(Sky),
                Set(Bloom),
                Set(Water),
                Set(Bounces),
                Set(Reflectance),
                Set(Fade),
                Set(TranslucentCrates),
                Set(PerPixelCrates),
                Set(FrameCap),
            ],
            Page::Sampling => &[
                Set(Overlay),
                Set(ShadowMesh),
                Set(MinStep),
                Set(LightSpacing),
                Set(SteepLimit),
                Set(StepThreshold),
                Set(PenumbraThreshold),
            ],
            Page::Sound => &[Set(Volume), Set(Footsteps), Set(TestSound)],
            Page::Controls => &[Set(Use), Set(Fly), Set(MouseSmoothing), Set(Hud)],
            // The levels found in assets/levels, the materials, and a material's rows (see
            // `App::items`).
            Page::Levels | Page::Materials | Page::Material => &[],
        }
    }

    /// Lines shown under a page's rows.
    fn notes(self) -> &'static [&'static str] {
        match self {
            Page::Controls => &[
                "WASD move, mouse or arrows look",
                "Space/C up/down, Shift faster",
                "U lock the flashlight in place / remount it",
                "Esc menu, F1 print a command line for this view",
                "F3 debug HUD, Alt+Enter fullscreen, F12 screenshot",
                "B on a setting binds a key to it, Delete unbinds",
            ],
            Page::Flashlight => &[
                "Locking leaves it where it is: walk around",
                "to see its shadows. U does it from anywhere.",
            ],
            Page::Sampling => &["How shading is sampled: for tuning and debugging."],
            Page::Sound => &[
                "The test sound is a hum left where you stand: walk",
                "away and round corners to hear it through the level.",
            ],
            Page::Levels => &[
                "Settings carry over; you start at its spawn.",
                "Ctrl+S in the editor (Tab) saves the level too.",
            ],
            Page::Materials => &["Enter opens one in the material creator."],
            Page::Material => &[
                "A material is its own file, NAME.mmat.",
                "Left/Right steps an input's source: a number, a setting,",
                "or a face's, sector's, entity's, the level's or a light's",
                "value; Enter types its value, key or light's name.",
                "Renamed, a material is saved as a new one (a copy).",
            ],
            _ => &[],
        }
    }
}

impl Item {
    fn label(self) -> &'static str {
        match self {
            Item::Resume => "Resume",
            Item::Respawn => "Back to spawn",
            Item::Quit => "Quit",
            Item::Load(_) => "Load level",
            Item::NewLevel => "New level",
            Item::SaveLevel => "Save level",
            Item::NewMaterial => "New material",
            Item::EditMaterial(_) | Item::MaterialRow(_) => "Material",
            Item::Open(page) => match page {
                Page::Lighting => "Lighting",
                Page::Flashlight => "Flashlight",
                Page::Rendering => "Rendering",
                Page::Sampling => "Sampling (debug)",
                Page::Sound => "Sound",
                Page::Controls => "Controls",
                Page::Levels => "Levels",
                Page::Materials => "Materials",
                Page::Material => "Material",
                Page::Main => "Back",
            },
            Item::Set(s) => match s {
                Setting::Lit => "All lighting",
                Setting::LevelLights => "Level lights",
                Setting::Sun => "Sun",
                Setting::DayNight => "Day and night",
                Setting::Weather => "Weather",
                Setting::Softness => "Shadow softness",
                Setting::DynamicSoftness => "Dynamic softness",
                Setting::SpotPenumbra => "Spot cone edge",
                Setting::Shadows => "Shadows",
                Setting::DynamicShadows => "Dynamic shadows",
                Setting::Flashlight => "Flashlight",
                Setting::FlashlightMount => "Mount",
                Setting::FlashlightBeam => "Cone",
                Setting::FlashlightFade => "Fade",
                Setting::FlashlightDither => "Dither",
                Setting::AmbientBumps => "Ambient bumps",
                Setting::AmbientProbes => "Ambient probes",
                Setting::ProbeRate => "Probe updates",
                Setting::ContactShadows => "Contact shadows",
                Setting::AmbientLight => "Ambient light",
                Setting::ProbeSize => "Probe resolution",
                Setting::ProbeFade => "Probe fade",
                Setting::DistantProbes => "Distant probes",
                Setting::ProbeDrawing => "Probe drawing",
                Setting::ProbeBlend => "Probe blend",
                Setting::Bump => "Bump mapping",
                Setting::Sky => "Sky",
                Setting::Bloom => "Bloom",
                Setting::Specular => "Specular highlights",
                Setting::Water => "Water floors",
                Setting::Bounces => "Reflection bounces",
                Setting::Reflectance => "Floor reflectance",
                Setting::Fade => "Reflection fade",
                Setting::TranslucentCrates => "Translucent crates",
                Setting::PerPixelCrates => "Per-pixel crates",
                Setting::FrameCap => "Frame cap",
                Setting::Resolution => "Resolution",
                Setting::Overlay => "Sample overlay",
                Setting::SmoothEdges => "Smooth edges",
                Setting::ShadowMesh => "Shadow mesh",
                Setting::MinStep => "Minimum step",
                Setting::LightSpacing => "Light spacing",
                Setting::SteepLimit => "Steep limit",
                Setting::StepThreshold => "Perspective threshold",
                Setting::PenumbraThreshold => "Penumbra threshold",
                Setting::MouseSmoothing => "Mouse smoothing",
                Setting::Hud => "Debug HUD",
                Setting::Fly => "Fly",
                Setting::Use => "Use what you look at",
                Setting::Volume => "Volume",
                Setting::Footsteps => "Footsteps",
                Setting::TestSound => "Test sound here",
            },
        }
    }
}

/// The key Use has until it is bound to another (see `bindings_from`).
const USE_KEY: Key = Key::E;

/// Keys the game, the editor or the menu use, which can't be hotkeys (B binds one in the
/// menu).
const RESERVED: &[Key] = &[
    Key::W, Key::A, Key::S, Key::D, Key::C, Key::U, Key::V, Key::G, Key::M,
    Key::P, Key::Z, Key::Y, Key::B, Key::Space, Key::Tab, Key::Escape, Key::Enter,
    Key::Backspace, Key::Delete, Key::Up, Key::Down, Key::Left, Key::Right, Key::PageUp,
    Key::PageDown, Key::Key1, Key::Key2, Key::Key3, Key::Key4, Key::LeftBracket,
    Key::RightBracket, Key::F1, Key::F3, Key::F4, Key::F5, Key::F6, Key::F11, Key::F12,
    Key::LeftShift, Key::RightShift, Key::LeftCtrl, Key::RightCtrl, Key::LeftAlt,
    Key::RightAlt, Key::LeftSuper, Key::RightSuper,
];

/// Where hotkeys are kept: `~/.config/moose/keys.txt`, a line per key: its name, then
/// its setting's.
fn bindings_path() -> Option<PathBuf> {
    // (Tests keep their hands off the real file.)
    if cfg!(test) {
        return None;
    }
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config/moose/keys.txt"))
}

/// Per binding, its slots' samplers (`None`: the material's).
type BindingFilters = Vec<[Option<u8>; MATERIAL_SLOTS]>;

/// Every setting the menu has.
/// Sampler overrides (`filterN=`) of the level's bindings and of each entity's, by slot.
fn binding_filters_of(world: &World) -> Result<(BindingFilters, BindingFilters), String> {
    let level = world.bindings.iter().map(materials::binding_filters).collect::<Result<Vec<_>, _>>()?;
    let entities = world
        .entities
        .iter()
        .map(|e| {
            e.binding
                .as_ref()
                .map_or(Ok([None; MATERIAL_SLOTS]), materials::binding_filters)
                .map_err(|m| format!("entity '{}': {m}", e.name))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok((level, entities))
}


fn all_settings() -> Vec<Setting> {
    Page::ALL
        .iter()
        .flat_map(|page| page.items())
        .filter_map(|item| if let Item::Set(s) = item { Some(*s) } else { None })
        .collect()
}

/// The saved hotkeys (see `bindings_path`); none if there are none. Lines that name no
/// key or setting (left from another version) are skipped. Use has E until they give it
/// another key (or give E to something else).
fn load_bindings() -> Vec<(Key, Setting)> {
    let text = bindings_path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    bindings_from(&text)
}

/// The hotkeys in `text`, as [`save_bindings`] writes them.
fn bindings_from(text: &str) -> Vec<(Key, Setting)> {
    let settings = all_settings();
    let mut bindings: Vec<(Key, Setting)> = text
        .lines()
        .filter_map(|line| {
            let (key, setting) = line.split_once(' ')?;
            let key = Key::named(key.trim()).filter(|k| !RESERVED.contains(k))?;
            let setting = settings.iter().find(|s| format!("{s:?}") == setting.trim())?;
            Some((key, *setting))
        })
        .collect();
    if !bindings.iter().any(|&(key, setting)| key == USE_KEY || setting == Setting::Use) {
        bindings.push((USE_KEY, Setting::Use));
    }
    bindings
}

/// Saves the hotkeys (see `bindings_path`).
fn save_bindings(bindings: &[(Key, Setting)]) -> Result<(), String> {
    let Some(path) = bindings_path() else {
        return if cfg!(test) { Ok(()) } else { Err("no home folder".into()) };
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut text = String::from("# Moose hotkeys: a key, then the setting it changes as Enter does in the menu.\n");
    for (key, setting) in bindings {
        text.push_str(&format!("{} {setting:?}\n", key.name()));
    }
    std::fs::write(&path, text).map_err(|e| e.to_string())
}

/// The options menu: open or not, the page showing, the selected row on it, and the pages
/// it was opened from.
struct Menu {
    open: bool,
    page: Page,
    selected: usize,
    back: Vec<(Page, usize)>,
    /// The setting waiting for a key to bind (B pressed on it).
    binding: Option<Setting>,
    /// A row being typed on (Enter on it), and the text so far.
    typing: Option<(Item, String)>,
    /// Where the page was last drawn, for the mouse, and where the pointer was then (a row
    /// the pointer moves onto is selected; one it rests on doesn't take over the keys).
    layout: Option<ui::MenuLayout>,
    cursor: Option<(f32, f32)>,
}

/// Draws the menu page or the HUD over the app's frame, as the settings say.
fn draw_ui(
    app: &mut App,
    menu: Option<(Page, usize)>,
    binding: Option<Setting>,
    typing: Option<&str>,
    hud: Option<Vec<String>>,
    back: bool,
    cursor: Option<(f32, f32)>,
) -> Option<ui::MenuLayout> {
    if app.editor.on {
        app.make_thumbs();
    }
    // What the material editor shows, read before the frame is drawn on.
    let screen_data = app.material_screen.is_some().then(|| {
        (app.material_list(), material_edit::texture_choices(&app.assets.root().join("textures")), app.known())
    });
    let mut rows = menu.map(|(page, _)| app.rows(page));
    // The row being typed on shows the text so far.
    if let (Some(rows), Some((_, selected)), Some(text)) = (&mut rows, menu, typing)
        && let Some(row) = rows.get_mut(selected)
    {
        row.value = Some(format!("{text}_"));
    }
    let mut canvas = ui::Canvas {
        pixels: &mut app.pixels,
        width: app.width as usize,
        height: app.height as usize,
    };
    if app.settings.shadow_mesh && !(app.editor.on && app.editor.view != editor::ViewMode::Perspective) {
        draw_shadow_mesh(&mut canvas, &app.geometry);
    }
    if app.editor.on
        && menu.is_none()
        && let (Some(screen), Some((materials, textures, known))) = (&app.material_screen, &screen_data)
    {
        let ctx = material_screen::Ctx { materials, draft: app.material.as_ref(), known, textures, width: canvas.width, height: canvas.height };
        let laid = screen.layout(&ctx);
        let thumbs = &app.editor.thumbs;
        let scale = editor_panel::scale_for(canvas.height);
        canvas.fill(0, 0, canvas.width, canvas.height, 0x0010_1216);
        gui::draw(&mut canvas, &laid.widgets, cursor, scale, &|name| thumbs.get(name).cloned().flatten());
        if let Some(status) = app.material.as_ref().and_then(|d| d.status.clone()) {
            let line = ui::Canvas::line_height(scale);
            canvas.text(3 * scale, canvas.height.saturating_sub(line), &status, gui::TEXT, scale);
        }
    } else if app.editor.on && menu.is_none() {
        let camera = app.camera.view();
        app.editor.draw(&mut canvas, &camera, &app.world, &app.assets);
        let laid = app.editor.layout(&editor_panel::Ctx { models: &app.models, width: canvas.width, height: canvas.height });
        let thumbs = &app.editor.thumbs;
        let scale = editor_panel::scale_for(canvas.height);
        gui::draw(&mut canvas, &laid.widgets, cursor, scale, &|name| thumbs.get(name).cloned().flatten());
    }
    if let Some(lines) = hud {
        ui::draw_hud(&mut canvas, &lines);
    }
    let mut layout = None;
    if let (Some((page, selected)), Some(rows)) = (menu, rows) {
        let hint = match (page, binding) {
            _ if typing.is_some() => "Type   Enter done   Esc cancel".into(),
            (_, Some(setting)) => format!("Press a key for {}   Esc cancels", Item::Set(setting).label()),
            (Page::Main, _) => "Up/Down choose   Enter or click pick   Esc close".into(),
            (Page::Levels, _) => "Up/Down choose   Enter load   Backspace back".into(),
            (Page::Materials, _) => "Up/Down choose   Enter open   Backspace back".into(),
            (Page::Material, _) => "Up/Down choose   Left/Right change   Enter type   Backspace back".into(),
            _ => "Click, wheel or Left/Right: change   B bind a key   Backspace back".into(),
        };
        layout = Some(ui::draw_menu(&mut canvas, page.title(), &rows, selected, page.notes(), &hint, back));
    }
    if let Some((text, at)) = &app.toast
        && at.elapsed() < Duration::from_secs(2)
    {
        ui::draw_toast(&mut canvas, text);
    }
    layout
}

/// What views are drawn with at one moment: the world, its assets, and what makes each
/// polygon's surface. Shared by the threads drawing ambient light probes, each with its own
/// renderer and view (see [`draw_scene`]).
#[derive(Clone, Copy)]
pub(crate) struct Scene<'a> {
    world: &'a World,
    assets: &'a Assets,
    shaders: &'a ShaderIds,
    table: &'a materials::Table,
    cube_maps: &'a [Option<CubeMap>],
    level_filters: &'a [[Option<u8>; MATERIAL_SLOTS]],
    entity_filters: &'a [[Option<u8>; MATERIAL_SLOTS]],
    per_pixel: bool,
    time: f32,
    /// Every material drawn as its copy for what is seen in a mirror (no bumps or
    /// highlights): for ambient light probes, too small to show them.
    plain_copies: bool,
    /// How it is drawn: lit, or for an ambient light probe's buffer of what it sees, each
    /// polygon's number or its colors unlit (see [`SceneDraw`]).
    draw: SceneDraw,
}

/// How a [`Scene`] is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SceneDraw {
    Lit,
    /// Each polygon in one color, its number in the view's polygons plus one (see
    /// `FlatId`): 0 where none is.
    Ids,
    /// Each surface's colors as they are, as if in an ambient light of 1 and no other:
    /// what it gives back of the light that falls on it (a sky, what it gives).
    Colors,
}

/// Renders what `camera` sees in `scene` into `pixels` (`width` x `height`, holding the
/// camera's viewport) with `renderer`, its view built in `geometry`; returns (view ms,
/// raster ms).
pub(crate) fn draw_scene(
    scene: &Scene,
    renderer: &mut Renderer,
    geometry: &mut ViewGeometry,
    camera: &Camera,
    pixels: &mut [u32],
    width: u32,
    height: u32,
) -> Result<(f64, f64), String> {
    let t0 = Instant::now();
    let view = camera.view();
    geometry.build(scene.world, scene.assets, &view);
    if scene.draw == SceneDraw::Colors {
        for light in &mut geometry.lights {
            light.color = Vec3::ZERO;
        }
        geometry.ambient = moose_assets::Ambient::uniform(Vec3::ONE);
        geometry.probes = None;
        geometry.contacts.clear();
    }
    let t1 = Instant::now();
    let (world, assets, shaders, table) = (scene.world, scene.assets, scene.shaders, scene.table);
    let (level, cube_maps) = (assets.mesh(world.geometry), scene.cube_maps);
    let (level_filters, entity_filters) = (scene.level_filters, scene.entity_filters);
    let per_pixel = scene.per_pixel;
    let mut target = Target {
        pixels,
        width,
        height,
    };
    // What each polygon is drawn with: its binding's material in its scenario (its
    // reflection drawn under it, or seen in a mirror), or its vertex colors.
    let lit_surface = |p: &moose_view::ViewPolygon| -> Surface {
        // Its binding, and where it is (for the inputs read there).
        let (binding, filters, entity, place) = match p.source {
            PolygonSource::World { polygon, sector } => {
                let b = level.polygons[polygon as usize].material;
                let place = materials::Place { face: Some(polygon), sector: Some(sector), entity: None };
                (world.bindings.get(b as usize), level_filters.get(b as usize), None, place)
            }
            PolygonSource::Entity { entity, .. } | PolygonSource::Terrain { entity, .. } => {
                let sector = match p.source {
                    PolygonSource::Terrain { sector, .. } => sector,
                    _ => world.entities[entity as usize].sector,
                };
                let place = materials::Place { face: None, sector: Some(sector), entity: Some(entity) };
                (
                    world.entities[entity as usize].binding.as_ref(),
                    entity_filters.get(entity as usize),
                    Some(entity as usize),
                    place,
                )
            }
        };
        let mut surface = match binding {
            Some(b) => {
                let r = table.get(b.material, p.reflection.is_some(), p.mirror.is_some() || scene.plain_copies);
                let mesh = assets.mesh(p.mesh);
                let mut surface = table.surface(r, place, world);
                if r.attribs.iter().any(|&a| mesh.attrib(a).is_none()) {
                    // A mesh without what its shader reads is drawn plain.
                    shaders.plain()
                } else if r.entity_cube {
                    // Its own cube map, once baked.
                    match entity.and_then(|e| cube_maps[e]) {
                        Some(cube) => {
                            surface.textures[0] = Some(cube.texture);
                            surface.params = Params::new(&[cube.radius, CUBE_SIZE as f32]);
                            surface
                        }
                        None => shaders.plain(),
                    }
                } else {
                    surface
                }
            }
            None => shaders.plain(),
        };
        if let Some(filters) = filters {
            for (slot, f) in filters.iter().enumerate() {
                if let Some(f) = f {
                    surface.filters[slot] = *f;
                }
            }
        }
        // The lights it isn't lit by: its face's (with its sector's), or its entity's.
        surface.excluded_lights = match (place.face, entity) {
            (Some(f), _) => world.face_excluded_lights.get(f as usize).copied().unwrap_or(0),
            (None, Some(e)) => world.entities[e].excluded_lights,
            (None, None) => 0,
        };
        if per_pixel && entity.is_some() && !matches!(p.source, PolygonSource::Terrain { .. }) {
            surface.path_override = Some(RasterPath::PerPixel);
        }
        surface
    };
    let first: *const moose_view::ViewPolygon = geometry.polygons.as_ptr();
    let surface_of = |p: &moose_view::ViewPolygon| -> Surface {
        let surface = lit_surface(p);
        if scene.draw != SceneDraw::Ids {
            return surface;
        }
        // Its place in the view's polygons (the renderer asks of them in place), and
        // whether it gives light, unlit (a sky): bit 23.
        let index = (std::ptr::from_ref(p) as usize - first as usize) / std::mem::size_of::<moose_view::ViewPolygon>();
        shaders.flat_id((index as u32 + 1) | u32::from(shaders.unlit(surface.material)) << 23)
    };
    renderer.time = scene.time;
    renderer
        .render(&mut target, camera.viewport, geometry, assets, surface_of)
        .map_err(|e| e.to_string())?;
    let t2 = Instant::now();
    Ok((
        (t1 - t0).as_secs_f64() * 1000.0,
        (t2 - t1).as_secs_f64() * 1000.0,
    ))
}


/// Draws the last frame's shadow pieces (see `ViewGeometry::shadow_pieces`) over it, for
/// seeing how shadows are carved: each piece's outline, colored by what it is, and a dot
/// at each corner as bright as the light reaching it.
///
/// - Red: full shadow (none of the light reaches any corner; for a beam, also outside its
///   pyramid).
/// - Yellow: a soft edge (some of the light at some corner).
/// - Cyan: all of the light, inside a beam's pyramid (its cone is worked out per pixel).
/// - Green: all of the light (the lit parts a polygon is split into).
/// - Magenta: a blurred caster's hard shadow (see `ShadowKind::Blurred`), which the
///   renderer blurs.
///
/// Pieces on polygons seen in mirrors are drawn dimmer.
fn draw_shadow_mesh(canvas: &mut ui::Canvas, geometry: &ViewGeometry) {
    let dim = |c: u32| (c >> 1) & 0x7F7F7F;
    for polygon in &geometry.polygons {
        let pieces = &geometry.shadow_pieces[polygon.first_shadow as usize..][..polygon.shadow_count as usize];
        for piece in pieces {
            let vertices =
                &geometry.shadow_vertices[piece.first_vertex as usize..][..piece.vertex_count as usize];
            if vertices.is_empty() {
                continue;
            }
            let (lo, hi) = vertices
                .iter()
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| (lo.min(v.light), hi.max(v.light)));
            let color = if piece.occluded {
                0xE0_40_E0
            } else if hi <= 0.0 {
                0xE0_40_40
            } else if lo < 1.0 {
                0xF0_D0_40
            } else if piece.beam.is_some() {
                0x40_E0_E0
            } else {
                0x40_C0_40
            };
            let color = if polygon.mirror.is_some() { dim(color) } else { color };
            for (i, a) in vertices.iter().enumerate() {
                let b = &vertices[(i + 1) % vertices.len()];
                canvas.line(a.x, a.y, b.x, b.y, color);
            }
            for v in vertices {
                let g = (v.light.clamp(0.0, 1.0) * 255.0) as u32;
                canvas.fill_centered(v.x, v.y, 3, g << 16 | g << 8 | g);
            }
        }
    }
    // The legend, bottom left.
    let scale = if canvas.height >= 600 { 2 } else { 1 };
    let line = ui::Canvas::line_height(scale);
    let entries = [("full shadow", 0xE0_40_40), ("soft edge", 0xF0_D0_40), ("beam, lit", 0x40_E0_E0), ("lit", 0x40_C0_40), ("blurred", 0xE0_40_E0)];
    let gap = ui::Canvas::text_width("  ", scale);
    let width = entries.iter().map(|(t, _)| ui::Canvas::text_width(t, scale) + gap).sum::<usize>() + gap;
    let y = canvas.height.saturating_sub(2 * line);
    canvas.shade(0, y.saturating_sub(line / 2), width, 2 * line, 90);
    let mut x = gap / 2;
    for (text, color) in entries {
        canvas.text(x, y, text, color, scale);
        x += ui::Canvas::text_width(text, scale) + gap;
    }
}

/// The editor's mouse and keys, while it is on and the menu is closed: the panels and icons
/// (clicks, the wheel, a list's keys), picking by mode (Shift adds; a box dragged; clicking
/// again in one place of a 2D view picks what's behind), dragging the selection in a 2D
/// view, cutting, and the editor's keys (`editor_keys`) for edits, views, undo and saving.
/// Returns whether the arrows were the editor's (Shift held, moving the selection), rather
/// than turning the view.
fn edit_input(app: &mut App, display: &Display) -> bool {
    use editor::{Field, Mode, Selection, ViewMode};
    // A menu of something no longer selected (its meta values, its lights) closes.
    app.editor.close_others_menus();
    use editor_keys::Action;
    use editor_panel::{Act, Typing};
    let (w, h) = (app.width as usize, app.height as usize);
    let down = |keys: &[Key]| keys.iter().any(|&k| display.key_down(k));
    let ctrl = down(&[Key::LeftCtrl, Key::RightCtrl, Key::LeftSuper, Key::RightSuper]);
    let shift = down(&[Key::LeftShift, Key::RightShift]);
    // Alt (Option): texture rows step finely.
    app.editor.fine = down(&[Key::LeftAlt, Key::RightAlt]);
    let keys = app.editor.keys.clone();
    let pressed = |a: Action| !ctrl && display.key_pressed(keys.key(a));
    let repeated = |a: Action| !ctrl && display.key_repeated(keys.key(a));
    let cursor = display.cursor_position();
    let laid = app.editor_layout();
    let over_ui = cursor.is_some_and(|c| app.editor.over_ui(&laid, c));
    let (clicked, right_clicked) = (display.mouse_clicked(MouseButton::Left), display.mouse_clicked(MouseButton::Right));
    let scroll = display.scroll();

    // Waiting for a key to bind (the gear menu): the first one pressed (Esc cancels).
    if let Some(action) = app.editor.rebinding {
        if let Some(key) = display.pressed_keys().into_iter().find(|&k| k != Key::Escape) {
            let said = app.editor.keys.bind(action, key);
            app.editor.rebinding = None;
            match app.editor.keys.save() {
                Ok(()) => app.editor.say(said),
                Err(e) => app.editor.warn(format!("{said} (not saved: {e})")),
            }
        }
        return true;
    }
    // A question: Left/Right choose, Enter answers (Esc: no), or a click.
    if let Some(confirm) = &mut app.editor.confirm {
        if display.key_pressed(Key::Left) || display.key_pressed(Key::Right) {
            confirm.choice = !confirm.choice;
        }
        let answer = if display.key_pressed(Key::Enter) {
            Some(confirm.choice)
        } else if clicked {
            cursor.and_then(|c| gui::under(&laid.widgets, c, false)).and_then(|w| match w.act {
                Some(Act::Confirm(yes)) => Some(yes),
                _ => None,
            })
        } else {
            None
        };
        if let Some(yes) = answer {
            run_act(app, Act::Confirm(yes), 1.0);
        }
        return true;
    }
    // The panels: a click does what's under it (a right click its other way), the wheel
    // steps what's under it.
    if let Some(at) = cursor.filter(|_| over_ui) {
        if (clicked || right_clicked)
            && let Some(act) = gui::under(&laid.widgets, at, false).and_then(|w| w.act.clone())
        {
            run_act(app, act, if right_clicked { -1.0 } else { 1.0 });
        }
        if scroll != 0.0
            && let Some(act) = gui::under(&laid.widgets, at, true).and_then(|w| w.wheel.clone())
        {
            run_act(app, act, scroll.signum());
        }
    }
    // A list's keys (the lights, the materials, the controls): Up/Down choose, Enter does,
    // while the pointer is over the panel (elsewhere the arrows are the view's).
    if !laid.list.is_empty() && over_ui {
        let n = laid.list.len();
        let state = &mut app.editor.list;
        let mut moved = false;
        if display.key_repeated(Key::Down) {
            state.cursor = Some(state.cursor.map_or(0, |k| (k + 1).min(n - 1)));
            moved = true;
        }
        if display.key_repeated(Key::Up) {
            state.cursor = Some(state.cursor.map_or(0, |k| k.saturating_sub(1)));
            moved = true;
        }
        if moved && let Some(k) = state.cursor {
            // Kept in view.
            if k < state.scroll {
                state.scroll = k;
            } else if k >= state.scroll + laid.shown {
                state.scroll = k + 1 - laid.shown;
            }
        }
        if display.key_pressed(Key::Enter)
            && let Some(act) = app.editor.list.cursor.and_then(|k| laid.list.get(k).cloned())
        {
            run_act(app, act, 1.0);
        }
        if moved || display.key_pressed(Key::Enter) {
            return true;
        }
    }

    // Views: the six along the axes and 3D, cycling (F6), turning a 2D view (the arrows,
    // without Shift).
    let views = [
        (Action::ViewTop, wire::Axis::TOP),
        (Action::ViewBottom, wire::Axis::BOTTOM),
        (Action::ViewFront, wire::Axis::FRONT),
        (Action::ViewBack, wire::Axis::BACK),
        (Action::ViewLeft, wire::Axis::LEFT),
        (Action::ViewRight, wire::Axis::RIGHT),
    ];
    let mut view = app.editor.view;
    for (action, axis) in views {
        if pressed(action) {
            view = ViewMode::Ortho(axis);
        }
    }
    if pressed(Action::View3d) {
        view = ViewMode::Perspective;
    }
    if display.key_pressed(Key::F6) {
        view = view.next();
    }
    if view != app.editor.view {
        if app.editor.view == ViewMode::Perspective {
            app.editor.ortho_center = app.camera.position;
        }
        app.editor.view = view;
        app.editor.hover = None;
        app.editor.face_cut = None;
        app.editor.click_through = None;
    }
    let two_d = app.editor.view != ViewMode::Perspective;
    if two_d && !shift && let ViewMode::Ortho(axis) = app.editor.view {
        let step = app.editor.keys.turn_step;
        let turns = [
            (Action::TurnLeft, (-step, 0.0)),
            (Action::TurnRight, (step, 0.0)),
            (Action::TurnUp, (0.0, step)),
            (Action::TurnDown, (0.0, -step)),
        ];
        for (action, (yaw, pitch)) in turns {
            if repeated(action) {
                app.editor.view = ViewMode::Ortho(axis.turned(yaw, pitch));
            }
        }
    }
    if pressed(Action::Wire) {
        app.editor.wire = !app.editor.wire;
    }
    if pressed(Action::Openings) {
        app.editor.openings = !app.editor.openings;
        app.editor.say(if app.editor.openings { "clicks in 3D pick openings too" } else { "clicks in 3D pick what's drawn" });
    }
    if pressed(Action::Find) {
        app.editor.menus = vec![editor_panel::Menu::World];
        app.editor.typing = Some((Typing::Find, String::new()));
    }
    if pressed(Action::ReloadScripts) {
        app.restart_scripts();
    }
    if app.editor.model.is_none() {
        for (action, mode) in [(Action::SectorMode, Mode::Sector), (Action::FaceMode, Mode::Face), (Action::VertexMode, Mode::Vertex)] {
            if pressed(action) {
                app.editor.set_mode(mode);
            }
        }
    }

    let ortho = app.editor.ortho(w, h);
    let camera = app.camera.view();
    let projection = match &ortho {
        Some(o) => wire::Projection::Ortho(o),
        None => wire::Projection::Perspective(&camera),
    };
    app.editor.anchor = match &ortho {
        Some(o) => o.center,
        None => app.camera.position + app.camera.forward() * 3.0,
    };
    // Where a cut's end would go (and its preview runs to): on the grid, or with Ctrl
    // (Cmd) on the nearest vertex.
    app.editor.pointer = match (&ortho, cursor) {
        (Some(o), Some((x, y))) => Some(app.editor.cut_snap(o, glam::Vec2::new(x, y), ctrl)),
        _ => None,
    };
    if app.editor.model.is_some() {
        model_input(app, display, &projection, ortho.is_some(), cursor, over_ui, (ctrl, shift));
        return false;
    }

    // What the pointer is over, by mode.
    let at = cursor.map(|(x, y)| glam::Vec2::new(x, y));
    let candidates: Vec<Selection> = match at {
        Some(at) if !over_ui => {
            let vertex = (app.editor.mode == Mode::Vertex).then(|| app.editor.pick_vertex(&projection, at)).flatten();
            let marker = app.editor.pick_marker(&projection, at);
            if let Some(v) = vertex.or(marker) {
                vec![v]
            } else if let Some(o) = &ortho {
                app.editor.pick_2d_all(o, &app.world, at)
            } else {
                let drawn = app.geometry.pick(at.x, at.y);
                let mut found: Vec<Selection> = Vec::new();
                // Openings aren't drawn: with them on, the nearest along the ray if it's before what's drawn.
                let ray = screen_ray(&app.camera.view(), at.x, at.y);
                let opening = app.editor.openings.then(|| app.editor.pick_opening(app.camera.position, ray)).flatten();
                let depth = |t: f32| t * ray.dot(app.camera.forward());
                match (drawn, opening) {
                    (Some((_, w_near)), Some((o, t))) if depth(t) < 1.0 / w_near.max(1e-6) => found.push(Selection::Surface(o)),
                    (None, Some((o, _))) => found.push(Selection::Surface(o)),
                    _ => {}
                }
                if found.is_empty()
                    && let Some(s) = drawn.and_then(|(source, _)| app.editor.selection_of(source))
                {
                    found.push(s);
                }
                found.into_iter().map(|s| app.editor.in_mode(s)).collect()
            }
        }
        _ => Vec::new(),
    };
    // Clicking again in one place (of a 2D view) goes one deeper, until a 3 s pause.
    let depth = match (app.editor.click_through, at) {
        (Some((place, when, k)), Some(at)) if place.distance(at) < 4.0 && when.elapsed() < Duration::from_secs(3) => k,
        _ => 0,
    };
    let under = |k: usize| (!candidates.is_empty()).then(|| candidates[k % candidates.len()]);
    app.editor.hover = under(depth);

    // The left button on the view: a cut (C pressed), the second face of a pick, dragging
    // what's selected (2D), or a box.
    if !over_ui && let (Some(at), Some(world_at)) = (at, app.editor.pointer) {
        let cutting = app.editor.cutting.is_some() && ortho.is_some();
        if clicked {
            if cutting {
                app.editor.face_cut = Some(editor::FaceCut { from: world_at, to: world_at, pressed: at });
            } else if app.editor.picking.is_some() {
                app.edit(Field::Picked, 1.0);
            } else if let Some(o) = &ortho
                && candidates.iter().any(|&c| app.editor.is_selected(c))
                && !shift
            {
                let from = o.to_world(at.x, at.y);
                let before = app.editor.begin();
                app.editor.dragging = Some(editor::Drag { from, moved: glam::Vec3::ZERO, before });
            } else {
                app.editor.boxing = Some((at, at));
            }
        }
    } else if !over_ui && clicked && app.editor.picking.is_some() {
        app.edit(Field::Picked, 1.0);
    } else if !over_ui && clicked && app.editor.cutting.is_some() {
        app.editor.say("cut in a 2D view (1-6)");
    } else if !over_ui && clicked && let Some(at) = at {
        app.editor.boxing = Some((at, at));
    }
    let held = display.mouse_down(MouseButton::Left);
    // A cut: dragged, or two clicks.
    if let (Some(cut), Some(p), Some(at)) = (&mut app.editor.face_cut, app.editor.pointer, at) {
        if held {
            cut.to = p;
        } else {
            let dragged = cut.pressed.distance(at) > 4.0;
            let (from, to) = (cut.from, cut.to);
            app.editor.face_cut = None;
            if dragged {
                app.editor.cutting = Some(vec![from, to]);
                app.cut();
            } else if app.editor.cut_point(from) {
                app.cut();
            }
        }
    }
    // Dragging the selection: along the screen's axes, on the grid.
    if let (Some(drag), Some(o), Some(at)) = (&app.editor.dragging, &ortho, at) {
        let step = app.editor.step();
        let (right, up) = o.axis.basis();
        let d = o.to_world(at.x, at.y) - drag.from;
        let snapped = |v: f32| (v / step).round() * step;
        let target = right * snapped(d.dot(right)) + up * snapped(d.dot(up));
        let moved = drag.moved;
        if target != moved {
            app.drag_to(target - moved);
            if let Some(drag) = &mut app.editor.dragging {
                drag.moved = target;
            }
        }
        if !held {
            let drag = app.editor.dragging.take().unwrap();
            if drag.moved != glam::Vec3::ZERO {
                let what = format!("moved by {} m", moose_assets::number(drag.moved.length()));
                app.editor.commit(drag.before, &what);
            } else {
                // Not moved: a click (on what's selected: just it, or one deeper).
                let hit = under(depth);
                app.editor.click(hit, false);
                app.editor.click_through = hit.is_some().then(|| (at, Instant::now(), depth + 1));
            }
        }
    }
    // A box: let go, it selects what's in it; not dragged, it was a click.
    if let (Some((from, _)), Some(at)) = (app.editor.boxing, at) {
        if held {
            app.editor.boxing = Some((from, at));
        } else {
            app.editor.boxing = None;
            if from.distance(at) <= 4.0 {
                let hit = under(depth);
                app.editor.click(hit, shift);
                app.editor.click_through = (ortho.is_some() && hit.is_some()).then(|| (at, Instant::now(), depth + 1));
            } else {
                let found = app.boxed(from, at, &projection, ortho.is_some());
                let k = found.len();
                app.editor.select_all(found, shift);
                app.editor.say(format!("{k} in the box"));
            }
        }
    }
    // Choosing the face to stitch from, a right click stitches mirrored (rather than
    // starting to look around).
    if right_clicked && !over_ui && cursor.is_some() && app.editor.picking.is_some() {
        app.edit(Field::PickedMirrored, 1.0);
    }
    // A 2D view zooms about the pointer.
    if scroll != 0.0
        && !over_ui
        && let (Some(o), Some((x, y))) = (&ortho, cursor)
    {
        let before = o.to_world(x, y);
        app.editor.ortho_scale = (app.editor.ortho_scale * 1.25f32.powf(scroll)).clamp(2.0, 2000.0);
        let after = app.editor.ortho(w, h).unwrap().to_world(x, y);
        app.editor.ortho_center += before - after;
    }
    if ctrl {
        if display.key_pressed(Key::Z) {
            app.travel(shift);
        }
        if display.key_pressed(Key::Y) {
            app.travel(true);
        }
        if display.key_pressed(Key::S) {
            match &app.editor.broken {
                // Saved like this, it won't open again until it's mended by hand: asked.
                Some(why) => {
                    let text = format!("It won't load ({}). Save anyway?", why.chars().take(48).collect::<String>());
                    app.editor.confirm = Some(editor_panel::Confirm { text, yes: Act::Save, choice: false });
                }
                None => {
                    app.save_level();
                }
            }
        }
        if display.key_pressed(Key::D) {
            app.edit(Field::Duplicate, 1.0);
        }
        if display.key_pressed(Key::C) {
            app.editor.copy();
        }
        if display.key_pressed(Key::V) {
            app.edit(Field::Paste, 1.0);
        }
        // Camera places: Ctrl+Shift+1-4 keeps one, Ctrl+1-4 goes back to it.
        for (k, key) in [Key::Key1, Key::Key2, Key::Key3, Key::Key4].into_iter().enumerate() {
            if !display.key_pressed(key) {
                continue;
            }
            if shift {
                let c = &app.camera;
                app.editor.bookmarks[k] = Some((c.position, c.yaw, c.pitch));
                app.editor.say(format!("bookmark {}: here", k + 1));
            } else if let Some((position, yaw, pitch)) = app.editor.bookmarks[k]
                && let Some(sector) = app.world.find_sector(position)
            {
                let c = &mut app.camera;
                (c.position, c.sector, c.yaw, c.pitch) = (position, sector, yaw, pitch);
                app.editor.ortho_center = position;
            }
        }
        return false;
    }
    if pressed(Action::Grid) {
        app.editor.step = (app.editor.step + 1) % editor::STEPS.len();
        let step = app.editor.step();
        app.editor.say(format!("grid {} m", moose_assets::number(step)));
    }
    // What the selection's keys do.
    match app.editor.selection {
        Some(Selection::Sector(_)) => {
            if pressed(Action::Cleave) {
                app.edit(Field::Cleave, 1.0);
            }
            if pressed(Action::MergeSectors) {
                let multi = app.editor.selected_sectors().len() > 1;
                app.edit(if multi { Field::MergeSelected } else { Field::MergeSector }, 1.0);
            }
            if pressed(Action::DeleteSector) {
                run_act(app, Act::Delete, 1.0);
            }
        }
        Some(Selection::Surface(_)) => {
            if pressed(Action::CutFace) {
                app.edit(Field::Cleave, 1.0);
            }
            if pressed(Action::Extrude) {
                app.edit(Field::Extrude, 1.0);
            }
            if pressed(Action::MergeFaces) {
                // Several selected: the ones that merge; one: then click the other.
                let multi = app.editor.selected_faces().len() > 1;
                app.edit(if multi { Field::MergeSelectedFaces } else { Field::Merge }, 1.0);
            }
            if pressed(Action::OpenToMatch) {
                app.edit(Field::Adjoin, 1.0);
            }
        }
        Some(Selection::Entity(_)) => {
            if pressed(Action::MeshEditor) {
                app.edit(Field::EditModel, 1.0);
            }
            if pressed(Action::DeleteEntity) {
                run_act(app, Act::Delete, 1.0);
            }
        }
        Some(Selection::Light(_)) if pressed(Action::DeleteLight) => run_act(app, Act::Delete, 1.0),
        _ => {}
    }
    if (display.key_pressed(Key::Delete) || display.key_pressed(Key::Backspace)) && app.editor.selection.is_some() {
        run_act(app, Act::Delete, 1.0);
    }
    if let Some(Selection::Surface(_)) = app.editor.selection {
        for (key, dir) in [(Key::PageUp, 1.0), (Key::PageDown, -1.0)] {
            if display.key_repeated(key) {
                app.edit(Field::Push, dir);
            }
        }
    }
    if !matches!(
        app.editor.selection,
        Some(Selection::Entity(_) | Selection::Vertex(_) | Selection::Light(_) | Selection::Sector(_))
    ) {
        return false;
    }
    // The arrows look around (3D) or turn the view (2D); with Shift they move the
    // selection. PgUp/PgDn and [ ] move and turn it either way.
    // Along the screen's axes in a 2D view; in the 3D view, along the world axes nearest
    // the view's forward and right.
    let axis_field = |v: glam::Vec3| {
        let a = v.abs();
        if a.x >= a.y && a.x >= a.z {
            (Field::X, v.x.signum())
        } else if a.y >= a.z {
            (Field::Y, v.y.signum())
        } else {
            (Field::Z, v.z.signum())
        }
    };
    let (forward, right) = match &ortho {
        Some(o) => {
            let (right, up) = o.axis.basis();
            (axis_field(up), axis_field(right))
        }
        None => {
            let f = app.camera.forward();
            (axis_field(glam::Vec3::new(f.x, 0.0, f.z)), axis_field(glam::Vec3::new(-f.z, 0.0, f.x)))
        }
    };
    let moves = [
        (Key::Up, forward),
        (Key::Down, (forward.0, -forward.1)),
        (Key::Right, right),
        (Key::Left, (right.0, -right.1)),
        (Key::PageUp, (Field::Y, 1.0)),
        (Key::PageDown, (Field::Y, -1.0)),
        (Key::LeftBracket, (Field::Yaw, 1.0)),
        (Key::RightBracket, (Field::Yaw, -1.0)),
    ];
    let arrow = |key: Key| matches!(key, Key::Up | Key::Down | Key::Left | Key::Right);
    for (key, (field, dir)) in moves {
        if (shift || !arrow(key)) && display.key_repeated(key) {
            app.edit(field, dir);
        }
    }
    // The arrows were the selection's only with Shift.
    shift
}

/// The material editor's mouse and keys (see `material_screen`): clicks and the wheel on
/// what's under the pointer; typing; Up/Down and Enter in its list (the material's rows, or
/// the picker's choices), Left/Right stepping a row.
fn material_input(app: &mut App, display: &Display) {
    use material_screen::{MAct, Typing};
    let materials = app.material_list();
    let textures = material_edit::texture_choices(&app.assets.root().join("textures"));
    let known = app.known();
    let screen = app.material_screen.as_ref().unwrap();
    let ctx = material_screen::Ctx {
        materials: &materials,
        draft: app.material.as_ref(),
        known: &known,
        textures: &textures,
        width: app.width as usize,
        height: app.height as usize,
    };
    let laid = screen.layout(&ctx);
    let cursor = display.cursor_position();
    let (clicked, right) = (display.mouse_clicked(MouseButton::Left), display.mouse_clicked(MouseButton::Right));
    if let Some(at) = cursor {
        if (clicked || right)
            && let Some(act) = gui::under(&laid.widgets, at, false).and_then(|w| w.act.clone())
        {
            // A click on Back (the picker's, or the editor's) while typing drops the text, as
            // Esc does; a click on a line to type into types there instead.
            if matches!(act, MAct::PickerBack | MAct::Close | MAct::Search | MAct::PickerSearch | MAct::Row(_))
                && let Some(screen) = app.material_screen.as_mut()
            {
                screen.typing = None;
            }
            run_mact(app, act, if right { -1 } else { 1 }, &textures);
        }
        let scroll = display.scroll();
        if scroll != 0.0
            && let Some(act) = gui::under(&laid.widgets, at, true).and_then(|w| w.wheel.clone())
        {
            run_mact(app, act, scroll.signum() as i32, &textures);
        }
    }
    // A click may have closed it (< Editor).
    let Some(screen) = app.material_screen.as_mut() else {
        return;
    };
    // Typing: the keys are the text's.
    if let Some((typing, text)) = &mut screen.typing {
        text.push_str(display.text());
        if display.key_repeated(Key::Backspace) {
            text.pop();
        }
        match typing {
            Typing::Search => (screen.search, screen.list) = (text.clone(), Default::default()),
            Typing::PickerSearch => (screen.picker_search, screen.picker_list) = (text.clone(), Default::default()),
            Typing::Row(_) => {}
        }
        if display.key_pressed(Key::Enter) {
            let (typing, text) = screen.typing.take().unwrap();
            if let Typing::Row(row) = typing {
                let names = app.materials.names().to_vec();
                if let Some(draft) = &mut app.material {
                    let said = draft.typed(row, &text, &names);
                    draft.status = Some(material_status(said)).filter(|s| !s.is_empty());
                }
            }
        }
        return;
    }
    // The list's keys.
    let n = laid.keys_list.len();
    let state = if screen.picker.is_some() { &mut screen.picker_list } else { &mut screen.rows };
    if n > 0 {
        if display.key_repeated(Key::Down) {
            state.cursor = Some(state.cursor.map_or(0, |k| (k + 1).min(n - 1)));
        }
        if display.key_repeated(Key::Up) {
            state.cursor = Some(state.cursor.map_or(0, |k| k.saturating_sub(1)));
        }
        // Kept in view (the rows a page at most).
        if let Some(k) = state.cursor {
            state.scroll = state.scroll.min(k);
            let page = (app.height as usize / ui::Canvas::line_height(editor_panel::scale_for(app.height as usize))).saturating_sub(5).max(1);
            if k >= state.scroll + page {
                state.scroll = k + 1 - page;
            }
        }
    }
    let at = state.cursor.and_then(|k| laid.keys_list.get(k).cloned());
    if let Some(act) = at {
        if display.key_pressed(Key::Enter) {
            // Enter on a picker's choice takes it.
            let take = matches!(act, MAct::Pick(_));
            run_mact(app, act, 1, &textures);
            if take {
                run_mact(app, MAct::Select, 1, &textures);
            }
        } else if let MAct::Row(row) = act {
            for (key, dir) in [(Key::Left, -1), (Key::Right, 1)] {
                if display.key_repeated(key) {
                    run_mact(app, MAct::Step(row), dir, &textures);
                }
            }
        }
    }
}

/// Does what the material editor's widget does (`dir`: 1 for a click, -1 for a right
/// click, the wheel's way).
fn run_mact(app: &mut App, act: material_screen::MAct, dir: i32, textures: &[String]) {
    use material_edit::Row;
    use material_screen::{MAct, Picker, Typing};
    let Some(screen) = app.material_screen.as_mut() else {
        return;
    };
    let scroll = |list: &mut editor_panel::ListState| {
        list.scroll = if dir > 0 { list.scroll.saturating_sub(3) } else { list.scroll + 3 };
    };
    match act {
        MAct::Close => app.material_screen = None,
        MAct::New => {
            app.material = Some(material_edit::Draft::new_material(&app.assets.root().join("materials"), app.materials.names()));
            (screen.picker, screen.rows) = (None, Default::default());
        }
        MAct::Open(id) => {
            (screen.picker, screen.rows) = (None, Default::default());
            app.material = Some(app.material_draft(id));
        }
        MAct::Search => screen.typing = Some((Typing::Search, screen.search.clone())),
        MAct::PickerSearch => screen.typing = Some((Typing::PickerSearch, screen.picker_search.clone())),
        MAct::ScrollMaterials => scroll(&mut screen.list),
        MAct::ScrollPicker => scroll(&mut screen.picker_list),
        MAct::ScrollRows => scroll(&mut screen.rows),
        MAct::PickerBack => screen.picker = None,
        MAct::Pick(choice) => screen.pick = Some(choice),
        MAct::Select => {
            let (Some(picker), Some(pick)) = (screen.picker, screen.pick.clone()) else {
                return;
            };
            screen.picker = None;
            let names = app.materials.names().to_vec();
            if let Some(draft) = &mut app.material {
                let said = match picker {
                    Picker::Shader => {
                        draft.def.shader = pick.clone();
                        Ok(format!("shader {pick}"))
                    }
                    Picker::Texture(k) => {
                        draft.typed(Row::Texture(k), if pick == "none" { "" } else { &pick }, &names).map(|_| format!("texture {k}: {pick}"))
                    }
                };
                draft.status = Some(material_status(said));
            }
        }
        MAct::Step(row) => {
            if let Some(draft) = &mut app.material {
                draft.status = draft.step(row, dir, textures).err().map(|e| material_status(Err(e)));
            }
        }
        MAct::Row(row) => {
            let Some(draft) = &mut app.material else {
                return;
            };
            match row {
                Row::Shader => {
                    (screen.picker, screen.pick) = (Some(Picker::Shader), Some(draft.def.shader.clone()));
                    (screen.picker_search, screen.picker_list) = (String::new(), Default::default());
                }
                Row::Texture(k) => {
                    let now = draft.def.textures[k as usize].as_ref().map_or("none".to_string(), |t| t.to_text());
                    (screen.picker, screen.pick) = (Some(Picker::Texture(k)), Some(now));
                    (screen.picker_search, screen.picker_list) = (String::new(), Default::default());
                }
                Row::Sampler(_) | Row::Source(_) => draft.status = draft.step(row, dir, textures).err().map(|e| material_status(Err(e))),
                Row::Save => {
                    let said = app.save_material();
                    if let Some(draft) = &mut app.material {
                        draft.status = Some(material_status(said));
                    }
                }
                _ => {
                    if let Some(text) = draft.typing(row) {
                        screen.typing = Some((Typing::Row(row), text));
                    }
                }
            }
        }
    }
}

/// Does what a panel's widget does (`dir`: the wheel's way, or 1 for a click and -1 for a
/// right click).
fn run_act(app: &mut App, act: editor_panel::Act, dir: f32) {
    use editor::Field;
    use editor_panel::{Act, Confirm, Typing};
    let e = &mut app.editor;
    let fresh_list = |e: &mut editor::Editor| {
        e.list = Default::default();
        e.search.clear();
        if matches!(e.typing, Some((Typing::Search, _))) {
            e.typing = None;
        }
    };
    match act {
        Act::Edit(field) => app.edit(field, dir),
        Act::Type(field) => {
            e.typing = Some((Typing::Number(field), String::new()));
            e.say("type a number: Enter sets it, Esc drops it");
        }
        Act::Open(menu) => {
            e.menus.push(menu);
            fresh_list(e);
            if menu == editor_panel::Menu::Materials {
                e.material_pick = e
                    .selection
                    .and_then(|s| if let editor::Selection::Surface(f) = s { Some(f) } else { None })
                    .and_then(|f| e.doc.surfaces[f].options.iter().find_map(|o| o.strip_prefix("material=")).map(String::from));
            }
        }
        Act::Icon(menu) => {
            if e.menus.first() == Some(&menu) {
                e.menus.clear();
            } else {
                e.menus = vec![menu];
            }
            fresh_list(e);
        }
        Act::MaterialEditor => app.open_material_screen(),
        Act::Back => {
            e.menus.pop();
            fresh_list(e);
        }
        Act::Mode(mode) => e.set_mode(mode),
        Act::PickMaterial(name) => e.material_pick = Some(name),
        Act::Add(field) => {
            (e.selection, e.multi) = (None, Vec::new());
            app.edit(field, 1.0);
        }
        Act::AddModel(k) => {
            if let Some(model) = app.models.get(k).cloned() {
                app.edit_with(move |e, world| e.add_prop(&model, world));
            }
        }
        Act::Rebind(action) => {
            e.rebinding = Some(action);
            e.say(format!("press the key for {}", action.label()));
        }
        Act::TurnStep => {
            let steps = editor_keys::TURN_STEPS;
            let k = steps.iter().position(|&s| s == e.keys.turn_step).unwrap_or(3) as i32;
            e.keys.turn_step = steps[(k + dir.signum() as i32).rem_euclid(steps.len() as i32) as usize];
            let said = format!("2D views turn {}° a press", e.keys.turn_step);
            match e.keys.save() {
                Ok(()) => e.say(said),
                Err(err) => e.say(format!("{said} (not saved: {err})")),
            }
        }
        Act::MetaAdd => {
            let owner = meta_owner(e);
            let taken: Vec<String> = e.meta_values(owner).into_iter().map(|(k, _)| k).collect();
            let key = (1..).map(|n| if n == 1 { "key".to_string() } else { format!("key_{n}") }).find(|k| !taken.contains(k)).unwrap();
            let k = taken.len();
            app.edit_with(move |e, _| e.set_meta(owner, None, Some(&key), Some("0")));
            let e = &mut app.editor;
            e.typing = Some((Typing::MetaKey(k), e.typing_start(Typing::MetaKey(k))));
        }
        Act::MetaKey(k) => e.typing = Some((Typing::MetaKey(k), e.typing_start(Typing::MetaKey(k)))),
        Act::MetaValue(k) => e.typing = Some((Typing::MetaValue(k), e.typing_start(Typing::MetaValue(k)))),
        Act::MetaRemove(k) => {
            let owner = meta_owner(e);
            app.edit_with(move |e, _| e.set_meta(owner, Some(k), None, None));
        }
        Act::Search => e.typing = Some((Typing::Search, e.search.clone())),
        Act::Find => e.typing = Some((Typing::Find, String::new())),
        Act::Scroll => {
            // The wheel up scrolls up.
            let list = &mut e.list;
            list.scroll = if dir > 0.0 { list.scroll.saturating_sub(3) } else { list.scroll + 3 };
        }
        Act::Confirm(yes) => {
            if let Some(confirm) = e.confirm.take()
                && yes
            {
                run_act(app, confirm.yes, 1.0);
            }
        }
        Act::Delete => {
            let selected = e.selected();
            let what = match selected.len() {
                0 => return,
                1 => editor_panel::describe(selected[0]),
                k => format!("{k} things"),
            };
            e.confirm = Some(Confirm { text: format!("Delete {what}?"), yes: Act::Edit(Field::Delete), choice: true });
        }
        Act::GoTo(selection) => app.go_to(selection),
        Act::Save => {
            app.save_level();
        }
    }
}

/// Whose meta values the top menu shows.
fn meta_owner(e: &editor::Editor) -> editor_panel::Owner {
    match e.menus.last() {
        Some(editor_panel::Menu::Meta(owner)) => *owner,
        _ => editor_panel::Owner::Level,
    }
}

/// The mesh editor's mouse and keys (see [`edit_input`], which has its panel): picking the
/// model's polygons in the 3D view, its keys, undo and saving.
fn model_input(
    app: &mut App,
    display: &Display,
    projection: &wire::Projection,
    two_d: bool,
    cursor: Option<(f32, f32)>,
    over_ui: bool,
    (ctrl, shift): (bool, bool),
) {
    use editor::Field;
    use editor_keys::Action;
    let model = app.editor.model.as_ref().unwrap();
    let hover = match cursor {
        Some((x, y)) if !over_ui && !two_d => {
            if model.proxies {
                model.pick_proxy(projection, app.camera.position, glam::Vec2::new(x, y), &app.world, &app.assets)
            } else {
                app.geometry.pick(x, y).and_then(|(source, _)| match source {
                    PolygonSource::Entity { entity, polygon } if entity as usize == model.entity => {
                        Some(polygon as usize)
                    }
                    _ => None,
                })
            }
        }
        _ => None,
    };
    app.editor.model.as_mut().unwrap().hover = hover;
    if display.mouse_clicked(MouseButton::Left) && !over_ui {
        if two_d {
            app.editor.say("pick the model's polygons in the 3D view (7)");
        } else if cursor.is_some() {
            app.editor.model.as_mut().unwrap().polygon = hover;
        }
    }
    if ctrl {
        if display.key_pressed(Key::Z) {
            app.travel(shift);
        }
        if display.key_pressed(Key::Y) {
            app.travel(true);
        }
        if display.key_pressed(Key::S) {
            app.save_model();
        }
        return;
    }
    let keys = &app.editor.keys;
    let (proxies, leave, delete) =
        (keys.key(Action::PickProxies), keys.key(Action::LeaveMesh), keys.key(Action::DeletePolygon));
    if display.key_pressed(proxies) {
        app.edit(Field::PickProxies, 1.0);
    }
    if display.key_pressed(leave) {
        app.edit(Field::EditModel, 1.0);
    }
    if display.key_pressed(delete) || display.key_pressed(Key::Delete) || display.key_pressed(Key::Backspace) {
        app.edit(Field::Delete, 1.0);
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

/// Swaps `app` for a new one on `level` (its file, or `src` for a new level not saved
/// yet), with this one's settings.
fn switch_level(
    app: &mut App,
    options: &mut Options,
    level: String,
    src: Option<String>,
    display: &mut Display,
) -> Result<(), String> {
    let mut next = options.clone();
    next.level = level;
    (next.at, next.lock_flashlight, next.flashlight_at) = (None, None, None);
    let mut loaded = App::open(&next, src)?;
    loaded.settings = Settings {
        flashlight_lock: None,
        ..app.settings
    };
    loaded.renderer.config = app.renderer.config;
    loaded.geometry.config = app.geometry.config;
    loaded.start_size = app.start_size;
    loaded.set_size(app.width, app.height);
    // The sound device goes on to the new level; the old level's sounds stop.
    std::mem::swap(&mut loaded.audio, &mut app.audio);
    loaded.audio.stop_all();
    *app = loaded;
    *options = next;
    display.set_title(&format!("Moose - {}", app.world.name));
    Ok(())
}

/// Starts a new level named `name` (its file `name.mmp` in assets/levels, written when it
/// is saved): one room of the default material (see `editor::new_level_doc`).
fn new_level(app: &mut App, options: &mut Options, name: &str, display: &mut Display) -> Result<(), String> {
    let name = name.trim().trim_end_matches(".mmp");
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-')) {
        return Err("a level's name is letters, digits, '_' and '-'".into());
    }
    let file = format!("{name}.mmp");
    if app.assets.root().join("levels").join(&file).exists() {
        return Err(format!("there is already a level {file}"));
    }
    let src = editor::new_level_doc(name)?.to_text();
    switch_level(app, options, file.clone(), Some(src), display)?;
    app.toast = Some((format!("new level {file}: not saved yet (Levels > Save level)"), Instant::now()));
    Ok(())
}

fn run() -> Result<(), String> {
    let mut options = parse_args()?;
    let mut app = App::new(&options)?;
    if let Some(at) = options.lock_flashlight {
        // The flashlight locked where it would be on a player standing there.
        let camera = app.camera.clone();
        app.place_camera(at, "--lock-flashlight")?;
        app.settings.flashlight_lock = Some(app.mount());
        app.camera = camera;
    }
    if let Some([x, y, z, dx, dy, dz]) = options.flashlight_at {
        let position = Vec3::new(x, y, z);
        let sector = app
            .world
            .find_sector(position)
            .ok_or("--flashlight-at is outside the level")?;
        app.settings.flashlight_lock = Some((sector, position, Vec3::new(dx, dy, dz).normalize()));
    }

    app.editor.on = options.edit;
    (app.editor.view, app.editor.wire) = (options.view, options.wire);
    if let Some(zoom) = options.zoom {
        app.editor.ortho_scale = zoom;
    }
    if let Some(name) = &options.select {
        let index = |n: &str| n.parse::<usize>().map_err(|_| "bad --select".to_string());
        app.editor.selection = Some(match name.split_once(':') {
            Some(("surface", n)) => editor::Selection::Surface(index(n)?),
            Some(("sector", n)) => editor::Selection::Sector(index(n)?),
            Some(("vertex", n)) => editor::Selection::Vertex(index(n)?),
            Some(("light", n)) => editor::Selection::Light(index(n)?),
            _ => editor::Selection::Entity(
                app.editor
                    .doc
                    .entities
                    .iter()
                    .position(|e| &e.name == name)
                    .ok_or(format!("--select: no entity '{name}'"))?,
            ),
        });
    }
    if let Some(mode) = &options.mode {
        app.editor.set_mode(match mode.as_str() {
            "sector" => editor::Mode::Sector,
            "face" => editor::Mode::Face,
            "vertex" => editor::Mode::Vertex,
            _ => return Err("--mode is sector, face or vertex".into()),
        });
    }
    if let Some(selection) = app.editor.selection {
        // In its mode (a vertex: with the faces it's a corner of).
        app.editor.selection = None;
        app.go_to_quietly(selection);
    }
    if let Some(panel) = options.panel.clone() {
        use editor_panel::{Menu, Owner};
        if let Some(rest) = panel.strip_prefix("material-editor") {
            // The material editor (with `:shader` or `:texture`, its picker open).
            app.open_material_screen();
            if rest == ":shader" || rest == ":texture" {
                let row = if rest == ":shader" { material_edit::Row::Shader } else { material_edit::Row::Texture(0) };
                let textures = material_edit::texture_choices(&app.assets.root().join("textures"));
                run_mact(&mut app, material_screen::MAct::Row(row), 1, &textures);
            }
        } else {
            let e = &app.editor;
            let owner = match e.selection {
                Some(editor::Selection::Sector(s)) => Owner::Sector(s),
                Some(editor::Selection::Surface(f)) => Owner::Surface(f),
                _ => Owner::Level,
            };
            let excluder = match e.selection {
                Some(editor::Selection::Sector(s)) => Some((editor::Excluder::Sector, s)),
                Some(editor::Selection::Surface(f)) => Some((editor::Excluder::Surface, f)),
                Some(editor::Selection::Entity(k)) => Some((editor::Excluder::Entity, k)),
                _ => None,
            };
            let menu = match panel.as_str() {
                "add" => Menu::Add,
                "world" => Menu::World,
                "controls" => Menu::Controls,
                "meta" => Menu::Meta(owner),
                "materials" => Menu::Materials,
                "lights" => excluder.map(|(t, i)| Menu::Lights(t, i)).ok_or("--panel lights: select a face, sector or entity")?,
                _ => return Err("--panel is add, world, controls, lights, meta, materials or material-editor[:shader|:texture]".into()),
            };
            run_act(&mut app, editor_panel::Act::Open(menu), 1.0);
        }
    }
    if let Some(polygon) = options.edit_model {
        app.edit(editor::Field::EditModel, 1.0);
        let model = app.editor.model.as_mut().ok_or("--edit-model: select an entity with a .mmdl model")?;
        model.polygon = polygon;
    }
    if let Some(path) = &options.screenshot {
        if let Some(file) = &options.views {
            app.set_time(options.time);
            let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
            for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
                println!("view {line}");
                std::io::Write::flush(&mut std::io::stdout()).ok();
                match app.place_camera(pose(line, "--views")?, "--views") {
                    Ok(()) => drop(app.frame()?),
                    Err(e) => println!("skipped: {e}"),
                }
            }
        }
        if let Some(at) = options.at {
            app.place_camera(at, "--at")?;
        }
        app.editor.ortho_center = app.camera.position;
        app.set_time(options.time);
        app.finish_probes()?;
        let (view_ms, raster_ms) = app.frame()?;
        if options.bench > 0 {
            let (mut view, mut raster, mut post, mut probes) = (0.0, 0.0, 0.0, 0.0);
            for _ in 0..options.bench {
                let (v, r) = app.frame()?;
                (view, raster, post, probes) = (view + v, raster + r, post + app.post_ms, probes + app.probe_ms);
            }
            let n = options.bench as f64;
            println!(
                "{} frames: view {:.3} ms, raster {:.3} ms, post {:.3} ms, probes {:.3} ms on average",
                options.bench,
                view / n,
                raster / n,
                post / n,
                probes / n
            );
        }
        let hud = app.settings.hud.then(|| app.hud(0.0, view_ms, raster_ms, 0.0));
        if options.menu == Some(Page::Material) {
            app.material = Some(material_edit::Draft::new_material(
                &app.assets.root().join("materials"),
                app.materials.names(),
            ));
        }
        draw_ui(&mut app, options.menu.map(|page| (page, 0)), None, None, hud, options.menu.is_some_and(|p| p != Page::Main), None);
        app.save_png(Path::new(path))?;
        println!(
            "wrote {path} ({}x{}): view {view_ms:.3} ms, raster {raster_ms:.3} ms",
            app.width, app.height
        );
        return Ok(());
    }

    // The frame cap (the Rendering page's setting); `--fps 0` starts uncapped with the
    // default cap to switch to.
    let title = format!("Moose - {}", app.world.name);
    let s = &app.settings;
    let mut display =
        Display::open(&title, app.width, app.height, if s.capped { s.cap } else { 0 })?;
    if !options.no_sound {
        app.audio = Audio::open();
        match (app.audio.device(), app.audio.problem()) {
            (Some((name, rate, channels)), _) => println!("sound on {name}: {rate} Hz, {channels} channels"),
            (None, problem) => eprintln!("no sound: {}", problem.unwrap_or("no device")),
        }
    }
    app.audio.set_volume(app.settings.volume);
    display.set_fullscreen(options.fullscreen);
    let mut capped = s.capped;
    let mut shots = 0;
    let mut last = Instant::now();
    let started = last;
    let mut menu = Menu {
        open: false,
        page: Page::Main,
        selected: 0,
        back: Vec::new(),
        binding: None,
        typing: None,
        layout: None,
        cursor: None,
    };
    // Frame rate and times, averaged over half a second for the HUD.
    let (mut stats_at, mut frames, mut view_sum, mut raster_sum) = (Instant::now(), 0u32, 0.0, 0.0);
    let mut stats = (0.0, 0.0, 0.0, 0.0);
    let mut present_sum = 0.0;
    // Pointer motion still being turned (see `MOUSE_SMOOTHING`): when its window starts,
    // and the motion, in pixels. And the time of this frame's start, in seconds.
    let mut look: Vec<(f64, (f32, f32))> = Vec::new();
    // When files were last looked at for changes (see `App::hot_reload`).
    let mut reload_at = Instant::now();
    app.hot_reload();
    let mut clock = 0.0f64;
    'frames: while display.is_open() {
        let now = Instant::now();
        let dt = (now - last).as_secs_f32().min(0.1);
        last = now;

        if display.key_pressed(Key::Escape) {
            // In the editor, Esc stops a cut, then drops the selection, first; in the mesh
            // editor, drops the polygon, then leaves it. While binding a key, it cancels.
            if !menu.open && app.editor.on && let Some(screen) = &mut app.material_screen {
                // Typing, then a picker, then the screen itself.
                if screen.typing.take().is_none() && screen.picker.take().is_none() {
                    app.material_screen = None;
                }
            } else if menu.open && menu.binding.is_some() {
                menu.binding = None;
            } else if menu.open && menu.typing.is_some() {
                menu.typing = None;
            } else if app.editor.on && !menu.open && let Some(model) = &mut app.editor.model {
                if model.polygon.is_some() {
                    model.polygon = None;
                } else {
                    app.edit(editor::Field::EditModel, 1.0);
                }
            } else if app.editor.on && !menu.open && app.editor.rebinding.is_some() {
                app.editor.rebinding = None;
                app.editor.say("not bound");
            } else if app.editor.on && !menu.open && app.editor.confirm.is_some() {
                app.editor.confirm = None;
            } else if app.editor.on && !menu.open && app.editor.typing.is_some() {
                app.editor.typing = None;
                app.editor.say("not set");
            } else if app.editor.on && !menu.open && app.editor.face_cut.is_some() {
                app.editor.face_cut = None;
                app.editor.say("cut stopped");
            } else if app.editor.on && !menu.open && app.editor.picking.is_some() {
                app.editor.picking = None;
                app.editor.say("stopped");
            } else if app.editor.on && !menu.open && app.editor.cutting.is_some() {
                app.editor.cutting = None;
                app.editor.say("cut stopped");
            } else if app.editor.on && !menu.open && app.editor.dragging.is_some() {
                // Back where the drag started.
                let drag = app.editor.dragging.take().unwrap();
                app.editor.revert(drag.before, "drag stopped");
                if let Err(e) = app.rebuild() {
                    app.editor.warn(e);
                }
            } else if app.editor.on && !menu.open && app.editor.boxing.is_some() {
                app.editor.boxing = None;
            } else if app.editor.on && !menu.open && !app.editor.menus.is_empty() {
                app.editor.menus.pop();
                app.editor.list = Default::default();
            } else if app.editor.on && !menu.open && (app.editor.selection.is_some() || !app.editor.multi.is_empty()) {
                app.editor.selection = None;
                app.editor.multi.clear();
            } else {
                menu.open = !menu.open;
                (menu.page, menu.selected) = (Page::Main, 0);
                menu.back.clear();
            }
        }
        let screen_typing = app.material_screen.as_ref().is_some_and(|s| s.typing.is_some());
        if !menu.open && app.editor.typing.is_none() && !screen_typing && display.key_pressed(Key::Tab) {
            app.editor.on = !app.editor.on;
            app.editor.hover = None;
        }
        // Fullscreen: Alt+Enter (Option+Return on a Mac). F11 too, where the system
        // doesn't take it (macOS shows the desktop). Not Ctrl+Cmd+F: macOS takes that for
        // its own fullscreen, which fights ours and hangs the window.
        let alt = display.key_down(Key::LeftAlt) || display.key_down(Key::RightAlt);
        if (alt && display.key_pressed(Key::Enter)) || display.key_pressed(Key::F11) {
            display.set_fullscreen(!display.is_fullscreen());
        }
        // Mouse look while playing, and in the editor while the right button is held; a
        // free pointer otherwise.
        // (Not while a face is being picked: there the right button is a click, a mirrored
        // stitch, which needs the pointer where it is.)
        // (Nor in the material editor, whose right clicks step its rows.)
        let looking = !menu.open
            && (!app.editor.on
                || (display.mouse_down(MouseButton::Right) && app.editor.picking.is_none() && app.material_screen.is_none()));
        display.set_cursor_locked(looking);
        if let Some(setting) = menu.binding.filter(|_| menu.open) {
            // Waiting for a key to bind: the first one pressed (Esc cancels, above).
            display.mouse_delta();
            look.clear();
            if let Some(key) = display.pressed_keys().into_iter().find(|&k| k != Key::Escape) {
                let said = app.bind(setting, key);
                app.toast = Some((said, Instant::now()));
                menu.binding = None;
            }
        } else if menu.open && let Some((item, text)) = &mut menu.typing {
            // Typing on a row: Enter takes it, Esc drops it (above).
            display.mouse_delta();
            look.clear();
            text.push_str(display.text());
            if display.key_repeated(Key::Backspace) {
                text.pop();
            }
            if display.key_pressed(Key::Enter) && !alt {
                let (item, text) = (*item, std::mem::take(text));
                menu.typing = None;
                match item {
                    Item::NewLevel => match new_level(&mut app, &mut options, &text, &mut display) {
                        Ok(()) => {
                            menu.open = false;
                            look.clear();
                        }
                        Err(e) => app.toast = Some((e, Instant::now())),
                    },
                    Item::MaterialRow(row) => {
                        let names = app.materials.names().to_vec();
                        if let Some(draft) = &mut app.material {
                            let said = draft.typed(row, &text, &names);
                            draft.status = Some(material_status(said)).filter(|s| !s.is_empty());
                        }
                    }
                    _ => {}
                }
            }
        } else if menu.open {
            // The menu has the keys; the view holds still (the pointer's motion is dropped).
            display.mouse_delta();
            look.clear();
            let items = app.items(menu.page);
            if items.is_empty() {
                // A page with nothing on it (the material creator without a material).
                (menu.page, menu.selected) = menu.back.pop().unwrap_or((Page::Main, 0));
                continue;
            }
            // Rows come and go on the material page (its shaders read different things).
            menu.selected = menu.selected.min(items.len() - 1);
            // The mouse: a row the pointer moves onto is selected; a click is Enter on it,
            // a right click or the wheel steps it back or on; Back goes up a page.
            let cursor = display.cursor_position();
            let layout = menu.layout.as_ref();
            let hovered = cursor.and_then(|c| layout?.row_at(c)).filter(|&i| i < items.len());
            let (clicked, right) = (display.mouse_clicked(MouseButton::Left), display.mouse_clicked(MouseButton::Right));
            let scroll = display.scroll();
            let back_clicked = clicked && cursor.is_some_and(|c| layout.and_then(|l| l.back).is_some_and(|b| b.contains(c)));
            if cursor != menu.cursor || clicked || right || scroll != 0.0 {
                if let Some(i) = hovered {
                    menu.selected = i;
                }
                menu.cursor = cursor;
            }
            let row_clicked = clicked && hovered.is_some();
            if display.key_repeated(Key::Up) {
                menu.selected = (menu.selected + items.len() - 1) % items.len();
            }
            if display.key_repeated(Key::Down) {
                menu.selected = (menu.selected + 1) % items.len();
            }
            let item = items[menu.selected];
            let dir = if display.key_repeated(Key::Left) || (right && hovered.is_some()) {
                -1
            } else if display.key_repeated(Key::Right) {
                1
            } else if hovered.is_some() && scroll != 0.0 {
                scroll.signum() as i32
            } else {
                0
            };
            if let (Item::Set(setting), true) = (item, dir != 0) {
                app.change(setting, dir);
            }
            if let (Item::MaterialRow(row), true) = (item, dir != 0) {
                let textures = material_edit::texture_choices(&app.assets.root().join("textures"));
                if let Some(draft) = &mut app.material {
                    draft.status = draft.step(row, dir, &textures).err().map(|e| material_status(Err(e)));
                }
            }
            // B binds a key to the setting (as Enter on it), Delete unbinds it.
            if let Item::Set(setting) = item {
                if display.key_pressed(Key::B) {
                    menu.binding = Some(setting);
                }
                if display.key_pressed(Key::Delete) {
                    app.unbind(setting);
                }
            }
            if (display.key_pressed(Key::Enter) && !alt) || row_clicked {
                match item {
                    Item::Resume => menu.open = false,
                    Item::Respawn => {
                        app.reset();
                        menu.open = false;
                    }
                    Item::Quit => break 'frames,
                    Item::Open(page) => {
                        menu.back.push((menu.page, menu.selected));
                        (menu.page, menu.selected) = (page, 0);
                    }
                    Item::Set(setting) => app.change(setting, 1),
                    Item::Load(i) => {
                        let level = app.levels[i as usize].clone();
                        match switch_level(&mut app, &mut options, level.clone(), None, &mut display) {
                            Ok(()) => {
                                menu.open = false;
                                look.clear();
                            }
                            Err(e) => {
                                eprintln!("cannot load {level}: {e}");
                                app.toast = Some((format!("cannot load {level}"), Instant::now()));
                            }
                        }
                    }
                    Item::NewLevel => {
                        let name = (1..)
                            .map(|n| if n == 1 { "new_level".to_string() } else { format!("new_level_{n}") })
                            .find(|n| !app.levels.contains(&format!("{n}.mmp")))
                            .unwrap();
                        menu.typing = Some((item, name));
                    }
                    Item::SaveLevel => {
                        let said = app.save_level();
                        app.toast = Some((said, Instant::now()));
                    }
                    Item::NewMaterial | Item::EditMaterial(_) => {
                        app.material = Some(match item {
                            Item::EditMaterial(i) => app.material_draft(i as u32),
                            _ => material_edit::Draft::new_material(&app.assets.root().join("materials"), app.materials.names()),
                        });
                        menu.back.push((menu.page, menu.selected));
                        (menu.page, menu.selected) = (Page::Material, 0);
                    }
                    Item::MaterialRow(material_edit::Row::Save) => {
                        let said = app.save_material();
                        if let Some(draft) = &mut app.material {
                            draft.status = Some(material_status(said));
                        }
                    }
                    Item::MaterialRow(row) => {
                        let textures = material_edit::texture_choices(&app.assets.root().join("textures"));
                        if let Some(draft) = &mut app.material {
                            match draft.typing(row) {
                                Some(text) => menu.typing = Some((item, text)),
                                None => draft.status = draft.step(row, 1, &textures).err().map(|e| material_status(Err(e))),
                            }
                        }
                    }
                }
            }
            if display.key_pressed(Key::Backspace) || back_clicked {
                match menu.back.pop() {
                    Some((page, selected)) => (menu.page, menu.selected) = (page, selected),
                    None => menu.open = false,
                }
            }
        } else if app.editor.on && app.material_screen.is_some() {
            // The material editor has the window: the view holds still.
            display.mouse_delta();
            look.clear();
            material_input(&mut app, &display);
        } else if app.editor.on && app.editor.typing.is_some() {
            // Typing a number into the editor's panel: the keys are the text's, the view
            // holds still. Back clicked drops it, as Esc does, and goes back.
            display.mouse_delta();
            look.clear();
            if display.mouse_clicked(MouseButton::Left)
                && let Some(at) = display.cursor_position()
                && gui::under(&app.editor_layout().widgets, at, false).is_some_and(|w| w.act == Some(editor_panel::Act::Back))
            {
                app.editor.typing = None;
                app.editor.say("not set");
                run_act(&mut app, editor_panel::Act::Back, 1.0);
            }
            if let Some((typing, text)) = &mut app.editor.typing {
                text.push_str(display.text());
                if display.key_repeated(Key::Backspace) {
                    text.pop();
                }
                // A search finds as it's typed.
                if *typing == editor_panel::Typing::Search {
                    app.editor.search = text.clone();
                    app.editor.list = Default::default();
                }
            }
            if display.key_pressed(Key::Enter) && !alt {
                let (typing, text) = app.editor.typing.take().unwrap();
                app.finish_typing(typing, &text);
            }
        } else {
            // The editor's mouse and keys; the arrows move its selection, if it has one.
            let editing = app.editor.on && edit_input(&mut app, &display);

            // A 2D view pans (dragged with the right button, or WASD), and the 3D camera
            // holds still.
            let two_d = app.editor.on && app.editor.view != editor::ViewMode::Perspective;
            if two_d {
                let (w, h) = (app.width as usize, app.height as usize);
                let o = app.editor.ortho(w, h).unwrap();
                let (right, up) = o.axis.basis();
                let (mx, my) = display.mouse_delta();
                let mut pan = if looking { (right * -mx + up * my) / o.scale } else { Vec3::ZERO };
                let key = |k| if display.key_down(k) { 1.0 } else { 0.0 };
                let ctrl = [Key::LeftCtrl, Key::RightCtrl, Key::LeftSuper, Key::RightSuper]
                    .into_iter()
                    .any(|k| display.key_down(k));
                if !ctrl {
                    let keys = &app.editor.keys;
                    use editor_keys::Action;
                    let speed = 600.0 * dt / o.scale;
                    let along = |a: Action, b: Action| key(keys.key(a)) - key(keys.key(b));
                    pan += (right * along(Action::StrafeRight, Action::StrafeLeft) + up * along(Action::Forward, Action::Backward)) * speed;
                }
                app.editor.ortho_center += pan;
                look.clear();
            }
            if !two_d {
                // Look.
                let turn = TURN_SPEED * dt;
                let c = &mut app.camera;
                if !editing {
                    if display.key_down(Key::Left) {
                        c.yaw += turn;
                    }
                    if display.key_down(Key::Right) {
                        c.yaw -= turn;
                    }
                    if display.key_down(Key::Up) {
                        c.pitch += turn;
                    }
                    if display.key_down(Key::Down) {
                        c.pitch -= turn;
                    }
                }
                // Mouse look is always on (no button), as in v1, smoothed over time: this
                // frame's motion (made since the last) is turned evenly over the window from
                // then on.
                let (mx, my) = display.mouse_delta();
                let (mx, my) = if looking { (mx, my) } else { (0.0, 0.0) };
                let window = MOUSE_SMOOTHING[app.settings.smoothing];
                let (t0, t1) = (clock, (now - started).as_secs_f64());
                let (tx, ty) = if window > 0.0 {
                    if (mx, my) != (0.0, 0.0) {
                        look.push((t0, (mx, my)));
                    }
                    let mut turn = (0.0f32, 0.0f32);
                    for &(start, (x, y)) in &look {
                        let share = ((t1.min(start + window) - t0.max(start)).max(0.0) / window) as f32;
                        turn = (turn.0 + x * share, turn.1 + y * share);
                    }
                    look.retain(|&(start, _)| start + window > t1);
                    turn
                } else {
                    look.clear();
                    (mx, my)
                };
                c.yaw -= tx * MOUSE_TURN;
                c.pitch -= ty * MOUSE_TURN;
                c.pitch = c.pitch.clamp(-1.55, 1.55);

                // Move: WASD along the view, Space/C straight up and down.
                let mut local = Vec3::ZERO;
                // (Not with Ctrl: Ctrl+S saves in the editor.)
                let ctrl = [Key::LeftCtrl, Key::RightCtrl, Key::LeftSuper, Key::RightSuper]
                    .into_iter()
                    .any(|k| display.key_down(k));
                let key = |k| if display.key_down(k) && !ctrl { 1.0 } else { 0.0 };
                // The editor flies on its own keys (see `editor_keys`).
                let (forward, backward, left, right, rise, sink) = if app.editor.on {
                    use editor_keys::Action;
                    let k = |a| app.editor.keys.key(a);
                    (k(Action::Forward), k(Action::Backward), k(Action::StrafeLeft), k(Action::StrafeRight), k(Action::Ascend), k(Action::Descend))
                } else {
                    (Key::W, Key::S, Key::A, Key::D, Key::Space, Key::C)
                };
                // Typing in the editor holds still.
                let key = |k| if app.editor.typing.is_some() { 0.0 } else { key(k) };
                local.z -= key(forward) - key(backward);
                local.x += key(right) - key(left);
                let up = key(rise) - key(sink);
                let fast = display.key_down(Key::LeftShift) || display.key_down(Key::RightShift);
                if app.editor.on || app.settings.fly {
                    let speed = MOVE_SPEED * dt * if fast { FAST } else { 1.0 };
                    let delta = (app.camera.rotation() * local + Vec3::Y * up) * speed;
                    if delta != Vec3::ZERO {
                        app.fly(delta);
                    }
                    // Flying while playing, the level's bodies go on moving.
                    if !app.editor.on {
                        app.drift(dt);
                    }
                } else {
                    // Walking: across the ground the way the camera faces, whatever its
                    // pitch; Space jumps and C crouches (slower, and no running, for as
                    // long as the player is down).
                    let (jump, crouch) = (key(rise) > 0.0, key(sink) > 0.0);
                    let facing = glam::Quat::from_rotation_y(app.camera.yaw);
                    let crouching = crouch || app.physics.character(app.player).crouching();
                    let speed = MOVE_SPEED * if crouching { CROUCH } else if fast { RUN } else { 1.0 };
                    let wish = (facing * local).normalize_or_zero() * speed;
                    app.walk(wish, jump, crouch, dt);
                }
            }
        }
        // The editor shows the level as written: what physics moved goes back.
        if app.editor.on {
            app.rest_bodies();
        }
        if reload_at.elapsed() >= Duration::from_secs(1) {
            reload_at = Instant::now();
            app.hot_reload();
        }
        // (While the menu is open too, so closing it doesn't turn by the time it was open.)
        clock = (now - started).as_secs_f64();
        if display.key_pressed(Key::F3) {
            app.settings.hud = !app.settings.hud;
        }
        if display.key_pressed(Key::F4) {
            app.settings.shadow_mesh = !app.settings.shadow_mesh;
        }
        if !menu.open && display.key_pressed(Key::U) {
            app.change(Setting::FlashlightMount, 1);
        }
        // Hotkeys: as Enter on their settings in the menu. The game's, while playing: the
        // editor has its own keys (see `editor::Keys`).
        if !menu.open && !app.editor.on {
            for (key, setting) in app.bindings.clone() {
                if display.key_pressed(key) {
                    app.change(setting, 1);
                    // (Using something says nothing: what is used answers.)
                    if setting != Setting::Use {
                        let said = format!("{}: {}", Item::Set(setting).label(), app.value(setting));
                        app.toast = Some((said, Instant::now()));
                    }
                }
            }
        }
        if app.settings.capped != capped {
            capped = app.settings.capped;
            display.set_max_fps(if capped { app.settings.cap } else { 0 });
        }

        // The level's scripts, while playing: the Use key (a hotkey, above) uses what the
        // player looks at.
        let using = std::mem::take(&mut app.using);
        if !app.editor.on && !menu.open {
            app.run_scripts(dt, using);
        }
        app.audio.update(&app.world, &app.assets, &Listener::of(&app.camera), dt);
        let time = started.elapsed().as_secs_f32();
        if display.key_pressed(Key::F1) {
            println!("{}", app.command_line(&options, time));
        }
        app.set_time(time);
        // A frame that can't be drawn says why (once, and on screen) and the app carries on.
        let (view_ms, raster_ms) = match app.frame() {
            Ok(times) => times,
            Err(e) => {
                if app.toast.as_ref().is_none_or(|(said, _)| *said != e) {
                    eprintln!("cannot draw the frame: {e}");
                }
                app.editor.say(e.clone());
                app.toast = Some((e, Instant::now()));
                (0.0, 0.0)
            }
        };
        if display.key_pressed(Key::F12) {
            shots += 1;
            let path = format!("moose-{shots}.png");
            app.save_png(Path::new(&path))?;
            println!("saved {path}");
        }

        frames += 1;
        view_sum += view_ms;
        raster_sum += raster_ms;
        let elapsed = stats_at.elapsed().as_secs_f64();
        if elapsed >= 0.5 {
            let n = frames as f64;
            stats = (n / elapsed, view_sum / n, raster_sum / n, present_sum / n);
            (stats_at, frames, view_sum, raster_sum, present_sum) = (Instant::now(), 0, 0.0, 0.0, 0.0);
        }
        let hud = app.settings.hud.then(|| app.hud(stats.0, stats.1, stats.2, stats.3));
        let typing = menu.typing.as_ref().map(|(_, text)| text.as_str());
        let cursor = display.cursor_position();
        menu.layout = draw_ui(&mut app, menu.open.then_some((menu.page, menu.selected)), menu.binding, typing, hud, !menu.back.is_empty(), cursor);
        display.set_size(app.width, app.height);
        // What time is left before the frame is due goes to drawing ambient light probes,
        // less what showing it takes (as last time), and a little.
        if let Some(next) = display.next_frame() {
            let t = display.present_times();
            let showing = Duration::from_secs_f64((t.copy + t.show) / 1000.0) + IDLE_MARGIN;
            if let Err(e) = app.idle_probes(next.checked_sub(showing).unwrap_or(next)) {
                app.toast = Some((e, Instant::now()));
            }
        }
        display.present(&app.pixels)?;
        let t = display.present_times();
        present_sum += t.copy + t.show + t.events;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small app on `level`, for tests.
    fn test_app(level: &str) -> App {
        let args = ["--level", level, "--size", "64x36"].map(String::from);
        App::new(&parse_options(args).unwrap()).unwrap()
    }

    /// Walks `app`'s player for `seconds`, wishing `wish` (m/s), a frame of 1/60 s at a time.
    fn walk_for(app: &mut App, wish: Vec3, seconds: f32) {
        for _ in 0..(seconds * 60.0).round() as u32 {
            app.walk(wish, false, false, 1.0 / 60.0);
        }
    }

    /// Where the entity called `name` is.
    fn entity_at(app: &App, name: &str) -> Vec3 {
        app.world.entities.iter().find(|e| e.name == name).unwrap().position
    }

    #[test]
    fn the_ball_falls_to_the_road_and_rests_there() {
        // cheese_1's ball starts half a meter up, over a road at y = -0.25; its radius is 0.3.
        let mut app = test_app("cheese_1.mmp");
        let start = entity_at(&app, "ball");
        walk_for(&mut app, Vec3::ZERO, 0.1);
        assert!(entity_at(&app, "ball").y < start.y, "it isn't falling");
        walk_for(&mut app, Vec3::ZERO, 4.0);
        let rested = entity_at(&app, "ball");
        assert!((rested.y - 0.05).abs() < 0.01, "resting at {rested}");
        walk_for(&mut app, Vec3::ZERO, 1.0);
        assert!(entity_at(&app, "ball").distance(rested) < 1e-3, "still moving");
        // Its entity's box and sectors follow it.
        let ball = app.world.entities.iter().find(|e| e.name == "ball").unwrap();
        assert!((ball.bounds.min.y + 0.25).abs() < 0.01 && (ball.bounds.max.y - 0.35).abs() < 0.01, "{:?}", ball.bounds);
        // In the editor it is back where the level has it.
        app.rest_bodies();
        assert_eq!(entity_at(&app, "ball"), start);
    }

    #[test]
    fn the_player_pushes_the_ball_which_rolls_on_and_slows_to_a_stop() {
        let mut app = test_app("cheese_1.mmp");
        walk_for(&mut app, Vec3::ZERO, 3.0);
        let rested = entity_at(&app, "ball");
        // From 1.5 m behind it, walking at it (toward -z): into it, and on, pushing it.
        app.place_camera([rested.x, EYE_HEIGHT - 0.25, rested.z + 1.5, 0.0, 0.0, 0.0], "test").unwrap();
        walk_for(&mut app, Vec3::NEG_Z * MOVE_SPEED, 1.0);
        let pushed = entity_at(&app, "ball");
        assert!(pushed.z < rested.z - 0.5, "pushed from {rested} only to {pushed}");
        // It is never inside the player: its near side stays ahead of the player's.
        assert!(pushed.z + 0.3 < app.camera.position.z - 0.25 + 0.05, "ball at {pushed}, player at {}", app.camera.position);
        // Let go, it rolls on (it has momentum, and it turns as it goes)...
        let turned = app.world.entities.iter().find(|e| e.name == "ball").unwrap().rotation;
        walk_for(&mut app, Vec3::ZERO, 0.5);
        let rolling = entity_at(&app, "ball");
        assert!(rolling.z < pushed.z - 0.3, "it stopped dead: {pushed} to {rolling}");
        assert!(app.world.entities.iter().find(|e| e.name == "ball").unwrap().rotation.angle_between(turned) > 0.3, "it slid without rolling");
        // ...slower and slower, to a stop, on the road, inside the level.
        walk_for(&mut app, Vec3::ZERO, 1.0);
        let later = entity_at(&app, "ball");
        assert!(later.distance(rolling) / 1.0 < pushed.distance(rolling) / 0.5, "it isn't slowing");
        walk_for(&mut app, Vec3::ZERO, 20.0);
        let stopped = entity_at(&app, "ball");
        walk_for(&mut app, Vec3::ZERO, 1.0);
        assert!(entity_at(&app, "ball").distance(stopped) < 1e-3, "still rolling after 20 s");
        let ball = app.world.entities.iter().find(|e| e.name == "ball").unwrap();
        assert!(app.world.sector_contains(ball.sector, ball.position), "{} isn't in its sector", ball.position);
    }

    #[test]
    fn the_ball_bounces_off_the_player_and_passes_through_a_flying_one() {
        let mut app = test_app("cheese_1.mmp");
        walk_for(&mut app, Vec3::ZERO, 3.0);
        let rested = entity_at(&app, "ball");
        // Pushed toward -z, then the player is put in its way, and it comes back off them.
        app.place_camera([rested.x, EYE_HEIGHT - 0.25, rested.z + 1.5, 0.0, 0.0, 0.0], "test").unwrap();
        walk_for(&mut app, Vec3::NEG_Z * MOVE_SPEED * RUN, 0.7);
        let rolling = entity_at(&app, "ball");
        app.place_camera([rolling.x, EYE_HEIGHT - 0.25, rolling.z - 1.0, 0.0, 0.0, 0.0], "test").unwrap();
        let mut nearest = f32::INFINITY;
        for _ in 0..120 {
            app.walk(Vec3::ZERO, false, false, 1.0 / 60.0);
            let ball = entity_at(&app, "ball");
            nearest = nearest.min(Vec3::new(ball.x - app.camera.position.x, 0.0, ball.z - app.camera.position.z).length());
        }
        // Its middle never nearer than its radius and the player's (0.3 + 0.25).
        assert!(nearest > 0.5 && nearest < 0.65, "the ball came to {nearest} m of the player");
        // Flying, the player isn't in its way.
        app.rest_bodies();
        let start = entity_at(&app, "ball");
        app.place_camera([start.x, start.y - 0.5, start.z, 0.0, 0.0, 0.0], "test").unwrap();
        for _ in 0..180 {
            app.drift(1.0 / 60.0);
        }
        assert!(entity_at(&app, "ball").distance(rested) < 0.02, "{} flying, {rested} before", entity_at(&app, "ball"));
    }

    #[test]
    fn crouching_lowers_the_eye_and_letting_go_raises_it_again() {
        let mut app = test_app("two_rooms.mmp");
        walk_for(&mut app, Vec3::ZERO, 0.5);
        let standing = app.camera.position.y;
        for _ in 0..30 {
            app.walk(Vec3::ZERO, false, true, 1.0 / 60.0);
        }
        // By what the player is shorter crouched: 1.8 m to 1 m.
        assert!((standing - app.camera.position.y - 0.8).abs() < 0.02, "{} from {standing}", app.camera.position.y);
        assert!(app.physics.character(app.player).crouching());
        // Halfway up, the eye is between the two: it doesn't jump.
        for _ in 0..6 {
            app.walk(Vec3::ZERO, false, false, 1.0 / 60.0);
        }
        let rising = standing - app.camera.position.y;
        assert!(rising > 0.2 && rising < 0.6, "{rising} under standing");
        walk_for(&mut app, Vec3::ZERO, 0.5);
        assert!((standing - app.camera.position.y).abs() < 0.02);
    }

    #[test]
    fn walking_goes_down_the_hallway_and_the_cameras_sector_follows() {
        // two_rooms: the spawn point faces the hallway (toward -z), which has a crate in it.
        let mut app = test_app("two_rooms.mmp");
        let start = app.camera.position;
        assert_eq!(app.world.sectors[app.camera.sector as usize].name, "room_a");
        walk_for(&mut app, Vec3::NEG_Z * MOVE_SPEED, 4.0);
        let c = &app.camera;
        assert_eq!(app.world.sectors[c.sector as usize].name, "hallway");
        // On the floor, eye high, and stopped by the crate (at z = -6, a meter wide).
        assert!((c.position.y - start.y).abs() < 0.03, "{}", c.position);
        assert!(c.position.z < -4.0 && c.position.z > -5.5, "{}", c.position);
        assert!(app.world.sector_contains(c.sector, c.position));
    }

    #[test]
    fn walking_stops_at_a_crate_slides_past_a_turned_one_and_stops_at_a_wall() {
        // crate_a1 is a meter cube at x = -2.5, z = 2, square to the room: walked straight
        // at, it stops the player a radius from its face.
        let mut app = test_app("two_rooms.mmp");
        app.place_camera([0.0, EYE_HEIGHT, 2.0, 0.0, 0.0, 0.0], "test").unwrap();
        walk_for(&mut app, Vec3::NEG_X * MOVE_SPEED, 3.0);
        let x = app.camera.position.x;
        assert!((x + 1.75).abs() < 0.05, "stopped at x = {x}");
        // crate_a3 (x = 2.5, z = 5) is turned 30 degrees: the player slides along its face
        // and on past it, to the wall, a radius from it.
        app.place_camera([0.0, EYE_HEIGHT, 5.0, 0.0, 0.0, 0.0], "test").unwrap();
        walk_for(&mut app, Vec3::X * MOVE_SPEED, 6.0);
        let c = &app.camera;
        assert!(app.world.sector_contains(c.sector, c.position), "{}", c.position);
        let wall = app.world.sectors[c.sector as usize].bounds.max.x;
        assert!((wall - c.position.x - 0.25).abs() < 0.05, "{} from a wall at {wall}", c.position.x);
        assert!((c.position.z - 5.0).abs() > 0.3, "it went through the crate: {}", c.position);
    }

    #[test]
    fn walking_and_jumping_about_never_leaves_a_level() {
        // Every level: from its spawn point, eight ways in turn, walking then running,
        // jumping every so often. The player stays inside the level (a gap in its colliders,
        // or falling through them, would put it out), and on its feet.
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
        for level in level_files(root) {
            let mut app = test_app(&level);
            let floor = app.world.sectors.iter().map(|s| s.bounds.min.y).fold(f32::INFINITY, f32::min);
            for k in 0..16 {
                let angle = k as f32 * std::f32::consts::FRAC_PI_4 + 0.1;
                let speed = MOVE_SPEED * if k < 8 { 1.0 } else { RUN };
                let wish = Vec3::new(angle.cos(), 0.0, angle.sin()) * speed;
                for frame in 0..240 {
                    // (Crouched for a while every so often, too.)
                    app.walk(wish, frame % 50 < 3, frame % 120 > 90, 1.0 / 60.0);
                    let c = &app.camera;
                    assert!(app.walked_to.is_some(), "{level}: left the level at {}", c.position);
                    assert!(app.world.sector_contains(c.sector, c.position), "{level}: {} isn't in its sector", c.position);
                    // (Crouched, the eye is 0.9 m over the feet.)
                    assert!(c.position.y > floor + 0.5, "{level}: under the floor at {}", c.position);
                }
            }
        }
    }

    #[test]
    fn a_camera_put_in_the_air_falls_to_the_floor_and_one_put_low_stands_up() {
        let mut app = test_app("two_rooms.mmp");
        let floor = app.world.spawn_points[0].position.y;
        app.place_camera([0.0, floor + 3.0, 5.0, 0.0, 0.0, 0.0], "test").unwrap();
        walk_for(&mut app, Vec3::ZERO, 0.2);
        assert!(app.camera.position.y < floor + 3.0 && app.camera.position.y > floor + EYE_HEIGHT + 0.5);
        walk_for(&mut app, Vec3::ZERO, 2.0);
        assert!((app.camera.position.y - floor - EYE_HEIGHT).abs() < 0.03, "{}", app.camera.position);
        // The eye near the floor: the player isn't put into it.
        app.place_camera([1.0, floor + 0.4, 5.0, 0.0, 0.0, 0.0], "test").unwrap();
        walk_for(&mut app, Vec3::ZERO, 0.5);
        assert!((app.camera.position.y - floor - EYE_HEIGHT).abs() < 0.03, "{}", app.camera.position);
    }

    #[test]
    fn walking_makes_footsteps_and_the_test_sound_stays_where_it_was_left() {
        let mut app = test_app("two_rooms.mmp");
        assert!(app.sounds.step.is_some() && app.sounds.land.is_some() && app.sounds.test.is_some(), "run tools/gen_test_sounds.py");
        // They are off until switched on.
        walk_for(&mut app, Vec3::ZERO, 1.0);
        walk_for(&mut app, Vec3::NEG_Z * MOVE_SPEED, 1.0);
        assert_eq!((app.steps, app.audio.counts()), (0, (0, 0)));
        app.change(Setting::Footsteps, 1);
        // Standing, there are none.
        walk_for(&mut app, Vec3::ZERO, 1.0);
        let landed = app.steps;
        walk_for(&mut app, Vec3::ZERO, 1.0);
        assert_eq!(app.steps, landed);
        // 3 m at a walk is two strides.
        walk_for(&mut app, Vec3::NEG_Z * MOVE_SPEED, 1.0);
        assert_eq!(app.steps, landed + 2);
        // Jumping: none in the air, one on landing.
        app.walk(Vec3::ZERO, true, false, 1.0 / 60.0);
        walk_for(&mut app, Vec3::ZERO, 2.0);
        assert_eq!(app.steps, landed + 3);

        // The test sound is left here; with no device it plays on all the same.
        let here = app.camera.position;
        app.change(Setting::TestSound, 1);
        let hum = app.test_sound.unwrap();
        walk_for(&mut app, Vec3::NEG_Z * MOVE_SPEED, 1.0);
        // (Time passes for a sound from the first update after it was played.)
        let listener = Listener::of(&app.camera);
        app.audio.update(&app.world, &app.assets, &listener, 0.0);
        app.audio.update(&app.world, &app.assets, &listener, 5.0);
        assert!(app.audio.is_playing(hum) && here.distance(app.camera.position) > 2.0);
        assert_eq!(app.value(Setting::TestSound), "on");
        app.change(Setting::TestSound, 1);
        assert!(!app.audio.is_playing(hum) && app.test_sound.is_none());
        // (The footsteps, a sixth of a second each, have ended.)
        assert_eq!(app.audio.counts(), (0, 0));
    }

    #[test]
    fn a_new_level_is_a_room_of_the_default_material_and_saves() {
        let args = ["--level", "moose_new_level_test.mmp", "--size", "64x36"].map(String::from);
        let options = parse_options(args).unwrap();
        let src = editor::new_level_doc("moose_new_level_test").unwrap().to_text();
        let mut app = App::open(&options, Some(src)).unwrap();
        assert_eq!(app.world.sectors.len(), 1);
        assert_eq!(app.editor.doc.surfaces.len(), 6);
        assert!(app.editor.doc.surfaces.iter().all(|s| s.options == ["material=default"]));
        // Not saved yet: its file isn't there.
        assert!(app.editor.dirty());
        app.frame().unwrap();
        // The flashlight shows the wall ahead: neither black nor one flat color.
        let lit = app.pixels.iter().filter(|&&p| p & 0xFF_FF_FF > 0x10_10_10).count();
        assert!(lit > app.pixels.len() / 4, "{lit} of {} pixels lit", app.pixels.len());
        // Saved (here to a scratch file), it loads back the same.
        let path = std::env::temp_dir().join("moose_new_level_test.mmp");
        app.editor.path = path.clone();
        assert!(app.save_level().starts_with("saved"), "{}", app.save_level());
        assert!(!app.editor.dirty());
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(LevelDoc::parse(&path, &text).unwrap(), app.editor.doc);
        App::open(&options, Some(text)).unwrap();
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn a_line_dragged_across_a_surface_in_2d_cuts_only_it() {
        use editor::{FaceCut, Field, Selection, ViewMode};
        use wire::Axis;
        let mut app = test_app("shiny_rooms.mmp");
        app.editor.on = true;
        let before = app.editor.doc.clone();
        // The far wall (2, at z = 8) in the front view, a line down its middle.
        app.editor.view = ViewMode::Ortho(Axis::FRONT);
        app.editor.selection = Some(Selection::Surface(2));
        let (w, h) = (app.width as usize, app.height as usize);
        let o = app.editor.ortho(w, h).unwrap();
        // Ends on the grid, or with Ctrl on the vertex nearest (within a few pixels).
        let corner = o.to_screen(Vec3::new(4.0, 4.0, 8.0));
        // (Any vertex there on screen: the cut is a line on screen, square to the view.)
        let snapped = app.editor.cut_snap(&o, corner + glam::Vec2::new(3.0, 3.0), true);
        assert!(o.to_screen(snapped).distance(corner) < 1e-3, "{snapped}");
        let free = app.editor.cut_snap(&o, corner + glam::Vec2::new(3.0, 3.0), false);
        assert_eq!(free, free.map(|v| (v / app.editor.step()).round() * app.editor.step()));
        let (from, to) = (Vec3::new(0.0, -1.0, 8.0), Vec3::new(0.0, 5.0, 8.0));
        app.editor.face_cut = Some(FaceCut { from, to, pressed: glam::Vec2::ZERO });
        app.edit(Field::CutFace, 1.0);
        assert_eq!(app.editor.face_cut, None);
        assert_eq!(app.editor.doc.surfaces.len(), before.surfaces.len() + 1);
        assert_eq!(app.editor.doc.sectors.len(), before.sectors.len());
        assert_eq!(app.world.sectors.len(), before.sectors.len());
        app.frame().unwrap();
        // One undo puts it back; a line that misses the surface is refused.
        app.travel(false);
        assert_eq!(app.editor.doc, before);
        let (from, to) = (Vec3::new(9.0, -1.0, 8.0), Vec3::new(9.0, 5.0, 8.0));
        app.editor.face_cut = Some(FaceCut { from, to, pressed: glam::Vec2::ZERO });
        app.edit(Field::CutFace, 1.0);
        assert_eq!(app.editor.doc, before);
    }

    #[test]
    fn a_wall_stitched_to_the_floor_takes_its_material_and_texture() {
        use editor::{Field, Selection};
        let mut app = test_app("shiny_rooms.mmp");
        app.editor.on = true;
        let before = app.editor.doc.clone();
        // Stitch the far wall (2): then click the floor (0), the pointer over it.
        app.editor.selection = Some(Selection::Surface(2));
        app.edit(Field::Stitch, 1.0);
        assert_eq!(app.editor.picking, Some((2, editor::Pick::Stitch)));
        assert!(app.editor.panel().iter().any(|r| r.label == "Stitch from a touching face" && r.value == "click a face (right: mirrored)"));
        app.editor.hover = Some(Selection::Surface(0));
        app.edit(Field::Picked, 1.0);
        assert_eq!(app.editor.picking, None);
        assert!(app.editor.doc.surfaces[2].options.contains(&"material=metal_floor_shiny".to_string()));
        assert_eq!(app.editor.selection, Some(Selection::Surface(2)));
        app.frame().unwrap();
        // One undo puts it back.
        app.travel(false);
        assert_eq!(app.editor.doc, before);
        // Right-clicked: mirrored, the floor's texture reflected up the wall (v = (8 - h) / 2
        // for a corner h up, where continued it is (8 + h) / 2).
        app.edit(Field::Stitch, 1.0);
        assert!(app.editor.panel().iter().any(|r| r.label == "Stitch from a touching face" && r.value.contains("right: mirrored")));
        app.editor.hover = Some(Selection::Surface(0));
        app.edit(Field::PickedMirrored, 1.0);
        let uv = app.editor.doc.attributes.iter().position(|a| a.name == "uv").unwrap();
        for (v, rows) in &app.editor.doc.surfaces[2].corners {
            let (p, t) = (app.editor.doc.vertices[*v], &app.editor.doc.attributes[uv].values[rows[uv]]);
            let down: f32 = t[1].parse().unwrap();
            assert!((down - (8.0 - p.y) / 2.0).abs() < 1e-3, "{p}: {down}");
        }
        app.travel(false);
        assert_eq!(app.editor.doc, before);
        // A merge has no mirrored kind: a right click leaves it waiting for a left one.
        app.edit(Field::Merge, 1.0);
        app.editor.hover = Some(Selection::Surface(3));
        app.edit(Field::PickedMirrored, 1.0);
        assert_eq!(app.editor.picking, Some((2, editor::Pick::Merge)));
        app.editor.picking = None;
        assert_eq!(app.editor.doc, before);
        // A face that doesn't touch (the hallway's floor) is refused, and the stitch ends.
        app.edit(Field::Stitch, 1.0);
        app.editor.hover = Some(Selection::Surface(9));
        app.edit(Field::Picked, 1.0);
        assert_eq!((app.editor.picking, &app.editor.doc), (None, &before));
    }

    #[test]
    fn a_face_merged_with_its_neighbor_through_the_panel() {
        use editor::{FaceCut, Field, Pick, Selection, ViewMode};
        let mut app = test_app("shiny_rooms.mmp");
        app.editor.on = true;
        // The far wall cut in two (front view), then its halves merged back.
        app.editor.view = ViewMode::Ortho(wire::Axis::FRONT);
        app.editor.selection = Some(Selection::Surface(2));
        let (from, to) = (Vec3::new(0.0, -1.0, 8.0), Vec3::new(0.0, 5.0, 8.0));
        app.editor.face_cut = Some(FaceCut { from, to, pressed: glam::Vec2::ZERO });
        app.edit(Field::CutFace, 1.0);
        let cut = app.editor.doc.clone();
        app.edit(Field::Merge, 1.0);
        assert_eq!(app.editor.picking, Some((2, Pick::Merge)));
        assert!(app.editor.panel().iter().any(|r| r.label == "Merge with a touching face" && r.value == "click a face"));
        app.editor.hover = Some(Selection::Surface(3));
        app.edit(Field::Picked, 1.0);
        assert_eq!(app.editor.picking, None);
        assert_eq!(app.editor.doc.surfaces.len(), cut.surfaces.len() - 1);
        assert_eq!(app.editor.selection, Some(Selection::Surface(2)));
        app.frame().unwrap();
        // One undo brings the halves back; a face on another plane (the floor) is refused.
        app.travel(false);
        assert_eq!(app.editor.doc, cut);
        app.editor.selection = Some(Selection::Surface(2));
        app.edit(Field::Merge, 1.0);
        app.editor.hover = Some(Selection::Surface(0));
        app.edit(Field::Picked, 1.0);
        assert_eq!((app.editor.picking, &app.editor.doc), (None, &cut));
    }

    #[test]
    fn the_material_editor_picks_a_shader_and_textures_from_its_lists() {
        use material_edit::Row;
        use material_screen::{MAct, Picker};
        let mut app = test_app("two_rooms.mmp");
        app.open_material_screen();
        let textures = vec!["a.png".to_string(), "b.png".to_string()];
        run_mact(&mut app, MAct::New, 1, &textures);
        // The shader's list: picking one shows it, Select takes it.
        run_mact(&mut app, MAct::Row(Row::Shader), 1, &textures);
        assert_eq!(app.material_screen.as_ref().unwrap().picker, Some(Picker::Shader));
        run_mact(&mut app, MAct::Pick("basic_bumpy".into()), 1, &textures);
        assert_eq!(app.material.as_ref().unwrap().def.shader, "textured", "not yet");
        run_mact(&mut app, MAct::Select, 1, &textures);
        assert_eq!(app.material.as_ref().unwrap().def.shader, "basic_bumpy");
        assert_eq!(app.material_screen.as_ref().unwrap().picker, None);
        // A texture: the same, and none takes it away.
        run_mact(&mut app, MAct::Row(Row::Texture(1)), 1, &textures);
        run_mact(&mut app, MAct::Pick("b.png".into()), 1, &textures);
        run_mact(&mut app, MAct::Select, 1, &textures);
        assert_eq!(app.material.as_ref().unwrap().def.textures[1], Some(moose_assets::TextureSource::File("b.png".into())));
        run_mact(&mut app, MAct::Row(Row::Texture(1)), 1, &textures);
        run_mact(&mut app, MAct::Pick("none".into()), 1, &textures);
        run_mact(&mut app, MAct::Select, 1, &textures);
        assert_eq!(app.material.as_ref().unwrap().def.textures[1], None);
        // A search narrows the shaders.
        app.material_screen.as_mut().unwrap().picker_search = "bumpy".into();
        assert_eq!(app.material_screen.as_ref().unwrap().shaders(), ["basic_bumpy", "colored_bumpy", "reflective_bumpy"]);
        run_mact(&mut app, MAct::Close, 1, &textures);
        assert!(app.material_screen.is_none());
    }

    #[test]
    fn a_day_turns_to_night_the_sun_goes_down_and_the_sky_follows() {
        let mut app = test_app("canyon_day.mmp");
        assert!(app.day.as_ref().is_some_and(|d| d.cycles() && d.clouds.is_some()));
        let sun = |app: &App| app.world.lights().iter().find(|l| l.directional).copied();
        // The morning (08:24): the sun up, carved every frame as it moves.
        app.set_time(0.0);
        app.apply_lights(false);
        let morning = sun(&app).expect("the sun is up");
        assert!(morning.direction.y < 0.0 && !morning.is_static);
        let (day_ambient, settings) = (app.world.ambient, app.frame_settings());
        assert_eq!(settings.sun.values[10], 0.0, "not night");
        assert_eq!(settings.sun.values[16], 1.0, "clouds");
        app.frame().unwrap();
        // An hour of the day on (5 s), the sun has moved.
        app.set_time(5.0);
        app.apply_lights(false);
        assert!(sun(&app).unwrap().direction.distance(morning.direction) > 0.05);
        // Midnight: no sunlight and no sun shadows, the sky at night, a dimmer ambient light.
        let midnight = (1.0 - 0.35) * 120.0;
        app.set_time(midnight);
        app.apply_lights(false);
        assert!(sun(&app).is_none());
        assert_eq!(app.frame_settings().sun.values[10], 1.0);
        assert!(app.world.ambient.length() < day_ambient.length());
        app.frame().unwrap();
        // Held, the time of day stands still.
        app.settings.cycle = CycleMode::Held;
        app.set_time(midnight + 30.0);
        let held = app.day.as_ref().unwrap().time_of_day(midnight + 30.0);
        assert!(!(1e-3..=1.0 - 1e-3).contains(&held), "{held}");
        // Off: the sun where the level has it, up.
        app.settings.cycle = CycleMode::Off;
        app.apply_lights(false);
        let authored = app.world.directional[0].direction;
        assert!(sun(&app).unwrap().direction.distance(authored) < 1e-4);
        // F1's command line takes the time of day back to where it was.
        app.settings.cycle = CycleMode::Running;
        let options = parse_options(["--level", "canyon_day.mmp"].map(String::from)).unwrap();
        let line = app.command_line(&options, midnight + 30.0);
        let start: f32 = line.split("--time-of-day ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
        let again = (start + (midnight + 30.0) / 120.0).rem_euclid(1.0);
        assert!((again - held).abs() < 1e-3 || (again - held).abs() > 1.0 - 1e-3, "{line}");
        assert!(line.contains("--weather "));
    }

    #[test]
    fn the_editor_gives_a_level_a_sun_a_day_and_clouds() {
        use editor::Field;
        let mut app = test_app("two_rooms.mmp");
        assert!(app.day.is_none());
        app.edit(Field::AddSun, 1.0);
        assert_eq!(app.world.directional.len(), 1);
        app.type_value(Field::DayLength, "600");
        app.type_value(Field::DayStart, "18");
        app.type_value(Field::CloudSeed, "4");
        app.type_value(Field::Weather, "0.8");
        let options = app.editor.doc.directional[0].options.clone();
        for o in ["cycle=600", "time=0.7500", "clouds=4", "weather=0.8"] {
            assert!(options.iter().any(|x| x == o), "{o} in {options:?}");
        }
        assert!(app.day.as_ref().is_some_and(|d| d.cycles() && d.clouds.is_some()));
        assert!((app.day.as_ref().unwrap().time_of_day(0.0) - 0.75).abs() < 1e-4);
        app.edit(Field::SkyCycleFaces, 1.0);
        let doc = &app.editor.doc;
        assert!(doc.surfaces.iter().filter(|s| s.flags & 0x2 != 0).all(|s| s.options.iter().any(|o| o == "material=sky_cycle")));
        // No clouds, no day: none of it.
        app.type_value(Field::CloudSeed, "-1");
        app.type_value(Field::DayLength, "0");
        assert!(app.day.is_none());
        // The loader checks the options.
        let text = std::fs::read_to_string(app.assets.root().join("levels/canyon_day.mmp")).unwrap();
        let bad = text.replace("weather=0.45", "weather=2");
        let why = app.assets.parse_level("bad.mmp", &bad).unwrap_err().to_string();
        assert!(why.contains("weather is a number from 0 to 1"), "{why}");
        assert!(app.assets.parse_level("bad.mmp", &text.replace("clouds=7", "clouds=x")).is_err());
    }

    #[test]
    fn a_material_reads_a_tint_per_vertex_from_vertex_meta() {
        use editor::{Field, Selection};
        let mut app = test_app("two_rooms.mmp");
        // A material tinting per vertex, on room_a's floor, and its corners' $tint: two
        // painted, two with none (the fallback, white).
        let mut library = app.assets.materials().clone();
        with_material(&mut library, "tinted", "shader colored_bumpy\ntexture0 default.png\ntint vertex:tint|255,255,255\n");
        app.apply_materials(library).unwrap();
        let floor = app.editor.doc.sector_surfaces(0).find(|&f| app.editor.doc.surface_normal(f).y > 0.9).unwrap();
        let corners: Vec<usize> = app.editor.doc.surfaces[floor].corners.iter().map(|c| c.0).collect();
        app.edit_with(move |e, _| {
            let s = &mut e.doc.surfaces[floor];
            s.options.retain(|o| !o.starts_with("material="));
            s.options.push("material=tinted".into());
            *e.doc.vertex_options_mut(corners[0]) = vec!["$tint=200,100,50".into()];
            *e.doc.vertex_options_mut(corners[1]) = vec!["$tint=100".into()];
            Ok("tinted".into())
        });
        assert!(app.editor.broken.is_none());
        // The mesh's `tint`, per corner: the meta value, one number as gray, or white.
        let mesh = app.assets.mesh(app.world.geometry);
        let tint = mesh.attribs.iter().find(|a| a.name == "tint").expect("filled");
        let moose_assets::AttribData::U8(data) = &tint.data else { panic!("u8") };
        // (The level's drawn polygons are its solid surfaces in order.)
        let polygon = app.editor.doc.surfaces[..floor].iter().filter(|s| s.adjoin.is_none()).count();
        let p = &mesh.polygons[polygon];
        let at = |k: usize| &data[(p.first_vertex as usize + k) * 3..][..3];
        let find = |rgb: [u8; 3]| (0..p.vertex_count as usize).any(|k| at(k) == rgb);
        assert!(find([200, 100, 50]) && find([100, 100, 100]) && find([255, 255, 255]));
        app.frame().unwrap();
        // The face's panel says which corners lack it.
        app.editor.selection = Some(Selection::Surface(floor));
        assert!(app.editor.vertex_meta_warnings(floor).iter().any(|w| w.contains("$tint on 2 of")));
        // Vary tint paints it, white where other faces meet the floor (here all of it).
        app.edit(Field::VaryTint, 1.0);
        assert!(app.editor.vertex_meta_warnings(floor).is_empty());
        // `vertex:` only on an input read per vertex.
        let mut library = app.assets.materials().clone();
        with_material(&mut library, "wrong", "shader basic_bumpy\ntexture0 default.png\nshort vertex:tint|4\n");
        assert!(app.apply_materials(library).unwrap_err().contains("only an input read per vertex"));
    }

    #[test]
    fn a_menu_of_what_is_no_longer_selected_closes() {
        use editor::{Mode, Selection};
        use editor_panel::{Act, Menu, Owner};
        let mut app = test_app("two_rooms.mmp");
        let e = &mut app.editor;
        e.set_mode(Mode::Vertex);
        e.vertex_faces = vec![0];
        let (a, b) = (e.doc.surfaces[0].corners[0].0, e.doc.surfaces[0].corners[1].0);
        e.click(Some(Selection::Vertex(a)), false);
        run_act(&mut app, Act::Open(Menu::Meta(Owner::Vertex(a))), 1.0);
        // Another vertex: its meta menu closes.
        app.editor.click(Some(Selection::Vertex(b)), false);
        app.editor.close_others_menus();
        assert!(app.editor.menus.is_empty());
        // Another mode (the face's sector selected): closes too; the level's stays.
        run_act(&mut app, Act::Open(Menu::Meta(Owner::Vertex(b))), 1.0);
        app.editor.set_mode(Mode::Face);
        app.editor.close_others_menus();
        assert!(app.editor.menus.is_empty());
        run_act(&mut app, Act::Icon(Menu::World), 1.0);
        run_act(&mut app, Act::Open(Menu::Meta(Owner::Level)), 1.0);
        app.editor.click(Some(Selection::Surface(3)), false);
        app.editor.close_others_menus();
        assert_eq!(app.editor.menus, [Menu::World, Menu::Meta(Owner::Level)]);
        // A face's lights, then another face: back to the face panel.
        app.editor.menus.clear();
        run_act(&mut app, Act::Open(Menu::Lights(editor::Excluder::Surface, 3)), 1.0);
        app.editor.selection = Some(Selection::Surface(4));
        app.editor.close_others_menus();
        assert!(app.editor.menus.is_empty());
    }

    #[test]
    fn modes_pick_their_own_and_infer_up_from_what_is_selected() {
        use editor::{Mode, Selection};
        let mut app = test_app("shiny_rooms.mmp");
        let e = &mut app.editor;
        e.set_mode(Mode::Face);
        let (a, b) = (e.doc.sector_surfaces(1).start, e.doc.sector_surfaces(1).start + 1);
        // Shift adds and drops; a plain click is all that's selected.
        e.click(Some(Selection::Surface(a)), false);
        e.click(Some(Selection::Surface(b)), true);
        assert_eq!(e.selected_faces(), [a, b]);
        e.click(Some(Selection::Surface(a)), true);
        assert_eq!(e.selected_faces(), [b]);
        // Up: the face's sector. Back down: the face mode's own.
        e.set_mode(Mode::Sector);
        assert_eq!(e.selection, Some(Selection::Sector(1)));
        e.set_mode(Mode::Face);
        assert_eq!(e.selected_faces(), [b]);
        // Down to vertices: the face's corners can be picked; a face clicked there is the
        // one whose corners can be, not a selection.
        e.set_mode(Mode::Vertex);
        assert_eq!(e.vertex_faces, [b]);
        let v = e.doc.surfaces[b].corners[0].0;
        assert!(e.pickable_vertices().contains(&v));
        e.click(Some(Selection::Vertex(v)), false);
        e.click(Some(Selection::Surface(a)), false);
        assert_eq!((e.vertex_faces.clone(), e.selection), (vec![a], None));
        e.click(Some(Selection::Surface(b)), true);
        assert_eq!(e.vertex_faces, [a, b]);
        // Up from vertices: their faces.
        e.set_mode(Mode::Face);
        assert_eq!(e.selected_faces(), [a, b]);
    }

    #[test]
    fn a_cut_takes_every_selected_sector_or_face_it_crosses() {
        use editor::{Field, Mode, Selection, ViewMode};
        let mut app = test_app("shiny_rooms.mmp");
        app.editor.on = true;
        app.editor.view = ViewMode::Ortho(wire::Axis::TOP);
        // Three sectors Shift-clicked, C, then the cut's two ends clicked (as the editor's
        // input does): all three cut, by a line through the rooms and the hallway.
        app.editor.set_mode(Mode::Sector);
        app.editor.click(Some(Selection::Sector(0)), false);
        app.editor.click(Some(Selection::Sector(1)), true);
        app.editor.click(Some(Selection::Sector(2)), true);
        app.edit(Field::Cleave, 1.0);
        assert!(app.editor.cutting.is_some());
        app.editor.cut_point(Vec3::new(0.125, 0.0, -100.0));
        app.editor.cut_point(Vec3::new(0.125, 0.0, 100.0));
        app.cut();
        assert_eq!(app.editor.doc.sectors.len(), 6);
        app.travel(false);
        // Two floors selected in face mode, cut by one line: both in two, nothing else.
        app.editor.set_mode(Mode::Face);
        let floor = |app: &App, s: usize| app.editor.doc.sector_surfaces(s).find(|&f| app.editor.doc.surface_normal(f).y > 0.9).unwrap();
        let (a, b) = (floor(&app, 0), floor(&app, 2));
        app.editor.click(Some(Selection::Surface(a)), false);
        app.editor.click(Some(Selection::Surface(b)), true);
        let faces = app.editor.doc.surfaces.len();
        app.edit(Field::Cleave, 1.0);
        app.editor.cut_point(Vec3::new(0.125, 0.0, -100.0));
        app.editor.cut_point(Vec3::new(0.125, 0.0, 100.0));
        app.cut();
        assert_eq!(app.editor.doc.surfaces.len(), faces + 2, "{:?}", app.editor.status_for_tests());
        // Still selected, as numbered now: floors still.
        for f in app.editor.selected_faces() {
            assert!(app.editor.doc.surface_normal(f).y > 0.9);
        }
        assert_eq!(app.editor.selected_faces().len(), 2);
    }

    #[test]
    fn several_sectors_cleave_at_once_and_merge_back() {
        use editor::{Field, Selection, ViewMode};
        let mut app = test_app("shiny_rooms.mmp");
        app.editor.on = true;
        let original = app.editor.doc.clone();
        app.editor.view = ViewMode::Ortho(wire::Axis::TOP);
        app.editor.selection = Some(Selection::Sector(1));
        app.editor.cutting = Some(vec![Vec3::new(0.25, 0.0, -20.0), Vec3::new(0.25, 0.0, 5.0)]);
        app.edit(Field::Cut, 1.0);
        let halves = app.editor.doc.sectors.len();
        assert_eq!(halves, original.sectors.len() + 1);
        // Both halves selected, cut across: each is.
        let (lo, hi) = app.editor.sector_bounds(1);
        let z = (lo.z + hi.z) / 2.0 + 0.125;
        app.editor.select_all(vec![Selection::Sector(halves - 1), Selection::Sector(1)], false);
        app.editor.cutting = Some(vec![Vec3::new(lo.x - 1.0, 0.0, z), Vec3::new(hi.x + 1.0, 0.0, z)]);
        app.edit(Field::Cut, 1.0);
        assert_eq!(app.editor.doc.sectors.len(), halves + 2);
        // All four merged back into one (each pair convex together), as it was.
        let four = vec![Selection::Sector(halves - 1), Selection::Sector(halves), Selection::Sector(halves + 1), Selection::Sector(1)];
        app.editor.select_all(four, false);
        app.edit(Field::MergeSelected, 1.0);
        assert_eq!(app.editor.doc.sectors.len(), original.sectors.len(), "{:?}", app.editor.selected());
        assert_eq!(app.editor.selection, Some(Selection::Sector(1)));
        assert!(app.editor.multi.is_empty());
    }

    #[test]
    fn a_moved_sector_takes_the_corners_it_shares_and_the_things_in_it() {
        use editor::Selection;
        let mut app = test_app("shiny_rooms.mmp");
        let e = &mut app.editor;
        let corners: Vec<usize> = e.doc.sector_surfaces(1).flat_map(|f| e.doc.surfaces[f].corners.iter().map(|c| c.0)).collect();
        let shared = corners.iter().filter(|&&v| e.doc.sector_surfaces(0).any(|f| e.doc.surfaces[f].corners.iter().any(|c| c.0 == v))).count();
        assert!(shared > 0, "the hallway opens onto room_a");
        let before = e.doc.clone();
        e.select_all(vec![Selection::Sector(1)], false);
        let delta = Vec3::new(0.0, 0.5, 0.0);
        e.move_selection(delta, &app.world).unwrap();
        for &v in &corners {
            assert_eq!(app.editor.doc.vertices[v], before.vertices[v] + delta);
        }
        for (l, light) in app.editor.doc.lights.iter().enumerate() {
            let moved = if light.sector == 1 { delta } else { Vec3::ZERO };
            assert_eq!(light.position, before.lights[l].position + moved);
        }
    }

    #[test]
    fn meta_values_are_added_renamed_and_removed_and_found_by_number() {
        use editor::Selection;
        use editor_panel::Owner;
        let mut app = test_app("two_rooms.mmp");
        let owner = Owner::Sector(0);
        app.edit_with(|e, _| e.set_meta(owner, None, Some("wet"), Some("200")));
        assert!(app.editor.doc.sectors[0].options.contains(&"$wet=200".to_string()));
        app.edit_with(|e, _| e.set_meta(owner, Some(0), Some("damp"), None));
        app.edit_with(|e, _| e.set_meta(owner, Some(0), None, Some("10,20,30")));
        assert_eq!(app.editor.meta_values(owner), [("damp".to_string(), "10,20,30".to_string())]);
        assert!(app.editor.set_meta(owner, Some(0), Some("has space"), None).is_err());
        assert!(app.editor.set_meta(owner, Some(0), None, Some("wet")).is_err());
        app.edit_with(|e, _| e.set_meta(owner, Some(0), None, None));
        assert!(app.editor.meta_values(owner).is_empty());
        assert!(app.editor.broken.is_none());
        // Find by number (or name).
        let e = &app.editor;
        assert_eq!(e.find("sector 1"), Ok(Selection::Sector(1)));
        assert_eq!(e.find("f3"), Ok(Selection::Surface(3)));
        assert_eq!(e.find("vertex 2"), Ok(Selection::Vertex(2)));
        assert_eq!(e.find(&e.doc.entities[0].name.clone()), Ok(Selection::Entity(0)));
        assert!(e.find("sector 999").is_err() && e.find("nothing like it").is_err());
    }

    #[test]
    fn clicking_again_in_a_2d_view_goes_down_through_what_is_there() {
        use editor::{Mode, Selection, ViewMode};
        let mut app = test_app("shiny_rooms.mmp");
        app.set_size(640, 360);
        let e = &mut app.editor;
        e.set_mode(Mode::Face);
        e.view = ViewMode::Ortho(wire::Axis::TOP);
        let (lo, hi) = e.sector_bounds(0);
        e.ortho_center = (lo + hi) * 0.5;
        let o = e.ortho(640, 360).unwrap();
        let found = e.pick_2d_all(&o, &app.world, glam::Vec2::new(320.0, 180.0));
        // Seen from above: the ceiling first (nearest), then the floor.
        let normal_y = |s: &Selection| match s {
            Selection::Surface(f) => e.doc.surface_normal(*f).y,
            _ => 0.0,
        };
        assert!(found.len() >= 2, "{found:?}");
        assert!(normal_y(&found[0]) < -0.9, "{found:?}");
        assert!(found.iter().any(|s| normal_y(s) > 0.9));
        // In sector mode, the same place is the sector, once.
        e.set_mode(Mode::Sector);
        let sectors = e.pick_2d_all(&o, &app.world, glam::Vec2::new(320.0, 180.0));
        assert_eq!(sectors.iter().filter(|s| **s == Selection::Sector(0)).count(), 1);
    }

    #[test]
    fn a_cleaved_sector_merged_back_through_the_panel() {
        use editor::{Field, Pick, Selection, ViewMode};
        let mut app = test_app("shiny_rooms.mmp");
        app.editor.on = true;
        let original = app.editor.doc.clone();
        // The hallway cleaved lengthwise in the top view, then its new part merged back.
        app.editor.view = ViewMode::Ortho(wire::Axis::TOP);
        app.editor.selection = Some(Selection::Sector(1));
        app.editor.cutting = Some(vec![Vec3::new(0.25, 0.0, -20.0), Vec3::new(0.25, 0.0, 5.0)]);
        app.edit(Field::Cut, 1.0);
        let cut = app.editor.doc.clone();
        assert_eq!(cut.sectors.len(), original.sectors.len() + 1);
        let new = cut.sectors.len() - 1;
        app.editor.selection = Some(Selection::Sector(1));
        app.edit(Field::MergeSector, 1.0);
        assert_eq!(app.editor.picking, Some((1, Pick::MergeSector)));
        assert!(app.editor.panel().iter().any(|r| r.label == "Merge with a sector" && r.value == "click a face of it"));
        app.editor.hover = Some(Selection::Surface(cut.sector_surfaces(new).start));
        app.edit(Field::Picked, 1.0);
        assert_eq!(app.editor.picking, None);
        assert_eq!(app.editor.selection, Some(Selection::Sector(1)));
        assert_eq!(app.editor.doc.sectors.len(), original.sectors.len());
        assert_eq!(app.editor.doc.surfaces.len(), original.surfaces.len());
        app.frame().unwrap();
        // One undo brings the parts back; room_a with room_b (no opening between) is refused.
        app.travel(false);
        assert_eq!(app.editor.doc, cut);
        app.editor.selection = Some(Selection::Sector(0));
        app.edit(Field::MergeSector, 1.0);
        app.editor.hover = Some(Selection::Surface(cut.sector_surfaces(2).start));
        app.edit(Field::Picked, 1.0);
        assert_eq!((app.editor.picking, &app.editor.doc), (None, &cut));
    }

    #[test]
    fn a_light_kept_off_a_sector_and_a_face_through_the_panel() {
        use editor::{Excluder, Field, Pick, Selection};
        // A new level's room, lit by the flashlight: kept off the room, it's as if the
        // flashlight were off; one undo lights it again.
        let args = ["--level", "moose_exclusion_test.mmp", "--size", "64x36"].map(String::from);
        let src = editor::new_level_doc("moose_exclusion_test").unwrap().to_text();
        let mut app = App::open(&parse_options(args).unwrap(), Some(src)).unwrap();
        app.editor.on = true;
        // (The editor's panel and overlay off while measuring.)
        let brightness = |app: &mut App| {
            app.editor.on = false;
            app.frame().unwrap();
            app.editor.on = true;
            app.pixels.iter().map(|&p| (p >> 16 & 255) + (p >> 8 & 255) + (p & 255)).sum::<u32>()
        };
        let lit = brightness(&mut app);
        app.editor.selection = Some(Selection::Sector(0));
        assert!(app.editor.panel().iter().any(|r| r.label == "Lit by the flashlight" && r.value == "on"));
        app.edit(Field::FlashlightLights, 1.0);
        assert_eq!(app.editor.doc.sectors[0].options, ["exclude_lights=flashlight"]);
        assert!(app.editor.panel().iter().any(|r| r.label == "Lit by the flashlight" && r.value == "off"));
        // As dark as with the flashlight off (the room has only it and the ambient light).
        let dark = brightness(&mut app);
        app.settings.flashlight = false;
        let off = brightness(&mut app);
        app.settings.flashlight = true;
        assert!(dark < lit && dark == off, "{dark}, {off} with it off, of {lit}");
        app.travel(false);
        assert_eq!(brightness(&mut app), lit);

        // shiny_rooms: a face picks a level light to keep off, which is named for it;
        // clicked again, it lights the face again. Deleting a light takes it off the lists.
        let mut app = test_app("shiny_rooms.mmp");
        app.editor.on = true;
        app.editor.selection = Some(Selection::Surface(2));
        app.edit(Field::ExcludeLights, 1.0);
        assert_eq!(app.editor.picking, Some((2, Pick::Exclude(Excluder::Surface))));
        app.editor.hover = Some(Selection::Light(1));
        app.edit(Field::Picked, 1.0);
        assert!(app.editor.doc.lights[1].options.contains(&"name=light".to_string()));
        assert!(app.editor.doc.surfaces[2].options.contains(&"exclude_lights=light".to_string()));
        assert_eq!(app.world.face_excluded_lights[2], 1 << 1);
        // Still picking: the next click lights it again. (An edit drops what the pointer
        // is over; the next frame picks it again.)
        assert_eq!(app.editor.picking, Some((2, Pick::Exclude(Excluder::Surface))));
        app.editor.hover = Some(Selection::Light(1));
        app.edit(Field::Picked, 1.0);
        assert!(!app.editor.doc.surfaces[2].options.iter().any(|o| o.starts_with("exclude_lights")));
        app.editor.hover = Some(Selection::Light(1));
        app.edit(Field::Picked, 1.0);
        assert_eq!(app.world.face_excluded_lights[2], 1 << 1);
        app.editor.picking = None;
        app.editor.selection = Some(Selection::Light(1));
        app.edit(Field::Delete, 1.0);
        assert!(!app.editor.doc.surfaces[2].options.iter().any(|o| o.starts_with("exclude_lights")));
        assert_eq!(app.world.face_excluded_lights[2], 0);
        app.frame().unwrap();
    }

    #[test]
    fn undoing_what_the_pointer_is_over_drops_it() {
        use editor::{Field, Selection};
        let mut app = test_app("two_rooms.mmp");
        app.editor.on = true;
        let surfaces = app.editor.doc.surfaces.len();
        app.edit(Field::NewRoom, 1.0);
        assert_eq!(app.editor.doc.surfaces.len(), surfaces + 6);
        // The pointer over the new room's last surface, its sector selected: then undone in
        // the same frame (as Ctrl+Z is, after the pointer is picked), and drawn.
        let last = app.editor.doc.surfaces.len() - 1;
        app.editor.hover = Some(Selection::Surface(last));
        app.editor.selection = Some(Selection::Sector(app.editor.doc.sectors.len() - 1));
        app.travel(false);
        assert_eq!(app.editor.doc.surfaces.len(), surfaces);
        assert_eq!(app.editor.hover, None);
        draw_ui(&mut app, None, None, None, None, false, None);
        app.editor.panel();
        // Redone, the room is back, but what pointed into it isn't kept.
        app.travel(true);
        assert_eq!(app.editor.doc.surfaces.len(), surfaces + 6);
        draw_ui(&mut app, None, None, None, None, false, None);
        // A stale one set by hand isn't drawn or listed either.
        app.travel(false);
        app.editor.hover = Some(Selection::Surface(last));
        app.editor.selection = Some(Selection::Vertex(10_000));
        draw_ui(&mut app, None, None, None, None, false, None);
        app.editor.panel();
    }

    #[test]
    fn undo_and_redo_all_the_way_through_edits_that_add_and_remove_surfaces() {
        use editor::{Field, Selection};
        let mut app = test_app("two_rooms.mmp");
        app.editor.on = true;
        // Before every step, the pointer over the level's last surface and its last vertex
        // selected (as a frame picks them); after it, drawn (as the frame then is). What the
        // step took away must not be drawn.
        let aim = |app: &mut App| {
            let d = &app.editor.doc;
            app.editor.hover = Some(Selection::Surface(d.surfaces.len() - 1));
            app.editor.selection = Some(Selection::Vertex(d.vertices.len() - 1));
        };
        let draw = |app: &mut App| {
            draw_ui(app, None, None, None, None, false, None);
            app.editor.panel();
        };
        // The edits the level accepted.
        let mut made = 0;
        let mut edit = |app: &mut App, selection: Option<Selection>, field: Field| {
            aim(app);
            app.editor.selection = selection.or(app.editor.selection);
            let before = app.editor.doc.clone();
            app.edit(field, 1.0);
            made += (app.editor.doc != before) as usize;
            draw(app);
        };
        for k in 0..4 {
            edit(&mut app, None, Field::NewRoom);
            // Extrude a wall of the new room (selected first: New room selects the room).
            app.editor.selection = None;
            let room = app.editor.doc.sectors.len() - 1;
            let wall = app.editor.doc.sector_surfaces(room).start + 1;
            edit(&mut app, Some(Selection::Surface(wall)), Field::Extrude);
            // Every other time, delete the extension.
            if k % 2 == 1 {
                let last = app.editor.doc.sectors.len() - 1;
                edit(&mut app, Some(Selection::Sector(last)), Field::Delete);
            }
        }
        let start = test_app("two_rooms.mmp").editor.doc;
        let mut undone = 0;
        while app.editor.dirty() {
            aim(&mut app);
            app.travel(false);
            draw(&mut app);
            undone += 1;
        }
        assert_eq!(app.editor.doc, start);
        assert_eq!(undone, made);
        assert!(made >= 6, "{made} edits made");
        for _ in 0..undone {
            aim(&mut app);
            app.travel(true);
            draw(&mut app);
        }
    }

    #[test]
    fn every_material_draws_on_a_new_level_whatever_its_mesh_lacks() {
        // A new level's surfaces have texture coordinates only: no vertex colors or
        // normals. Each material, on all of them, still draws (what the mesh lacks reads 0).
        let args = ["--level", "moose_every_material_test.mmp", "--size", "64x36"].map(String::from);
        let options = parse_options(args).unwrap();
        let mut app = App::open(&options, Some(editor::new_level_doc("cheese").unwrap().to_text())).unwrap();
        for name in app.materials.names().to_vec() {
            for s in &mut app.editor.doc.surfaces {
                s.options = vec![format!("material={name}")];
            }
            app.rebuild().unwrap_or_else(|e| panic!("{name}: {e}"));
            app.frame().unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    #[test]
    fn the_material_creator_saves_a_material_as_its_own_file() {
        use material_edit::{Draft, Row};
        let mut app = test_app("two_rooms.mmp");
        // A scratch copy of the material files, so the real ones stay as they are.
        let dir = std::env::temp_dir().join("moose_material_creator_test");
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        for file in material_files_in(&app.assets.root().join("materials")) {
            std::fs::copy(&file, dir.join(file.file_name().unwrap())).unwrap();
        }
        let mut draft = Draft::new_material(&dir, app.materials.names());
        draft.typed(Row::Name, "road", &[]).unwrap();
        draft.def.shader = "basic_bumpy".into();
        draft.step(Row::Source(0), 1, &[]).unwrap();
        draft.typed(Row::Value(0), "4", &[]).unwrap();
        draft.step(Row::Source(1), 1, &[]).unwrap();
        draft.step(Row::Source(1), 1, &[]).unwrap();
        draft.typed(Row::Value(1), "bump_far", &[]).unwrap();
        draft.typed(Row::Fallback(1), "6", &[]).unwrap();
        app.material = Some(draft);
        assert_eq!(app.save_material().unwrap(), "saved road.mmat");
        let text = std::fs::read_to_string(dir.join("road.mmat")).unwrap();
        assert!(text.starts_with("MOOSEMATERIAL 2\nshader             basic_bumpy\n"), "{text}");
        assert!(text.contains("short              4\nfar                face:bump_far|6\n"), "{text}");
        assert!(app.materials.names().contains(&"road".to_string()));
        // Saved again it is written over; a new one by the same name is refused.
        assert!(!app.material.as_ref().unwrap().new);
        app.material.as_mut().unwrap().typed(Row::Value(0), "3", &[]).unwrap();
        app.save_material().unwrap();
        assert!(std::fs::read_to_string(dir.join("road.mmat")).unwrap().contains("short              3"));
        let mut twin = Draft::new_material(&dir, &[]);
        twin.typed(Row::Name, "road", &[]).unwrap();
        app.material = Some(twin);
        assert!(app.save_material().unwrap_err().contains("already a material 'road'"));
        // One that can't be drawn is refused, and the file stays as it was.
        let before = std::fs::read_to_string(dir.join("road.mmat")).unwrap();
        let id = app.materials.names().iter().position(|n| n == "road").unwrap() as u32;
        app.material = Some(app.material_draft(id));
        app.material.as_mut().unwrap().def.textures[1] = Some(moose_assets::TextureSource::File("nope.png".into()));
        assert!(app.save_material().is_err());
        assert_eq!(std::fs::read_to_string(dir.join("road.mmat")).unwrap(), before);
        // A material from a file keeps the comments at its top.
        let brick = app.materials.names().iter().position(|n| n == "brick").unwrap() as u32;
        assert!(app.material_draft(brick).comments[0].starts_with("# Walls."));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// `library` with a material `name` added, from its file's text.
    fn with_material(library: &mut MaterialLibrary, name: &str, body: &str) {
        library.add_file(Path::new(&format!("{name}.mmat")), &format!("MOOSEMATERIAL 2\n{body}\n")).unwrap();
    }

    #[test]
    fn inputs_are_read_from_faces_sectors_entities_the_level_and_lights() {
        use materials::Place;
        let mut app = test_app("two_rooms.mmp");
        // Materials whose input reads each source (`textured`'s detail: 0-255, over 255).
        let mut library = app.assets.materials().clone();
        for (name, source) in [
            ("by_face", "face:dirt|10"),
            ("by_sector", "sector:dirt|20"),
            ("by_entity", "entity:dirt|30"),
            ("by_level", "level:dirt|40"),
            ("by_light", "light:lamp|50"),
        ] {
            with_material(&mut library, name, &format!("shader textured\ntexture0 default.png\ndetail {source}"));
        }
        app.apply_materials(library).unwrap();
        let id = |name: &str| app.materials.names().iter().position(|n| n == name).unwrap() as u32;
        // Values on face 2, sector 1, entity 0 and the level (as a script will set them).
        let key = app.world.meta_keys.intern("dirt");
        app.world.faces[2].set(key, vec![102.0]);
        app.world.sectors[1].meta.set(key, vec![153.0]);
        app.world.entities[0].meta.set(key, vec![204.0]);
        app.world.meta.set(key, vec![255.0]);
        let table = app.materials.table(&app.shaders, &app.frame_settings(), &app.world);
        let detail = |name: &str, place: Place| {
            let r = table.get(id(name), false, false);
            (table.surface(r, place, &app.world).params.values[0] * 255.0).round()
        };
        let at = |face, sector, entity| Place { face, sector, entity };
        assert_eq!(detail("by_face", at(Some(2), Some(0), None)), 102.0);
        assert_eq!(detail("by_face", at(Some(3), Some(0), None)), 10.0);
        assert_eq!(detail("by_face", at(None, Some(0), Some(0))), 10.0);
        assert_eq!(detail("by_sector", at(None, Some(1), None)), 153.0);
        assert_eq!(detail("by_sector", at(None, Some(0), None)), 20.0);
        assert_eq!(detail("by_entity", at(None, Some(0), Some(0))), 204.0);
        assert_eq!(detail("by_entity", at(None, Some(0), Some(1))), 30.0);
        assert_eq!(detail("by_level", at(None, None, None)), 255.0);
        // No light is named lamp: its fallback.
        assert_eq!(detail("by_light", at(None, None, None)), 50.0);
    }

    #[test]
    fn back_light_is_an_engine_input_bump_programs_take_and_their_shaders_never_see() {
        use materials::Place;
        let mut app = test_app("two_rooms.mmp");
        let mut library = app.assets.materials().clone();
        let bumpy = "texture0 default.png\ntexture1 default.png";
        with_material(&mut library, "curb", &format!("shader basic_bumpy\n{bumpy}\nshort 4\nback_light 30"));
        with_material(&mut library, "by_face", &format!("shader random_sections\n{bumpy}\nback_light face:corner|0"));
        with_material(&mut library, "bricks", &format!("shader lit\n{bumpy}\nback_light 10"));
        app.apply_materials(library.clone()).unwrap();
        let id = |app: &App, name: &str| app.materials.names().iter().position(|n| n == name).unwrap() as u32;
        let key = app.world.meta_keys.intern("corner");
        app.world.faces[2].set(key, vec![90.0]);
        let table = app.materials.table(&app.shaders, &app.frame_settings(), &app.world);
        // As the sine of its angle, and the shader's own inputs as they were.
        let curb = &table.get(id(&app, "curb"), false, false).surface;
        assert!((curb.back_light - 0.5).abs() < 1e-6);
        assert_eq!(curb.params.values[0], 4.0);
        let bricks = &table.get(id(&app, "bricks"), false, false).surface;
        assert!((bricks.back_light - 10f32.to_radians().sin()).abs() < 1e-6);
        // From a face's meta value, as any input can be.
        let r = table.get(id(&app, "by_face"), false, false);
        let face = |f| table.surface(r, Place { face: Some(f), ..Place::default() }, &app.world).back_light;
        assert_eq!((face(2), face(3)), (1.0, 0.0));
        // The creator offers it after the shader's own inputs, and only where it's taken.
        let draft = app.material_draft(id(&app, "curb"));
        assert_eq!(draft.label(material_edit::Row::Source(2)), "Engine: back_light (number, degrees)");
        assert!(!draft.rows().contains(&material_edit::Row::Source(3)));
        let plain = app.materials.names().iter().position(|n| n == "default").unwrap() as u32;
        assert!(!app.material_draft(plain).rows().contains(&material_edit::Row::Source(1)));
        // A program that doesn't bump doesn't take it; an angle past 90 degrees is refused.
        let mut flat = library.clone();
        with_material(&mut flat, "flat", "shader textured\ntexture0 default.png\nback_light 10");
        let error = app.apply_materials(flat).unwrap_err();
        assert!(error.contains("doesn't take 'back_light' (only lit, basic_bumpy, colored_bumpy, random_sections, reflective_bumpy)"), "{error}");
        with_material(&mut library, "bent", &format!("shader basic_bumpy\n{bumpy}\nback_light 95"));
        assert!(app.apply_materials(library).unwrap_err().contains("0 to 90 degrees"));
    }

    #[test]
    fn a_named_lights_brightness_reaches_a_material() {
        let mut app = test_app("two_rooms.mmp");
        let mut library = app.assets.materials().clone();
        with_material(&mut library, "lamp_glow", "shader textured\ntexture0 default.png\ndetail light:lamp|50");
        app.apply_materials(library).unwrap();
        let id = app.materials.names().iter().position(|n| n == "lamp_glow").unwrap() as u32;
        // A light named lamp, as the level's first, at half strength.
        app.world.light_names = vec![Some("lamp".into())];
        app.lights.0.insert(0, moose_assets::Light::point(0, Vec3::ZERO, Vec3::new(0.5, 0.25, 0.0), 5.0));
        let value = |app: &App| {
            let table = app.materials.table(&app.shaders, &app.frame_settings(), &app.world);
            table.get(id, false, false).surface.params.values[0]
        };
        app.settings.level_lights = true;
        assert_eq!(value(&app), 0.5);
        // Off, it's dark.
        app.settings.level_lights = false;
        assert_eq!(value(&app), 0.0);
    }

    #[test]
    fn editing_moves_an_entity_and_undo_brings_it_back() {
        use editor::{Field, Selection};
        let mut app = test_app("shiny_rooms.mmp");
        let row = app.editor.doc.entities.iter().position(|e| e.name == "crate_a3").unwrap();
        app.editor.selection = Some(Selection::Entity(row));
        let world_index = |app: &App| app.world.entities.iter().position(|e| e.name == "crate_a3").unwrap();
        let start = app.world.entities[world_index(&app)].position;
        // One grid step (0.25 m) along x: the level is rebuilt with it there.
        app.edit(Field::X, 1.0);
        let moved = app.world.entities[world_index(&app)].position;
        assert_eq!(moved, start + Vec3::X * 0.25);
        assert_eq!(app.editor.doc.entities[row].position, moved);
        assert!(app.editor.dirty());
        // Past the room's wall (x = 4; an origin on it counts as inside): refused, and
        // nothing changes.
        app.editor.step = editor::STEPS.len() - 1;
        for _ in 0..3 {
            app.edit(Field::X, 1.0);
        }
        let stopped = app.world.entities[world_index(&app)].position.x;
        assert!(stopped <= 4.0, "left the level at {stopped}");
        assert_eq!(app.editor.doc.entities[row].position.x, stopped);
        // Undo all the way back, then redo one.
        while app.editor.dirty() {
            app.travel(false);
        }
        assert_eq!(app.world.entities[world_index(&app)].position, start);
        app.travel(true);
        assert_eq!(app.world.entities[world_index(&app)].position, moved);
    }

    #[test]
    fn sector_tools_grow_cut_and_add_rooms() {
        use editor::{Field, Selection, ViewMode};
        let mut app = test_app("two_rooms.mmp");
        let sectors = app.world.sectors.len();
        // room_a's back wall (z = 8, facing into the room) extruded 2 m: a new sector,
        // with its far end selected.
        let back = app
            .editor
            .doc
            .sector_surfaces(0)
            .find(|&i| {
                app.editor.doc.surfaces[i].adjoin.is_none()
                    && app.editor.doc.surface_normal(i).dot(Vec3::NEG_Z) > 0.99
            })
            .unwrap();
        app.editor.selection = Some(Selection::Surface(back));
        app.edit(Field::Extrude, 1.0);
        assert_eq!(app.world.sectors.len(), sectors + 1);
        assert!(matches!(app.editor.selection, Some(Selection::Surface(i)) if i != back));
        // Cut room_a in two in the top view, along x = 0.
        app.editor.selection = Some(Selection::Sector(0));
        app.editor.view = ViewMode::Ortho(wire::Axis::TOP);
        app.edit(Field::Cleave, 1.0);
        assert!(!app.editor.cut_point(Vec3::new(0.0, 1.0, -5.0)));
        assert!(app.editor.cut_point(Vec3::new(0.0, 1.0, 20.0)));
        app.edit(Field::Cut, 1.0);
        assert_eq!(app.world.sectors.len(), sectors + 2);
        // A room of its own, away from the level.
        app.editor.selection = None;
        app.editor.anchor = Vec3::new(30.0, 1.7, 30.0);
        app.edit(Field::NewRoom, 1.0);
        assert_eq!(app.world.sectors.len(), sectors + 3);
        assert!(matches!(app.editor.selection, Some(Selection::Sector(_))));
        // All undone.
        while app.editor.dirty() {
            app.travel(false);
        }
        assert_eq!(app.world.sectors.len(), sectors);
    }

    #[test]
    fn a_cleaves_ends_snap_to_vertices_with_ctrl() {
        use editor::{Field, Selection, ViewMode};
        let mut app = test_app("two_rooms.mmp");
        app.editor.on = true;
        // room_a (x from -4 to 4, z from 0 to 8) in the top view, the finest grid.
        app.editor.view = ViewMode::Ortho(wire::Axis::TOP);
        app.editor.ortho_center = Vec3::new(0.0, 0.0, 4.0);
        app.editor.step = 0;
        let (w, h) = (app.width as usize, app.height as usize);
        let o = app.editor.ortho(w, h).unwrap();
        // A few pixels off two opposite corners: on the grid, a little off them; with Ctrl,
        // on them.
        let off = glam::Vec2::new(2.0, -2.0);
        let (a, b) = (Vec3::new(-4.0, 0.0, 8.0), Vec3::new(4.0, 0.0, 0.0));
        let near = |p: Vec3| o.to_screen(p) + off;
        let grid = app.editor.cut_snap(&o, near(a), false);
        assert!(o.to_screen(grid).distance(o.to_screen(a)) > 0.5, "{grid}");
        let (sa, sb) = (app.editor.cut_snap(&o, near(a), true), app.editor.cut_snap(&o, near(b), true));
        assert!(o.to_screen(sa).distance(o.to_screen(a)) < 1e-3 && o.to_screen(sb).distance(o.to_screen(b)) < 1e-3);
        // Cleaved from corner to corner: through the room's own corners, so no new vertex.
        let (sectors, vertices) = (app.editor.doc.sectors.len(), app.editor.doc.vertices.len());
        app.editor.selection = Some(Selection::Sector(0));
        app.edit(Field::Cleave, 1.0);
        assert!(!app.editor.cut_point(sa));
        assert!(app.editor.cut_point(sb));
        app.edit(Field::Cut, 1.0);
        assert_eq!(app.editor.doc.sectors.len(), sectors + 1);
        assert_eq!(app.editor.doc.vertices.len(), vertices);
    }

    #[test]
    fn animated_models_move_and_the_editor_picks_their_animation() {
        use editor::{Field, Selection};
        let mut app = test_app("walker_rooms.mmp");
        let walker = |app: &App| app.world.entities.iter().position(|e| e.name == "walker").unwrap();
        // Posed in a copy of its model, which moves on with time.
        app.set_time(0.0);
        let e = &app.world.entities[walker(&app)];
        assert_ne!(e.mesh, e.model);
        let at = |app: &App| app.assets.mesh(app.world.entities[walker(app)].mesh).positions.clone();
        let start = at(&app);
        app.set_time(0.25);
        assert_ne!(at(&app), start);
        // Rebuilds reuse the copy.
        let row = app.editor.doc.entities.iter().position(|e| e.name == "walker").unwrap();
        app.editor.selection = Some(Selection::Entity(row));
        let label = |app: &App| {
            app.editor.panel().into_iter().find(|r| r.label == "Animation").map(|r| r.value)
        };
        assert_eq!(label(&app).as_deref(), Some("walk (template)"));
        let meshes = app.assets.meshes().len();
        app.edit(Field::Animation, 1.0);
        assert_eq!(label(&app).as_deref(), Some("idle"));
        app.edit(Field::Animation, 1.0);
        assert_eq!(label(&app).as_deref(), Some("none"));
        let e = &app.world.entities[walker(&app)];
        assert_eq!(e.mesh, e.model, "not animated: its model as it is");
        app.edit(Field::Animation, 1.0);
        assert_eq!(label(&app).as_deref(), Some("walk"), "its own, over its template's");
        // One new level mesh per rebuild, and no more copies.
        assert_eq!(app.assets.meshes().len(), meshes + 3);
        // Its shadow, blurred by its template; its own option only where it differs.
        let shadow = |app: &App| app.editor.panel().into_iter().find(|r| r.label == "Shadow").map(|r| r.value);
        assert_eq!(shadow(&app).as_deref(), Some("blurred (template)"));
        app.edit(Field::Shadow, 1.0);
        assert_eq!(shadow(&app).as_deref(), Some("hard"));
        assert_eq!(app.world.entities[walker(&app)].shadow, moose_assets::ShadowKind::Hard);
        app.edit(Field::Shadow, 1.0);
        app.edit(Field::Shadow, 1.0);
        assert_eq!(shadow(&app).as_deref(), Some("blurred (template)"));
        let row = app.editor.doc.entities.iter().position(|e| e.name == "walker").unwrap();
        assert!(!app.editor.doc.entities[row].options.iter().any(|o| o.starts_with("shadow=")));
    }

    #[test]
    fn hotkeys_bind_one_key_to_one_setting_and_not_the_games_keys() {
        let mut app = test_app("walker_rooms.mmp");
        assert!(app.bind(Setting::Bump, Key::W).contains("taken"));
        assert_eq!(app.binding(Setting::Bump), None);
        app.bind(Setting::Bump, Key::H);
        assert_eq!(app.binding(Setting::Bump), Some(Key::H));
        // The key moves to another setting; the setting takes another key.
        app.bind(Setting::ShadowMesh, Key::H);
        assert_eq!((app.binding(Setting::Bump), app.binding(Setting::ShadowMesh)), (None, Some(Key::H)));
        app.bind(Setting::ShadowMesh, Key::F7);
        // (Use has E from the start: see `bindings_from`.)
        assert_eq!(app.bindings, vec![(Key::E, Setting::Use), (Key::F7, Setting::ShadowMesh)]);
        app.unbind(Setting::ShadowMesh);
        assert_eq!(app.bindings, vec![(Key::E, Setting::Use)]);
        // Every setting and key is found again by its saved name.
        for setting in all_settings() {
            assert!(all_settings().iter().any(|s| format!("{s:?}") == format!("{setting:?}")));
        }
        assert_eq!(Key::named("f7"), Some(Key::F7));
        assert_eq!(Key::named(&Key::Key5.name()), Some(Key::Key5));
    }

    #[test]
    fn the_mesh_editor_sets_proxies_and_drops_unsaved_changes() {
        use editor::{Field, Selection};
        let mut app = test_app("walker_rooms.mmp");
        let row = app.editor.doc.entities.iter().position(|e| e.name == "walker").unwrap();
        app.editor.selection = Some(Selection::Entity(row));
        assert!(app.editor.panel().iter().any(|r| r.field == Some(Field::EditModel)));
        app.edit(Field::EditModel, 1.0);
        assert!(app.editor.model.is_some(), "opened on the walker");
        let model_id = app.assets.mesh_id("walker.mmdl").unwrap();
        let original = app.assets.mesh(model_id).clone();
        let proxies = |app: &App| app.assets.mesh(model_id).polygons.iter().filter(|p| p.flags.proxy()).count();
        // The first polygon (the hips' box, drawn) made a proxy: the model and the walker's
        // posed copy have it.
        app.edit(Field::PolygonPick, 1.0);
        assert_eq!(app.editor.model.as_ref().unwrap().polygon, Some(0));
        app.edit(Field::Proxy, 1.0);
        assert_eq!(proxies(&app), 43);
        let walker = app.world.entities.iter().find(|e| e.name == "walker").unwrap();
        assert!(app.assets.mesh(walker.mesh).polygons[0].flags.proxy());
        // Undone; then the hips' proxies removed and a box put back around them.
        app.travel(false);
        assert_eq!(proxies(&app), 42);
        app.edit(Field::RemoveProxies, 1.0);
        assert_eq!(proxies(&app), 36);
        app.edit(Field::PolygonPick, 1.0);
        app.edit(Field::ProxyBox, 1.0);
        assert_eq!(proxies(&app), 42);
        // Leaving asks first, then drops the changes: the model is as on disk.
        app.edit(Field::EditModel, 1.0);
        assert!(app.editor.model.is_some(), "refused once: unsaved changes");
        app.edit(Field::EditModel, 1.0);
        assert!(app.editor.model.is_none());
        assert_eq!(app.assets.mesh(model_id), &original);
        // Saving writes the tables (here to a scratch file).
        app.edit(Field::EditModel, 1.0);
        let path = std::env::temp_dir().join("moose_mesh_editor_test.mmdl");
        let model = app.editor.model.as_mut().unwrap();
        model.path = path.clone();
        model.polygon = Some(1);
        app.edit(Field::Proxy, 1.0);
        app.save_model();
        assert!(!app.editor.model.as_ref().unwrap().dirty());
        let saved = ModelDoc::parse(&path, &std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(saved.polygons[1].proxy());
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn a_vertex_that_bends_a_surface_is_kept_named_and_mended_by_splitting() {
        use editor::{Field, Selection};
        let mut app = test_app("two_rooms.mmp");
        // Vertex 0 is a corner of room_a's floor (-4, 0, 8): raised, the floor bends. The
        // move is the artist's: kept, the level drawn as it last loaded, the problem named.
        app.editor.selection = Some(Selection::Vertex(0));
        let before = app.editor.doc.clone();
        let polygons = app.assets.mesh(app.world.geometry).polygons.len();
        app.edit(Field::Y, 1.0);
        assert_ne!(app.editor.doc, before);
        let why = app.editor.broken.clone().expect("the level won't load");
        assert_eq!(why, "face 0 of sector 0: polygon is not planar");
        // Undone, it loads again.
        app.travel(false);
        assert_eq!(app.editor.doc, before);
        assert!(app.editor.broken.is_none());
        // Redone, then the bent faces split into triangles: flat, and it loads.
        app.travel(true);
        let bent: Vec<usize> = (0..app.editor.doc.surfaces.len())
            .filter(|&f| app.editor.doc.surfaces[f].corners.iter().any(|c| c.0 == 0) && app.editor.doc.surfaces[f].corners.len() > 3)
            .collect();
        app.editor.selection = None;
        app.editor.select_all(bent.iter().map(|&f| Selection::Surface(f)).collect(), false);
        app.edit(Field::Triangulate, 1.0);
        // Every face is flat now (the floor raised there leaves the spawn point under it,
        // which is the next thing to fix: the loader says so).
        assert!(bent.iter().all(|&f| app.editor.doc.surfaces[f].corners.len() == 3));
        let why = app.editor.broken.clone().unwrap_or_default();
        assert!(!why.contains("planar"), "{why}");
        // Lowered back, it all loads, in triangles.
        app.editor.select_all(vec![Selection::Vertex(0)], false);
        app.edit(Field::Y, -1.0);
        assert!(app.editor.broken.is_none(), "{:?}", app.editor.broken);
        assert!(app.assets.mesh(app.world.geometry).polygons.len() > polygons);
    }

    #[test]
    fn lights_and_things_are_placed_and_changed() {
        use editor::{Field, Selection};
        let mut app = test_app("two_rooms.mmp");
        let (lights, entities, spawns) = (
            app.lights.0.len(),
            app.world.entities.len(),
            app.world.spawn_points.len(),
        );
        // In the middle of room_a.
        app.editor.anchor = Vec3::new(0.0, 2.0, 4.0);
        for field in [Field::AddLight, Field::AddProp, Field::AddSpawn] {
            app.editor.selection = None;
            app.edit(field, 1.0);
        }
        assert_eq!(app.lights.0.len(), lights + 1);
        assert_eq!(app.world.entities.len(), entities + 1);
        assert_eq!(app.world.spawn_points.len(), spawns + 1);
        // The light: moved down the hallway it follows into, made a spot, aimed.
        let light = app.editor.doc.lights.len() - 1;
        app.editor.selection = Some(Selection::Light(light));
        app.editor.step = editor::STEPS.len() - 1; // 1 m
        for _ in 0..6 {
            app.edit(Field::Z, -1.0);
        }
        let hallway = app.editor.doc.sectors.iter().position(|s| s.name == "hallway").unwrap();
        assert_eq!(app.editor.doc.lights[light].sector, hallway);
        app.edit(Field::Spot, 1.0);
        app.edit(Field::Pitch, 1.0);
        let (dir, _, _) = app.editor.doc.lights[light].spot.unwrap();
        assert!(dir.y > -1.0 + 1e-3, "aimed up from straight down");
        assert!(app.lights.0.iter().any(|l| !l.is_point()));
        app.edit(Field::Delete, 1.0);
        assert_eq!(app.lights.0.len(), lights);
        // The level's ambient light.
        app.editor.selection = None;
        app.edit(Field::AmbientRed, 5.0);
        assert!(app.world.ambient.x > app.world.ambient.y);
    }

    #[test]
    fn the_sun_turns() {
        use editor::Field;
        let mut app = test_app("sunny_rooms.mmp");
        let before = app.editor.doc.directional[0].direction;
        app.editor.selection = None;
        app.edit(Field::SunYaw, 1.0);
        app.edit(Field::SunPitch, 1.0);
        let after = app.editor.doc.directional[0].direction;
        assert!(before.normalize().angle_between(after.normalize()) > 0.1);
        assert!(app.lights.0.iter().any(|l| l.directional && l.direction.angle_between(after.normalize()) < 1e-3));
    }

    #[test]
    fn textures_move_on_a_surface_and_map_flat_again() {
        use editor::{Field, Selection};
        let mut app = test_app("shiny_rooms.mmp");
        let uv = app.editor.doc.attributes.iter().position(|a| a.name == "uv").unwrap();
        let wall = app
            .editor
            .doc
            .surfaces
            .iter()
            .position(|s| s.adjoin.is_none() && s.corners.len() == 4)
            .unwrap();
        let uvs = |app: &App| -> Vec<Vec<String>> {
            app.editor.doc.surfaces[wall]
                .corners
                .iter()
                .map(|(_, rows)| app.editor.doc.attributes[uv].values[rows[uv]].clone())
                .collect()
        };
        let original = uvs(&app);
        app.editor.selection = Some(Selection::Surface(wall));
        app.edit(Field::TextureU, 1.0);
        let shifted = uvs(&app);
        assert_ne!(shifted, original);
        // Mapped flat again: as the level was made.
        app.edit(Field::TextureProject, 1.0);
        let flat: Vec<Vec<f32>> = uvs(&app)
            .iter()
            .map(|row| row.iter().map(|t| t.parse().unwrap()).collect())
            .collect();
        let made: Vec<Vec<f32>> = original
            .iter()
            .map(|row| row.iter().map(|t| t.parse().unwrap()).collect())
            .collect();
        assert_eq!(flat, made);
        // Flipped across, u mirrors about the middle and v stays; flipped down, the other
        // way round; each twice, as it was.
        let numbers = |app: &App| -> Vec<[f32; 2]> {
            uvs(app).iter().map(|r| [r[0].parse().unwrap(), r[1].parse().unwrap()]).collect()
        };
        let start = numbers(&app);
        let middle = start.iter().fold([0.0, 0.0], |m, t| [m[0] + t[0], m[1] + t[1]]).map(|c| c / start.len() as f32);
        for (field, k) in [(Field::TextureFlipAcross, 0), (Field::TextureFlipDown, 1)] {
            app.edit(field, 1.0);
            for (a, b) in start.iter().zip(numbers(&app)) {
                assert!((b[k] - (2.0 * middle[k] - a[k])).abs() < 1e-3, "{a:?} became {b:?}");
                assert!((b[1 - k] - a[1 - k]).abs() < 1e-3, "{a:?} became {b:?}");
            }
            app.edit(field, 1.0);
            for (a, b) in start.iter().zip(numbers(&app)) {
                assert!((a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3, "{a:?} came back {b:?}");
            }
        }
        assert!(app.editor.panel().iter().any(|r| r.label == "Texture flip across"));
        assert!(app.editor.panel().iter().any(|r| r.label == "Texture flip down"));
    }

    #[test]
    fn texture_numbers_read_back_and_take_typed_values_and_fine_steps() {
        use editor::{Field, Selection};
        let mut app = test_app("shiny_rooms.mmp");
        let wall = 2;
        app.editor.selection = Some(Selection::Surface(wall));
        // Mapped flat (as the test levels are): no offset, 2 m a repeat, square, unturned.
        let m = app.editor.texture_mapping(wall).unwrap();
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert!(close(m.offset.x, 0.0) && close(m.offset.y, 0.0), "{m:?}");
        assert!(close(m.size.x, 2.0) && close(m.size.y, 2.0) && close(m.turn, 0.0) && close(m.shear, 0.0), "{m:?}");
        let row = |app: &App, label: &str| app.editor.panel().into_iter().find(|r| r.label == label).unwrap().value;
        assert_eq!(row(&app, "Texture size across"), "2.0000 m");
        // Typed: sizes and the turn about the middle, offsets as they are.
        let middle = |app: &App| {
            let m = app.editor.texture_mapping(wall).unwrap();
            let d = &app.editor.doc;
            let points = d.surface_points(wall);
            let n = d.surface_normal(wall);
            let q = points.iter().map(|&p| editor_flat(p, n)).sum::<glam::Vec2>() / points.len() as f32;
            m.at(q)
        };
        let start = middle(&app);
        app.type_value(Field::TextureSizeU, "1.5 m");
        app.type_value(Field::TextureTurn, "30°");
        let m = app.editor.texture_mapping(wall).unwrap();
        assert!(close(m.size.x, 1.5) && close(m.size.y, 2.0) && close(m.turn, 30.0), "{m:?}");
        assert!(middle(&app).distance(start) < 1e-3);
        app.type_value(Field::TextureU, "0.3");
        assert!(close(app.editor.texture_mapping(wall).unwrap().offset.x, 0.3));
        assert_eq!(row(&app, "Texture turn"), "30.00°");
        // Not a number, or a zero size: nothing changes.
        let before = app.editor.doc.clone();
        app.type_value(Field::TextureSizeV, "big");
        app.type_value(Field::TextureSizeV, "0");
        assert_eq!(app.editor.doc, before);
        // Fine steps (Alt): a 128th of a repeat, a degree.
        app.editor.fine = true;
        app.edit(Field::TextureU, 1.0);
        let m = app.editor.texture_mapping(wall).unwrap();
        assert!(close(m.offset.x, 0.3 + 1.0 / 128.0), "{m:?}");
        app.edit(Field::TextureTurn, 1.0);
        let m = app.editor.texture_mapping(wall).unwrap();
        assert!(close(m.turn, 31.0), "{m:?}");
        // Flipped (a negative size), read and written back as it is: nothing moves.
        app.editor.fine = false;
        app.edit(Field::TextureFlipDown, 1.0);
        let uvs = app.editor.doc.clone();
        let m = app.editor.texture_mapping(wall).unwrap();
        app.editor.set_texture_mapping(wall, m, false);
        let uv_at = |d: &moose_assets::LevelDoc| -> Vec<[f32; 2]> {
            d.surfaces[wall].corners.iter().map(|(_, r)| {
                let t = &d.attributes[1].values[r[1]];
                [t[0].parse().unwrap(), t[1].parse().unwrap()]
            }).collect()
        };
        for (x, y) in uv_at(&uvs).iter().zip(uv_at(&app.editor.doc)) {
            assert!(close(x[0], y[0]) && close(x[1], y[1]), "{x:?} became {y:?}");
        }
    }

    /// A point's flat coordinates (meters) on a surface facing `normal`, as the editor's.
    fn editor_flat(p: Vec3, normal: Vec3) -> glam::Vec2 {
        let a = normal.abs();
        let (u, v) = if a.y >= a.x && a.y >= a.z { (p.x, p.z) } else if a.x >= a.z { (p.z, -p.y) } else { (p.x, -p.y) };
        glam::Vec2::new(u, v)
    }

    #[test]
    fn copies_paste_where_the_view_is() {
        use editor::{Field, Selection};
        let mut app = test_app("two_rooms.mmp");
        let crate_row = app
            .editor
            .doc
            .entities
            .iter()
            .position(|e| e.kind == moose_assets::EntityKind::Prop)
            .unwrap();
        app.editor.selection = Some(Selection::Entity(crate_row));
        app.editor.copy();
        let count = app.world.entities.len();
        app.editor.anchor = Vec3::new(1.0, 0.0, 5.0);
        app.edit(Field::Paste, 1.0);
        assert_eq!(app.world.entities.len(), count + 1);
        assert!(app.world.entities.iter().any(|e| e.position == Vec3::new(1.0, 0.0, 5.0)));
    }

    #[test]
    fn a_refused_edit_points_at_the_problem() {
        use editor::{Field, Selection};
        let mut app = test_app("two_rooms.mmp");
        // Raising a floor corner bends the floor: the loader names a surface.
        app.editor.selection = Some(Selection::Vertex(0));
        app.editor.find_problem("");
        app.edit(Field::Y, 1.0);
        let why = format!("{:?}", app.editor.problem_for_tests());
        assert!(why.contains("Surface"), "{why}");
    }

    #[test]
    fn use_has_e_until_the_hotkeys_say_otherwise() {
        assert_eq!(bindings_from(""), [(Key::E, Setting::Use)]);
        assert_eq!(bindings_from("F Flashlight\n"), [(Key::F, Setting::Flashlight), (Key::E, Setting::Use)]);
        // Bound to another key, or E given to something else: left as they are.
        assert_eq!(bindings_from("T Use\nF Flashlight\n"), [(Key::T, Setting::Use), (Key::F, Setting::Flashlight)]);
        assert_eq!(bindings_from("E Fly\n"), [(Key::E, Setting::Fly)]);
        // The keys that rolled the view are free to bind; the game's own still aren't.
        assert_eq!(bindings_from("Q Hud\nW Fly\n"), [(Key::Q, Setting::Hud), (Key::E, Setting::Use)]);
        // Pressed, it is what the scripts are told this frame, and its row shows its key.
        let mut app = test_app("two_rooms.mmp");
        assert_eq!(app.value(Setting::Use), "E");
        assert!(!app.using);
        app.change(Setting::Use, 1);
        assert!(app.using);
        app.unbind(Setting::Use);
        assert_eq!(app.value(Setting::Use), "no key");
        assert_eq!(app.bind(Setting::Use, Key::W), "W is taken: the game uses it");
        assert_eq!(app.bind(Setting::Use, Key::Q), "Q bound to Use what you look at");
    }

    #[test]
    fn a_level_needs_a_spawn_point() {
        use editor::{Field, Selection};
        let mut app = test_app("two_rooms.mmp");
        let spawn = app.editor.doc.entities.iter().position(|e| e.kind == moose_assets::EntityKind::Spawn).unwrap();
        app.editor.selection = Some(Selection::Entity(spawn));
        app.edit(Field::Delete, 1.0);
        assert!(app.editor.doc.entities.iter().any(|e| e.kind == moose_assets::EntityKind::Spawn));
        assert!(!app.editor.dirty());
    }

    #[test]
    fn duplicates_get_their_own_names() {
        use editor::{Field, Selection};
        let mut app = test_app("two_rooms.mmp");
        let row = app.editor.doc.entities.iter().position(|e| e.kind != moose_assets::EntityKind::Spawn).unwrap();
        let name = app.editor.doc.entities[row].name.clone();
        let count = app.world.entities.len();
        app.editor.selection = Some(Selection::Entity(row));
        app.edit(Field::Duplicate, 1.0);
        app.edit(Field::Duplicate, 1.0);
        assert_eq!(app.world.entities.len(), count + 2);
        let names: std::collections::HashSet<_> = app.editor.doc.entities.iter().map(|e| e.name.clone()).collect();
        assert_eq!(names.len(), app.editor.doc.entities.len(), "names are unique");
        assert!(names.contains(&format!("{}_2", name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('_'))));
    }

    #[test]
    fn menu_values_step_and_wrap() {
        let list = [0.0, 0.5, 1.0, 2.0];
        assert_eq!(cycle(&list, 0.5, 1), 1.0);
        assert_eq!(cycle(&list, 0.5, -1), 0.0);
        assert_eq!(cycle(&list, 2.0, 1), 0.0);
        assert_eq!(cycle(&list, 0.0, -1), 2.0);
        // A value not in the list goes to the nearest one that way.
        assert_eq!(cycle(&list, 0.7, 1), 1.0);
        assert_eq!(cycle(&list, 0.7, -1), 0.5);
        assert_eq!(cycle(&list, 5.0, 1), 0.0);
        // Infinity (the steep limit's "off") is found too.
        assert_eq!(cycle(&STEEP_LIMITS, f32::INFINITY, 1), STEEP_LIMITS[0]);
        assert_eq!(cycle(&STEEP_LIMITS, f32::INFINITY, -1), 1.0);
    }

    #[test]
    fn the_level_list_finds_the_levels() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
        let levels = level_files(root);
        for name in ["shiny_rooms.mmp", "sunny_rooms.mmp", "two_rooms.mmp"] {
            assert!(levels.iter().any(|l| l == name), "{name} in {levels:?}");
        }
        assert!(levels.is_sorted());
    }

    #[test]
    fn every_page_is_reachable_and_named() {
        for page in Page::ALL {
            assert_eq!(Page::named(page.name()), Some(page));
            // The level list, the materials and the material creator are made by the app.
            let made = matches!(page, Page::Levels | Page::Materials | Page::Material);
            assert!(made || !page.items().is_empty());
            // The materials (and the material creator) open from the editor.
            if !matches!(page, Page::Main | Page::Materials | Page::Material) {
                assert!(Page::Main.items().contains(&Item::Open(page)), "{page:?}");
            }
        }
    }
}

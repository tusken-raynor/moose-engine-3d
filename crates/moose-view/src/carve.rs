//! Shadows carved out of polygons: each polygon a shadow-casting light reaches is split, in
//! world space, into pieces the light reaches, pieces in its full shadow, and pieces in its
//! soft shadow (with how much of it reaches their vertices). The view keeps the polygon
//! whole and hands the shadowed pieces to the rasterizer as its shadow pieces
//! ([`ShadowPiece`](crate::ShadowPiece)), which it draws into a shadow buffer pixel by pixel
//! as it shades the polygon: a shadow's edge is exact at any resolution, whatever the
//! spacing of the polygon's sample points.
//!
//! What blocks a light:
//!
//! - **Portals.** Light enters a sector beyond its own only through the openings between
//!   them: from the light, each opening seen through the ones before it is a window, and
//!   only what lies within some window into its sector is lit.
//! - **Occluders.** An entity with an [`Occluder`] shape casts a shadow volume per polygon
//!   of the shape facing the light: the region beyond it, within the planes through the
//!   light and its edges. A convex shape's polygons facing the light don't overlap as seen
//!   from it, so their volumes together are exactly the shape's shadow.
//!
//! Pieces meet without gaps: a cut's points are computed once and shared by the pieces on
//! both sides, and every edge that is part of a longer one is walked along the longer one's
//! line ([`PieceEdge::Line`]), as its neighbors walk it.

use std::collections::HashMap;
use std::ops::Range;

use glam::Vec3;

use moose_assets::{ShadowKind, Assets, Light, Mesh, MeshId};
use moose_scene::{Occluder, World};

use crate::clip::Edge;
use crate::frame::{ShadowSoft, ShadowWedge};

/// Floats in a record before its weights (clip x, y, w, world x, y, z).
#[cfg(test)]
const RECORD_FLOATS: usize = 6;

/// Distance within which a point counts as on a cutting plane, in meters.
const ON_PLANE: f32 = 1e-5;
/// How far past an occluder's polygon a point must be to be in its shadow, in meters, so
/// the occluder's own faces (and what touches them) aren't shadowed by it.
const CAP_BIAS: f32 = 1e-3;
/// How close to a window's plane both ends of a later window's edge are to be along it, in
/// meters (clipping puts them on it, up to rounding).
const ON_WINDOW_PLANE: f32 = 1e-3;
/// Limit on portals followed from a light.
const MAX_DEPTH: u16 = 16;
/// Most shadow slots (the bits of a shadow mask).
pub const MAX_SHADOW_SLOTS: u8 = 32;

/// A half-space: points with `normal · p + offset > 0`, in world space.
#[derive(Clone, Copy, Debug)]
struct Half {
    normal: Vec3,
    offset: f32,
}

impl Half {
    fn distance(&self, p: Vec3) -> f32 {
        self.normal.dot(p) + self.offset
    }

    /// The other side.
    fn flip(self) -> Half {
        Half {
            normal: -self.normal,
            offset: -self.offset,
        }
    }
}

/// Where a light comes from, as carving sees it: a point (a light's center, with the
/// radius of its source), or a direction (a directional light: the way its light travels,
/// and the sine of its source's angular radius). Everything carving asks of a light is
/// asked of this, so point lights, spot lights and directional lights carve alike.
#[derive(Clone, Copy, Debug)]
enum Source {
    Point { at: Vec3, radius: f32 },
    Distant { toward: Vec3, spread: f32 },
}

impl Source {
    fn of(light: &Light) -> Source {
        if light.directional {
            Source::Distant {
                toward: light.direction,
                spread: light.radius,
            }
        } else {
            Source::Point {
                at: light.position,
                radius: light.radius,
            }
        }
    }

    /// Whether its source has a size (casts soft shadows).
    fn soft(&self) -> bool {
        match *self {
            Source::Point { radius, .. } => radius > 0.0,
            Source::Distant { spread, .. } => spread > 0.0,
        }
    }

    /// The way light travels from it to `p` (not unit length for a point).
    fn ray(&self, p: Vec3) -> Vec3 {
        match *self {
            Source::Point { at, .. } => p - at,
            Source::Distant { toward, .. } => toward,
        }
    }

    /// Whether the plane through `p` facing `normal` faces the light (clearly).
    fn faces(&self, normal: Vec3, p: Vec3) -> bool {
        match *self {
            Source::Point { at, .. } => normal.dot(at - p) > ON_PLANE,
            Source::Distant { toward, .. } => normal.dot(toward) < -1e-6,
        }
    }

    /// The plane through the edge `a`-`b` and the light (for a directional light, along
    /// its direction), facing `inside`; `None` if the edge is seen end-on.
    fn through(&self, a: Vec3, b: Vec3, inside: Vec3) -> Option<Half> {
        let n = match *self {
            Source::Point { at, .. } => (a - at).cross(b - at),
            Source::Distant { toward, .. } => (b - a).cross(toward),
        };
        let len = n.length();
        if len < 1e-9 {
            return None;
        }
        let n = if n.dot(inside - a) < 0.0 { -n / len } else { n / len };
        Some(Half {
            normal: n,
            offset: -n.dot(a),
        })
    }

    /// The planes through the edge `a`-`b` that graze the source on either side, turned
    /// about the edge from `hard` (the plane through the edge and the source's center,
    /// facing into the shadow): the outer one with the source wholly outside it, the inner
    /// one with it wholly inside, both facing into the shadow. `None` if the source has no
    /// size, or the edge's line passes through it.
    ///
    /// The outer plane turns no further than keeps the points `keep` (the occluder's) on
    /// its shadow side. It would pass through the occluder where the source straddles the
    /// plane of a face next to the edge (a light level with a crate's top, say): from part
    /// of the source that face is turned away, and its edge is no outline. There the soft
    /// edge would be all on one side of that plane, and cut through the occluder's own
    /// shadow; stopped at the face's plane, it fades from there instead.
    fn grazing(&self, a: Vec3, b: Vec3, hard: Half, keep: &[Vec3]) -> Option<(Half, Half)> {
        let u = (b - a).normalize();
        // Toward the source from the edge's line, square to it; and the sine of the angle
        // the source's radius subtends from the line.
        let (c, sin) = match *self {
            Source::Point { at, radius } => {
                let c = (at - a) - u * u.dot(at - a);
                (c, radius / c.length())
            }
            Source::Distant { toward, spread } => {
                let c = -toward + u * u.dot(toward);
                (c, spread / c.length())
            }
        };
        if !(sin > 0.0 && sin < 0.999) {
            return None;
        }
        let w = u.cross(hard.normal);
        let side = w.dot(c).signum();
        // Turned by that angle, either way: the source's center is then its radius from it.
        let plane = |s: f32| {
            let m = hard.normal * (1.0 - s * s).sqrt() + w * s;
            Half {
                normal: m,
                offset: -m.dot(a),
            }
        };
        // The outer plane turns toward `away`: at most as far as the first point of `keep`
        // it would pass.
        let away = -w * side;
        let mut outer = sin.asin();
        for &p in keep {
            let q = p - a;
            let toward = -away.dot(q);
            if toward > 1e-6 {
                outer = outer.min(hard.normal.dot(q).max(0.0).atan2(toward));
            }
        }
        Some((plane(-outer.sin() / side), plane(sin / side)))
    }
}

/// How the edge leaving a piece's vertex is walked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PieceEdge {
    /// As the clipper left it: one of the source polygon's edges, whole, or along a clip
    /// plane (see [`Edge`]).
    Clip(Edge),
    /// Along the line through these two clip-space points `(x, y, w)`: the whole edge it is
    /// part of, or a cut.
    Line(Vec3, Vec3),
}

/// A piece of a carved polygon: `count` records from `start` in the carver's buffer, the
/// shadow slots of the lights it is in the full shadow of, those of the beams it is inside
/// the pyramid of (see [`Light::beam`]), and the soft shadows it is in (`volume_count`
/// volume indices from `first_volume` in the carver's list): there a light is partly
/// covered.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Piece {
    start: u32,
    count: u32,
    pub shadowed: u32,
    pub beamed: u32,
    /// The shadow slots of the lights it is in the hard shadow of a caster whose shadows
    /// are blurred (see `ShadowKind::Blurred`): the renderer blurs it, so it is not in
    /// their full shadow (`shadowed`), and other volumes still carve it.
    pub blurred: u32,
    first_volume: u32,
    volume_count: u32,
}

/// The soft edge of a shadow along one outline edge of an occluder, from a light with a
/// size: the region between two planes through the edge that graze the light's sphere on
/// opposite sides. On the outer one (distance 0) the edge starts to cover the light; on the
/// inner one it covers all of it. Points past the inner plane, on the shadow's side, have
/// positive distances to both.
#[derive(Clone, Copy, Debug)]
struct Wedge {
    outer: Half,
    inner: Half,
}

impl Wedge {
    /// Its planes, for the renderer (see [`ShadowWedge`]).
    fn shadow(&self) -> ShadowWedge {
        let plane = |h: Half| h.normal.extend(h.offset);
        ShadowWedge { outer: plane(self.outer), inner: plane(self.inner) }
    }
}

/// A polygon being carved: the sectors it is in (an entity's may be several), the entity
/// it belongs to (level polygons belong to none), and its plane in world space: its normal,
/// facing its front, and a point on it.
pub(crate) struct Receiver<'a> {
    pub sectors: &'a [u32],
    pub entity: Option<u32>,
    pub normal: Vec3,
    pub point: Vec3,
    /// Which parts of the lights' shadows to carve.
    pub parts: Parts,
    /// Carve beams (see [`Light::beam`]): not in reflections, where they are lit at sample
    /// points.
    pub beams: bool,
    /// Carve every shadow hard, from the lights' centers (in reflections, where they cost
    /// less and show less).
    pub hard: bool,
}

/// Which parts of the lights' shadows [`Carver::carve`] carves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Parts {
    /// All of every light's.
    All,
    /// Only what never changes, of the lights with these shadow slot bits (static lights):
    /// their windows and static occluders. No other light's.
    Static(u32),
    /// All of every light's, except the lights with these shadow slot bits, whose static
    /// parts are cached: only their moving occluders.
    Cached(u32),
    /// Only beams' pyramids (see [`Light::beam`]): no shadows.
    Beams,
}

/// The shadow of a static light on a static polygon: its static parts (windows and static
/// occluders), carved once in world space and kept (see [`Carver::cached`]).
#[derive(Default)]
pub(crate) struct Cached {
    /// Every point of the polygon is in the light's full shadow.
    pub full: bool,
    /// Its shadow pieces: ranges of `vertices`, and of `piece_soft` (the soft edges each
    /// is in; none if it is in full shadow).
    pub pieces: Vec<(Range<u32>, Range<u32>)>,
    pub vertices: Vec<CachedVertex>,
    /// Indices into `soft`, per piece.
    piece_soft: Vec<u32>,
    /// Soft edges: ranges of `wedges`, and whether each is a window's.
    soft: Vec<(Range<u32>, bool)>,
    wedges: Vec<Wedge>,
}

impl Cached {
    /// Piece soft edges `soft` (see [`Cached::pieces`]), appended to `softs` and `wedges`
    /// for the renderer to take at each pixel.
    pub fn softs(&self, soft: &Range<u32>, softs: &mut Vec<ShadowSoft>, wedges: &mut Vec<ShadowWedge>) {
        for &i in &self.piece_soft[soft.start as usize..soft.end as usize] {
            let (w, window) = &self.soft[i as usize];
            let start = wedges.len() as u32;
            wedges.extend(self.wedges[w.start as usize..w.end as usize].iter().map(Wedge::shadow));
            softs.push(ShadowSoft { wedges: start..wedges.len() as u32, window: *window });
        }
    }

}

/// A vertex of a cached shadow piece: where it is, and how the edge leaving it is walked.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CachedVertex {
    pub world: Vec3,
    pub edge: CachedEdge,
}

/// How a cached piece's edge is walked, whatever the polygon is clipped to on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CachedEdge {
    /// Along the polygon's edge from its vertex `n` (in its own order), as the polygon
    /// walks it.
    Polygon(u16),
    /// Along the line through these two world points: a cut, which the piece on its
    /// other side shares.
    Line(Vec3, Vec3),
}

/// What a static light's cached shadows were carved for: they are kept while it's the
/// same.
#[derive(Clone, Copy, PartialEq)]
struct CacheKey {
    position: Vec3,
    direction: Vec3,
    radius: f32,
    range: f32,
    cos_outer: f32,
}

/// An edge of a volume's outline, for blurring hard shadows (see [`Carver::penumbra_width`]):
/// the region's plane through it, and its ends.
#[derive(Clone, Copy)]
struct VolumeEdge {
    plane: Half,
    caster: (Vec3, Vec3),
}

/// A window into a sector from a light: its planes through the light (to clip windows seen
/// through it) and its volume.
type Window = (Range<u32>, u32);

/// A window's edge, for the windows seen through it: its plane through the light (facing
/// into the window), and its soft edge's wedge (outer and inner planes, facing into the
/// shadow), or `None` if it is hard. An edge of a window beyond along the same plane is the
/// same edge: it takes the wedge (or is hard) as this one, turned about the edge that casts
/// it, not about where clipping put it.
type WindowEdge = (Half, Option<(Half, Half)>);

/// A window's edge that takes the wedge of the window it is seen through's edge along the
/// same plane (see [`WindowEdge`]): its ends, and that wedge.
type InheritedWedge = ((Vec3, Vec3), (Half, Half));

/// A shadow-casting light, for one frame.
struct Caster {
    bit: u32,
    /// Its light never moves or changes.
    is_static: bool,
    source: Source,
    range: f32,
    /// Its light, for its range and cone.
    light: Light,
    /// The sector it lights whole: its own (none for a directional light, which lights
    /// only through windows).
    whole: Option<u32>,
    /// The windows it lights other sectors through: (sector, planes).
    windows: Range<u32>,
    /// Its occluders' shadow volumes (ranges of `Carver::volumes`).
    volumes: Range<u32>,
    /// Whether it casts shadows (it may be here only for its beam): its windows and
    /// occluders are carved.
    shadows: bool,
    /// A beam (see [`Light::beam`]).
    beam: Option<BeamCaster>,
}

/// A beam, for one frame: its pyramid's planes in `Carver::planes` (none if its cone is
/// too wide for one: all of it is inside), and its frame.
#[derive(Clone)]
struct BeamCaster {
    planes: Range<u32>,
    frame: BeamFrame,
}

/// Where a beam's rays are measured (see [`Light::beam`]): from its light, in a frame whose
/// x axis is the beam's axis, and its cone (see [`Light::cone`]). The renderer's shadow
/// buffer fades the light by the angle between a pixel's ray and x.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BeamFrame {
    pub origin: Vec3,
    /// Rows: the axis, then two ways square to it.
    pub axes: [Vec3; 3],
    pub cone: (f32, f32),
}

impl BeamFrame {
    fn of(light: &Light) -> BeamFrame {
        let axis = light.direction;
        let helper = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let u = axis.cross(helper).normalize();
        BeamFrame {
            origin: light.position,
            axes: [axis, u, u.cross(axis)],
            cone: light.cone(),
        }
    }

    /// The way from the light to `p`, in its frame.
    pub fn ray(&self, p: Vec3) -> Vec3 {
        let d = p - self.origin;
        Vec3::new(self.axes[0].dot(d), self.axes[1].dot(d), self.axes[2].dot(d))
    }
}

/// What a convex outline does to a light's reach: an occluder's shadow, or the light let
/// through a window (an opening to another sector). Its region is where the occluder covers
/// any of the light, or the window lets any through (all of it, for a light with no size);
/// its core, within that, where it covers all of it (the full shadow), or lets all of it
/// through; its soft edges between; and the entity casting it.
struct Volume {
    /// Ranges of `Carver::planes`.
    planes: Range<u32>,
    /// Ranges of `Carver::planes`: one per wedge, bounding the core within the region;
    /// empty for a light with no size.
    core: Range<u32>,
    /// Whether it is a window: its core is lit, and what it lets through multiplies with
    /// other windows' (an occluder's core is in full shadow, and the parts of the light
    /// occluders cover add up).
    window: bool,
    /// Ranges of `Carver::planes`: two per wedge (in its order), bounding the sector of the
    /// ring around the full shadow it is carved in; empty if there are none.
    sectors: Range<u32>,
    /// Ranges of `Carver::wedges`; empty for a light with no size.
    wedges: Range<u32>,
    /// The light's shadow slot.
    slot: u8,
    owner: Option<u32>,
    /// Nothing about it ever changes: a window, or a static occluder's shadow (from a
    /// static light, it can be cached).
    is_static: bool,
    /// Ranges of `Carver::planes`: its hard region, the planes through the light's center
    /// and its outline (and its caps), for surfaces that take hard shadows (seen in
    /// mirrors). The same as `planes` for a light with no size.
    hard: Range<u32>,
    /// A caster whose shadows are blurred (see `ShadowKind::Blurred`): carved hard, every
    /// frame, its pieces marked `blurred`.
    blur: bool,
    /// Its outline's edges (a range of `Carver::volume_edges`), and the light's source at
    /// its size: what a blurred shadow's width is measured from (see
    /// [`Carver::penumbra_width`]).
    edges: Range<u32>,
    size: Source,
}

/// The box round the part of convex polygon `outline` inside every one of `planes` (on
/// their positive side, give or take `ON_PLANE`), grown by a little; `None` if none of it is.
fn footprint(outline: &[Vec3], planes: &[Half]) -> Option<(Vec3, Vec3)> {
    let mut points = outline.to_vec();
    let mut next = Vec::with_capacity(points.len() + 4);
    for plane in planes {
        next.clear();
        for i in 0..points.len() {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            let (da, db) = (plane.distance(a), plane.distance(b));
            if da >= -ON_PLANE {
                next.push(a);
            }
            if (da >= -ON_PLANE) != (db >= -ON_PLANE) {
                let t = da / (da - db);
                next.push(a + (b - a) * t);
            }
        }
        std::mem::swap(&mut points, &mut next);
        if points.is_empty() {
            return None;
        }
    }
    let (lo, hi) = points.iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), &p| (lo.min(p), hi.max(p)));
    let grow = Vec3::splat(4.0 * ON_PLANE + 1e-4);
    Some((lo - grow, hi + grow))
}

/// Per face (ranges of `points`), its edges that another face toward `source` shares (the
/// two faces' corners the same points, the edge the other way around), if it faces it too:
/// where a shadow cast face by face goes on across (see the carver's non-convex occluders).
fn faces_joined(points: &[Vec3], faces: &[Range<usize>], source: &Source) -> Vec<Vec<(Vec3, Vec3)>> {
    let key = |p: Vec3| p.to_array().map(f32::to_bits);
    let toward: Vec<bool> = faces
        .iter()
        .map(|f| {
            let p = &points[f.clone()];
            if p.len() < 3 {
                return false;
            }
            let normal = (1..p.len() - 1).map(|i| (p[i] - p[0]).cross(p[i + 1] - p[0])).sum::<Vec3>();
            let len = normal.length();
            len >= 1e-12 && source.faces(normal / len, p[0])
        })
        .collect();
    let mut edges: HashMap<([u32; 3], [u32; 3]), usize> = HashMap::new();
    for (i, f) in faces.iter().enumerate().filter(|&(i, _)| toward[i]) {
        let p = &points[f.clone()];
        for k in 0..p.len() {
            edges.insert((key(p[k]), key(p[(k + 1) % p.len()])), i);
        }
    }
    faces
        .iter()
        .enumerate()
        .map(|(i, f)| {
            if !toward[i] {
                return Vec::new();
            }
            let p = &points[f.clone()];
            (0..p.len())
                .map(|k| (p[k], p[(k + 1) % p.len()]))
                .filter(|&(a, b)| edges.get(&(key(b), key(a))).is_some_and(|&other| other != i))
                .collect()
        })
        .collect()
}

/// What blocks every shadow-casting light this frame (see [`Carver::prepare`]), and the
/// shadows kept from frame to frame. Polygons are carved by it into [`Pieces`]: it doesn't
/// change while they are, so threads carve at once, each into its own. Reuse one; buffers
/// keep their capacity.
#[derive(Default)]
pub(crate) struct Carver {
    casters: Vec<Caster>,
    planes: Vec<Half>,
    /// The windows into sectors: (sector, its volume).
    windows: Vec<(u32, u32)>,
    volumes: Vec<Volume>,
    volume_edges: Vec<VolumeEdge>,
    wedges: Vec<Wedge>,
    // Scratch.
    points: Vec<Vec3>,
    /// An occluder's faces, as ranges of `points`.
    faces: Vec<Range<usize>>,
    /// Whether each occluder model seen so far is convex, with the model's shape when it
    /// was found (its positions', polygons' and corners' counts): a mesh replaced by another
    /// model under the same id (a pool of meshes posed each frame) is found again.
    convex: HashMap<(MeshId, usize), ([usize; 3], bool)>,
    next_points: Vec<Vec3>,
    /// Sectors to visit from a light: (sector, window in, portal depth, the window's edges
    /// in `window_edges`).
    stack: Vec<(u32, Option<Window>, u16, Range<usize>)>,
    /// Windows' edges (see [`Carver::window_edges_of`]), for the windows beyond.
    window_edges: Vec<WindowEdge>,
    /// Cached shadows: per (shadow slot, polygon key), and per slot what they were carved for.
    cache: HashMap<(u8, (u8, u32, u32)), Cached>,
    cache_keys: [Option<CacheKey>; MAX_SHADOW_SLOTS as usize],
    /// The pieces the tests carve into.
    #[cfg(test)]
    own: Pieces,
}

/// A polygon carved (see [`Pieces::carve`]): its pieces, and the space to carve the next
/// in. One per thread carving; buffers keep their capacity.
#[derive(Default)]
pub(crate) struct Pieces {
    /// Each piece's soft shadows, as indices into `Carver::volumes`.
    volume_lists: Vec<u32>,
    stride: usize,
    records: Vec<f32>,
    edges: Vec<PieceEdge>,
    pieces: Vec<Piece>,
    work: Vec<Piece>,
    rest: Vec<Piece>,
    distances: Vec<f32>,
    front: Vec<(usize, Tag)>,
    back: Vec<(usize, Tag)>,
    /// While building a cache: edges along the polygon's own keep that label.
    keep_polygon_edges: bool,
}

impl Carver {
    /// Gathers what blocks each shadow-casting light this frame: where portals let it
    /// through, and its occluders' shadow volumes. Without `dynamic`, only static lights'
    /// (whose shadows are cached; see `ViewConfig::dynamic_shadows`). The shadows carved
    /// every frame, a dynamic light's and moving occluders', are from a source `softness`
    /// times the light's size (see `ViewConfig::dynamic_softness`).
    ///
    /// Each entity's shadows are as its [`ShadowKind`] says: a blurred one's are carved
    /// hard, the light's size kept with them for the renderer's blur (see
    /// [`Carver::penumbra_width`]).
    /// Casters, volumes, wedges and planes this frame (for profiling).
    pub fn counts(&self) -> (usize, usize, usize, usize) {
        (self.casters.len(), self.volumes.len(), self.wedges.len(), self.planes.len())
    }

    pub fn prepare(&mut self, world: &World, assets: &Assets, lights: &[Light], (dynamic, softness): (bool, f32)) {
        self.casters.clear();
        self.planes.clear();
        self.windows.clear();
        self.volumes.clear();
        self.volume_edges.clear();
        self.wedges.clear();
        let geometry = assets.mesh(world.geometry);
        for light in lights {
            let Some(slot) = light.shadow.filter(|&s| s < MAX_SHADOW_SLOTS) else {
                continue;
            };
            let shadows = light.shadows && (dynamic || light.is_static);
            let carved = Light { radius: light.radius * softness, ..*light };
            let light = if light.is_static { light } else { &carved };

            let beamed = light.beam && !light.is_point() && !light.directional;
            if !shadows && !beamed {
                continue;
            }
            let source = Source::of(light);
            // Openings that meet sky surfaces the sun comes in through let it through
            // together with them: no penumbra between them (see `open_air`).
            let hard = Light { radius: 0.0, ..*light };
            // Windows: out through portals, each clipped to the window it was seen through.
            // A directional light starts at the sky surfaces it shines in through: windows
            // into their sectors.
            let windows_start = self.windows.len() as u32;
            let mut reached = vec![false; world.sectors.len()];
            self.stack.clear();
            self.window_edges.clear();
            if !shadows {
                // Here for its beam only.
            } else if light.directional {
                for (s, sector) in world.sectors.iter().enumerate() {
                    for p in sector.polygons.clone().filter(|&p| lets_in(geometry, light, p)) {
                        let polygon = &geometry.polygons[p as usize];
                        let outline = &geometry.vertex_positions[polygon.vertices()];
                        let open = open_air(geometry, light, sector, outline, Some(p));
                        self.points.clear();
                        self.points.extend(geometry.polygon_points(polygon));
                        let window = self.add_window(if open { &hard } else { light }, slot, &[], &[]);
                        let edges = self.window_edges_of(if open { &hard } else { light }, &[], &[]);
                        self.stack.push((s as u32, Some(window), 0, edges));
                    }
                }
            } else {
                self.stack.push((light.sector, None, 0, 0..0));
            }
            while let Some((sector, window, depth, parent_edges)) = self.stack.pop() {
                reached[sector as usize] = true;
                if let Some((_, volume)) = &window {
                    self.windows.push((sector, *volume));
                }
                if depth >= MAX_DEPTH {
                    continue;
                }
                for p in world.sectors[sector as usize].portals.clone() {
                    let portal = &world.portals[p as usize];
                    // Out through it: the portal faces into this sector.
                    if !portal.flags.render_through()
                        || !source.faces(portal.plane.normal, portal_point(geometry, portal))
                    {
                        continue;
                    }
                    self.points.clear();
                    self.points
                        .extend(portal.positions.iter().map(|&i| geometry.positions[i as usize]));
                    if let Some((w, _)) = &window {
                        for k in w.clone() {
                            clip_points(&mut self.points, &mut self.next_points, self.planes[k as usize]);
                        }
                        // Clipping can leave corners a hair apart: the plane through the
                        // light and such an edge points any way at all (its direction is
                        // rounding), and would cut a wedge out of the windows beyond.
                        drop_near_duplicates(&mut self.points);
                    }
                    if self.points.len() < 3 {
                        continue;
                    }
                    let center = self.points.iter().copied().sum::<Vec3>() / self.points.len() as f32;
                    let radius = self.points.iter().map(|q| q.distance(center)).fold(0.0, f32::max);
                    if !light.directional {
                        let l = light.position;
                        let nearest =
                            self.points.iter().map(|q| q.distance(l)).fold(f32::INFINITY, f32::min);
                        if nearest - radius >= light.range || !light.cone_reaches(center, radius) {
                            continue;
                        }
                    }
                    let target = &world.sectors[portal.target as usize];
                    // A light whose sphere reaches through the opening's plane is partly in
                    // the sector beyond already: soft edges, which take each ray from the
                    // light to cross the opening, don't hold, so the window is hard (from the
                    // light's center).
                    let straddles = !light.directional
                        && (portal.plane.normal.dot(light.position) + portal.plane.d).abs() < light.radius;
                    let open = straddles
                        || (light.directional && open_air(geometry, light, target, &portal.positions, None));
                    // Its edges another opening out of this sector shares (see `joined_edges`):
                    // no soft edge there. And its edges along an edge's plane of the window
                    // it is seen through are that edge (see `WindowEdge`): hard where it is
                    // (the opening the light came in by, where nothing is between the two,
                    // or a window made hard), and otherwise soft with its wedge, turned
                    // about the edge that casts it.
                    let mut joined = joined_edges(world, geometry, &source, sector, p);
                    let mut inherited = Vec::new();
                    let n = self.points.len();
                    for i in 0..n {
                        let (a, b) = (self.points[i], self.points[(i + 1) % n]);
                        let on = |e: &&WindowEdge| {
                            e.0.distance(a).abs() < ON_WINDOW_PLANE && e.0.distance(b).abs() < ON_WINDOW_PLANE
                        };
                        match self.window_edges[parent_edges.clone()].iter().find(on).map(|e| e.1) {
                            Some(None) => joined.push((a, b)),
                            Some(Some(wedge)) => inherited.push(((a, b), wedge)),
                            None => {}
                        }
                    }
                    let lit_by = if open { &hard } else { light };
                    // Hard along part of a line and soft along the rest (a building's
                    // corner, soft, under the edge its opening shares with the opening over
                    // the building, hard), it is two windows (see `split_mixed`).
                    let whole = std::mem::take(&mut self.points);
                    let parts = if Source::of(lit_by).soft() { split_mixed(&whole, &mut joined) } else { vec![whole] };
                    for part in parts {
                        self.points = part;
                        let window = self.add_window(lit_by, slot, &joined, &inherited);
                        let edges = self.window_edges_of(lit_by, &joined, &inherited);
                        self.stack.push((portal.target, Some(window), depth + 1, edges));
                    }
                }
            }
            let windows_end = self.windows.len() as u32;

            // Occluders in the sectors it reaches.
            let volumes_start = self.volumes.len() as u32;
            for (index, entity) in world.entities.iter().enumerate() {
                let owner = Some(index as u32);
                if !shadows
                    || entity.occluder == Occluder::None
                    || !entity.sectors.iter().any(|&s| reached[s as usize])
                {
                    continue;
                }
                let center = (entity.bounds.min + entity.bounds.max) * 0.5;
                let radius = (entity.bounds.max - entity.bounds.min).length() * 0.5;
                let transform = entity.transform();
                // A light inside the model casts no shadow of it: tested against its own
                // box, where it stands. (The sphere round its world box, as before, holds
                // far more than the model when it is turned: a crate turned 30° dropped its
                // shadow from a flashlight half a meter from it.)
                let inside = || {
                    let local = transform.inverse().transform_point3(light.position);
                    assets.mesh(entity.mesh).bounds.contains(local)
                };
                if !light.directional
                    && (center.distance(light.position) - radius >= light.range
                        || !light.cone_reaches(center, radius)
                        || inside())
                {
                    continue;
                }
                let first = self.volumes.len();
                // Moving occluders' shadows are carved every frame, at the dynamic softness;
                // blurred and hard ones are carved hard.
                let sized = if entity.is_static { light } else { &carved };
                let size = Source::of(sized);
                let hard = Light { radius: 0.0, ..*sized };
                let light = if entity.shadow == ShadowKind::Soft { sized } else { &hard };
                let source = Source::of(light);
                let proxy = match entity.occluder {
                    Occluder::None => continue,
                    // Levels of detail aren't loaded yet: the model itself.
                    Occluder::Mesh | Occluder::Lod(_) => Some(entity.mesh),
                    Occluder::Model(mesh) => Some(mesh),
                    Occluder::Facing { .. } => None,
                };
                match (proxy, entity.occluder) {
                    (Some(mesh_id), _) => {
                        let mesh = assets.mesh(mesh_id);
                        // Its parts: its shadow proxies bone by bone, or the model whole.
                        for (part, polygons) in occluder_parts(mesh).iter().enumerate() {
                            let shape = [mesh.positions.len(), mesh.polygons.len(), mesh.vertex_positions.len()];
                            let found = self.convex.get(&(mesh_id, part)).filter(|(s, _)| *s == shape).map(|&(_, c)| c);
                            let convex = found.unwrap_or_else(|| {
                                let convex = is_convex(mesh, polygons);
                                self.convex.insert((mesh_id, part), (shape, convex));
                                convex
                            });
                            self.points.clear();
                            self.faces.clear();
                            for &k in polygons {
                                let start = self.points.len();
                                self.points.extend(
                                    mesh.polygon_points(&mesh.polygons[k])
                                        .map(|p| transform.transform_point3(p)),
                                );
                                self.faces.push(start..self.points.len());
                            }
                            if convex {
                                self.add_volume(light, slot, owner);
                            } else {
                                // Any other shape: each face toward the light casts its own
                                // volume, which together are its shadow. Where two faces
                                // toward the light meet, the shadow goes on across their
                                // shared edge (one or the other covers the light there), so
                                // that edge is hard in both: only the outline's edges (seen
                                // from the light) get soft edges, as a convex shape's do,
                                // not every face's.
                                let faces = std::mem::take(&mut self.faces);
                                let joined = faces_joined(&self.points, &faces, &source);
                                for (face, joined) in faces.iter().zip(&joined) {
                                    self.faces.clear();
                                    self.faces.push(face.clone());
                                    self.add_volume_joined(light, slot, owner, joined);
                                }
                                self.faces = faces;
                            }
                        }
                    }
                    (None, Occluder::Facing { sides, radius, center }) => {
                        // Seen from the light, a ball's outline is the circle where rays
                        // from the light graze it: the polygon is on it, facing the light.
                        // (From a directional light, its outline is a great circle.)
                        let c = transform.transform_point3(center);
                        let r = radius * entity.scale;
                        let (axis, middle, ring) = match source {
                            Source::Point { at, .. } => {
                                let to = c - at;
                                let d = to.length();
                                if d <= r {
                                    continue;
                                }
                                let axis = to / d;
                                let along = d - r * r / d;
                                (axis, at + axis * along, r * (1.0 - r * r / (d * d)).sqrt())
                            }
                            Source::Distant { toward, .. } => (toward, c, r),
                        };
                        let helper = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
                        // Counter-clockwise seen from the light, so it faces it.
                        let u = axis.cross(helper).normalize();
                        let v = u.cross(axis);
                        let sides = sides as usize;
                        self.points.clear();
                        self.points.extend((0..sides).map(|k| {
                            let a = k as f32 * std::f32::consts::TAU / sides as f32;
                            middle + (u * a.cos() + v * a.sin()) * ring
                        }));
                        self.faces.clear();
                        self.faces.push(0..sides);
                        self.add_volume(light, slot, owner);
                    }
                    _ => {}
                }
                let blur = entity.shadow == ShadowKind::Blurred;
                for volume in &mut self.volumes[first..] {
                    volume.is_static = entity.is_static && !blur;
                    volume.blur = blur;
                    volume.size = size;
                }
            }
            let volumes_end = self.volumes.len() as u32;
            let beam = beamed.then(|| self.add_beam(light));
            // A static light's cached shadows hold while it is the same light.
            let key = CacheKey {
                position: light.position,
                direction: light.direction,
                radius: light.radius,
                range: light.range,
                cos_outer: light.cos_outer,
            };
            let kept = &mut self.cache_keys[slot as usize];
            if !light.is_static || *kept != Some(key) {
                if kept.is_some() {
                    self.cache.retain(|&(s, _), _| s != slot);
                }
                *kept = light.is_static.then_some(key);
            }
            self.casters.push(Caster {
                bit: 1 << slot,
                is_static: light.is_static,
                source,
                range: light.range,
                light: *light,
                whole: (!light.directional).then_some(light.sector),
                windows: windows_start..windows_end,
                volumes: volumes_start..volumes_end,
                shadows,
                beam,
            });
        }
    }

    /// A beam (see [`Light::beam`]): its pyramid, four planes through the light each
    /// touching its outer cone on one side (facing in); none if the cone is too wide for
    /// one (near a half-space).
    fn add_beam(&mut self, light: &Light) -> BeamCaster {
        let frame = BeamFrame::of(light);
        let [axis, u, v] = frame.axes;
        let start = self.planes.len() as u32;
        let cos = light.cos_outer;
        let sin = (1.0 - cos * cos).max(0.0).sqrt();
        if cos > 0.05 {
            for side in [u, -u, v, -v] {
                let normal = axis * sin - side * cos;
                self.planes.push(Half {
                    normal,
                    offset: -normal.dot(light.position),
                });
            }
        }
        BeamCaster {
            planes: start..self.planes.len() as u32,
            frame,
        }
    }

    /// Forgets every cached shadow (see [`Carver::cache`]): for after the world changes
    /// (a static entity moved, a surface edited), when they may no longer hold.
    pub fn clear_cache(&mut self) {
        self.cache.clear();
        // Meshes may have been replaced (models reloaded, posed copies reused).
        self.convex.clear();
        self.cache_keys = [None; MAX_SHADOW_SLOTS as usize];
    }

    /// Whether any light this frame casts shadows, or is a beam: whether there is anything
    /// to carve.
    pub fn casts(&self) -> bool {
        !self.casters.is_empty()
    }

    /// How much of the light in shadow slot `slot` reaches world point `p` (in `sector`, on
    /// `entity` if one's, which doesn't shadow itself), as carving would have it there: 0 in
    /// full shadow, 1 where nothing covers it, between in soft edges (see
    /// [`crate::frame::soft_reach`]). Outside the light's own sector, a point no window into
    /// its sector lets the light through to is dark. 1 for a light that casts no shadows.
    pub fn reaching(&self, slot: u8, p: Vec3, sector: u32, entity: Option<u32>) -> f32 {
        let Some(caster) = self.casters.iter().find(|c| c.bit == 1 << slot) else {
            return 1.0;
        };
        if !caster.shadows {
            return 1.0;
        }
        let inside = |planes: &Range<u32>| self.planes[planes.start as usize..planes.end as usize].iter().all(|h| h.distance(p) >= -ON_PLANE);
        let (mut softs, mut wedges) = (Vec::new(), Vec::new());
        let soft = |volume: &Volume, softs: &mut Vec<ShadowSoft>, wedges: &mut Vec<ShadowWedge>| {
            let start = wedges.len() as u32;
            wedges.extend(self.wedges[volume.wedges.start as usize..volume.wedges.end as usize].iter().map(Wedge::shadow));
            softs.push(ShadowSoft { wedges: start..wedges.len() as u32, window: volume.window });
        };
        // Through the windows into its sector, unless it lights that one whole: all of it
        // through one whose core it is in; none outside every one.
        if caster.whole != Some(sector) {
            let (mut whole, mut any) = (false, false);
            for w in caster.windows.clone() {
                let (s, v) = self.windows[w as usize];
                let volume = &self.volumes[v as usize];
                if s != sector || !inside(&volume.planes) {
                    continue;
                }
                any = true;
                if volume.core.is_empty() || inside(&volume.core) {
                    whole = true;
                    break;
                }
                soft(volume, &mut softs, &mut wedges);
            }
            if !any {
                return 0.0;
            }
            if whole {
                softs.clear();
                wedges.clear();
            }
        }
        // The occluders: in one's core, none of it.
        for v in caster.volumes.clone() {
            let volume = &self.volumes[v as usize];
            if (volume.owner.is_some() && volume.owner == entity) || !inside(&volume.planes) {
                continue;
            }
            if volume.core.is_empty() || inside(&volume.core) {
                return 0.0;
            }
            soft(volume, &mut softs, &mut wedges);
        }
        if softs.is_empty() { 1.0 } else { crate::frame::soft_reach(&softs, &wedges, p) }
    }

    /// Whether any light this frame is a beam (see [`Light::beam`]).
    pub fn has_beams(&self) -> bool {
        self.casters.iter().any(|c| c.beam.is_some())
    }

    /// The frame of the beam in shadow slot `slot`, if it is one.
    pub fn beam(&self, slot: u8) -> Option<BeamFrame> {
        self.casters
            .iter()
            .find(|c| c.bit == 1 << slot)
            .and_then(|c| c.beam.as_ref().map(|b| b.frame))
    }

    /// Adds the window a light sees through the convex outline in `self.points` (a portal,
    /// or a sky surface for a directional light): its planes through the light, to clip
    /// windows seen through it, then its volume (see [`add_outline`](Self::add_outline)).
    /// The edges of the window just added from `self.points` by `light` (see
    /// [`Carver::add_window`]), kept in `self.window_edges` for the windows seen through it:
    /// each one's plane and wedge, as the window has them (hard if the window is carved hard).
    fn window_edges_of(
        &mut self,
        light: &Light,
        joined: &[(Vec3, Vec3)],
        inherited: &[InheritedWedge],
    ) -> Range<usize> {
        let source = Source::of(light);
        let n = self.points.len();
        let center = self.points.iter().copied().sum::<Vec3>() / n as f32;
        let start = self.window_edges.len();
        let mut soft = source.soft();
        for i in 0..n {
            let (a, b) = (self.points[i], self.points[(i + 1) % n]);
            let Some(h) = source.through(a, b, center) else {
                soft = false;
                continue;
            };
            let along = |&line: &(Vec3, Vec3)| along(a, b, line);
            let wedge = if joined.iter().any(along) {
                None
            } else if let Some(&(_, w)) = inherited.iter().find(|(line, _)| along(line)) {
                Some(w)
            } else {
                let w = source.grazing(a, b, h.flip(), &[]);
                soft &= w.is_some();
                w
            };
            self.window_edges.push((h, wedge));
        }
        // Not wholly soft: carved hard all round (see `add_outline`).
        if !soft {
            for e in &mut self.window_edges[start..] {
                e.1 = None;
            }
        }
        start..self.window_edges.len()
    }

    /// Its edges along the `joined` lines (each a pair of points on it) are hard (see
    /// [`joined_edges`]), and those along the `inherited` ones take their wedges (see
    /// `WindowEdge`).
    fn add_window(
        &mut self,
        light: &Light,
        slot: u8,
        joined: &[(Vec3, Vec3)],
        inherited: &[InheritedWedge],
    ) -> Window {
        let source = Source::of(light);
        let n = self.points.len();
        let center = self.points.iter().copied().sum::<Vec3>() / n as f32;
        let start = self.planes.len() as u32;
        for i in 0..n {
            let (a, b) = (self.points[i], self.points[(i + 1) % n]);
            if let Some(h) = source.through(a, b, center) {
                self.planes.push(h);
            }
        }
        let end = self.planes.len() as u32;
        let outline: Vec<(Vec3, Vec3)> =
            (0..n).map(|i| (self.points[i], self.points[(i + 1) % n])).collect();
        let volume = self.volumes.len() as u32;
        self.add_outline(light, slot, None, &outline, true, center, &[], true, &[], joined, inherited);
        (start..end, volume)
    }

    /// Adds the shadow volume of the convex occluder whose faces (convex polygons,
    /// counter-clockwise from outside) are `self.faces` of `self.points`. What it shadows
    /// from `light` is one convex region: inside the planes through the light and its
    /// outline (the edges of its faces toward the light that no other such face shares),
    /// and behind every face toward the light (by [`CAP_BIAS`]). Along any ray from the
    /// light through it, the faces toward the light all lie before the point where the ray
    /// enters it, so a point behind all their planes is past the occluder.
    ///
    /// For a light with a size (`Light::radius`), the region is where the occluder covers
    /// any of the light: each outline plane is turned about its edge to graze the light's
    /// sphere on the far side, and each edge gets a wedge (see [`Wedge`]) out to the
    /// plane grazing the near side, past which the edge covers all of it. The outline and
    /// faces seen from the light's center stand for those seen from all of it.
    fn add_volume(&mut self, light_ref: &Light, slot: u8, owner: Option<u32>) {
        self.add_volume_joined(light_ref, slot, owner, &[]);
    }

    /// [`Carver::add_volume`], its edges along `joined` hard (see [`Carver::add_outline`]).
    fn add_volume_joined(&mut self, light_ref: &Light, slot: u8, owner: Option<u32>, joined: &[(Vec3, Vec3)]) {
        let source = Source::of(light_ref);
        // Its faces toward the light, and each one's plane.
        let mut front: Vec<(Range<usize>, Vec3)> = Vec::new();
        for face in &self.faces {
            let p = &self.points[face.clone()];
            if p.len() < 3 {
                continue;
            }
            let normal = (1..p.len() - 1)
                .map(|i| (p[i] - p[0]).cross(p[i + 1] - p[0]))
                .sum::<Vec3>();
            let len = normal.length();
            if len < 1e-12 || !source.faces(normal / len, p[0]) {
                continue; // facing away, edge-on, or degenerate
            }
            front.push((face.clone(), normal / len));
        }
        if front.is_empty() {
            return;
        }
        let points = &self.points;
        let center = front.iter().flat_map(|(f, _)| &points[f.clone()]).copied().sum::<Vec3>()
            / front.iter().map(|(f, _)| f.len()).sum::<usize>() as f32;
        // Its outline, in order around, each edge starting where the last ends (if they
        // close a loop), and its faces' planes, which the shadow is behind.
        let mut outline: Vec<(Vec3, Vec3)> = Vec::new();
        for (face, _) in &front {
            let p = &points[face.clone()];
            for i in 0..p.len() {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                let shared = front.iter().any(|(other, _)| {
                    let q = &points[other.clone()];
                    (0..q.len()).any(|k| q[k] == b && q[(k + 1) % q.len()] == a)
                });
                if !shared {
                    outline.push((a, b));
                }
            }
        }
        let mut ordered = outline.len() >= 3;
        for i in 1..outline.len() {
            match (i..outline.len()).find(|&j| outline[j].0 == outline[i - 1].1) {
                Some(j) => outline.swap(i, j),
                None => ordered = false,
            }
        }
        ordered &= outline.last().zip(outline.first()).is_some_and(|(l, f)| l.1 == f.0);
        let caps: Vec<Half> = front
            .iter()
            .map(|(face, normal)| Half {
                normal: -*normal,
                offset: normal.dot(points[face.start]) - CAP_BIAS,
            })
            .collect();
        // The occluder's points, which its soft edge's outer side keeps (see
        // `Source::grazing`).
        let keep: Vec<Vec3> = self.faces.iter().flat_map(|f| self.points[f.clone()].iter().copied()).collect();
        self.add_outline(light_ref, slot, owner, &outline, ordered, center, &caps, false, &keep, joined, &[]);
    }

    /// Adds the volume of a convex outline (its edges, in order around if `ordered`, about
    /// `center`) seen from a light: an occluder's shadow (behind its `caps` too), or a
    /// window's light (`window`). Its region is within the planes through the light and
    /// the outline's edges.
    ///
    /// For a light with a size (`Light::radius`), each edge gets a wedge (see [`Wedge`])
    /// between the planes through it that graze the light's sphere on either side. The
    /// region reaches out to the plane on the lit side of an occluder's edge (where it
    /// starts to cover the light), or of a window's (where it starts to let it through);
    /// the core, within it, to the plane on the other side. The ring between is carved in
    /// sectors, one per wedge: between planes through the light and its edge's ends that
    /// halve the angle to the neighboring edges.
    ///
    /// An edge on one of the `joined` lines is hard: its wedge has no width (both its planes
    /// the one through the light's center), so it lets all of the light through or none.
    #[allow(clippy::too_many_arguments)]
    fn add_outline(
        &mut self,
        light: &Light,
        slot: u8,
        owner: Option<u32>,
        outline: &[(Vec3, Vec3)],
        ordered: bool,
        center: Vec3,
        caps: &[Half],
        window: bool,
        keep: &[Vec3],
        joined: &[(Vec3, Vec3)],
        inherited: &[InheritedWedge],
    ) {
        let source = Source::of(light);
        let start = self.planes.len() as u32;
        let first_wedge = self.wedges.len() as u32;
        let first_edge = self.volume_edges.len() as u32;
        let mut core = Vec::with_capacity(outline.len());
        let mut hards: Vec<Half> = Vec::with_capacity(outline.len());
        let mut soft = source.soft() && ordered;
        for &(a, b) in outline {
            // Facing into the outline.
            let Some(hard) = source.through(a, b, center) else {
                soft = false;
                continue;
            };
            let caster = (a, b);
            // Facing into the shadow: into an occluder's outline, out of a window's.
            let shadow = if window { hard.flip() } else { hard };
            let along = |&line: &(Vec3, Vec3)| along(a, b, line);
            let wedge = if joined.iter().any(along) {
                Some((shadow, shadow))
            } else if let Some(&(_, w)) = inherited.iter().find(|(line, _)| along(line)) {
                Some(w)
            } else {
                source.grazing(a, b, shadow, keep)
            };
            match wedge {
                Some((outer, inner)) => {
                    let plane = if window { inner.flip() } else { outer };
                    self.volume_edges.push(VolumeEdge { plane, caster });
                    self.planes.push(plane);
                    core.push(if window { outer.flip() } else { inner });
                    self.wedges.push(Wedge { outer, inner });
                }
                None => {
                    self.volume_edges.push(VolumeEdge { plane: hard, caster });
                    self.planes.push(hard);
                    soft = false;
                }
            }
            hards.push(hard);
        }
        self.planes.extend_from_slice(caps);
        let end = self.planes.len() as u32;
        let edges = first_edge..self.volume_edges.len() as u32;
        if !soft || hards.len() != outline.len() {
            // Hard (or not wholly soft): the region only.
            self.wedges.truncate(first_wedge as usize);
            self.volumes.push(Volume {
                planes: start..end,
                core: end..end,
                window,
                sectors: end..end,
                wedges: first_wedge..first_wedge,
                slot,
                owner,
                is_static: true,
                hard: start..end,
                blur: false,
                edges,
                size: source,
            });
            return;
        }

        self.planes.extend(core);
        let core_end = self.planes.len() as u32;
        let n = outline.len();
        let halving = |at: Vec3, before: Half, after: Half, toward: Vec3| {
            let out = -(before.normal + after.normal);
            let m = source.ray(at).cross(out);
            let len = m.length();
            (len > 1e-9).then(|| {
                let m = if m.dot(toward - at) < 0.0 { -m / len } else { m / len };
                Half { normal: m, offset: -m.dot(at) }
            })
        };
        let mut sectors = Vec::with_capacity(2 * n);
        for k in 0..n {
            let (a, b) = outline[k];
            let (prev, next) = (hards[(k + n - 1) % n], hards[(k + 1) % n]);
            sectors.push(halving(a, prev, hards[k], b));
            sectors.push(halving(b, hards[k], next, a));
        }
        if sectors.iter().all(Option::is_some) {
            self.planes.extend(sectors.into_iter().flatten());
        }
        let sectors_end = self.planes.len() as u32;
        // Its hard region, for surfaces that take hard shadows.
        self.planes.extend_from_slice(&hards);
        self.planes.extend_from_slice(caps);
        let hard = sectors_end..self.planes.len() as u32;
        self.volumes.push(Volume {
            planes: start..end,
            core: end..core_end,
            window,
            sectors: core_end..sectors_end,
            wedges: first_wedge..self.wedges.len() as u32,
            slot,
            owner,
            is_static: true,
            hard,
            blur: false,
            edges,
            size: source,
        });
    }

    /// How wide the soft edge of a blurred shadow (see `ShadowKind::Blurred`) of the light
    /// in shadow slot `slot` at `p` would be, on a surface of `entity` (if one's): of the
    /// blurred casters' volumes `p` is in, the plane it is closest to (of an edge of the
    /// outline). Its width is the source's size seen from that edge, times how far `p` is
    /// from it, measured square to the light's rays: 0 where a caster touches the surface,
    /// growing away from it. 0 if `p` is in none.
    pub fn penumbra_width(&self, slot: u8, p: Vec3, entity: Option<u32>) -> f32 {
        let Some(caster) = self.casters.iter().find(|c| c.bit == 1 << slot) else {
            return 0.0;
        };
        // The nearest boundary: how far `p` is from it, and its width.
        let mut best: Option<(f32, f32)> = None;
        for v in caster.volumes.clone() {
            let volume = &self.volumes[v as usize];
            if !volume.blur || (volume.owner.is_some() && volume.owner == entity) {
                continue;
            }
            let planes = &self.planes[volume.planes.start as usize..volume.planes.end as usize];
            if !planes.iter().all(|h| h.distance(p) >= -1e-4) {
                continue;
            }
            let edges = &self.volume_edges[volume.edges.start as usize..volume.edges.end as usize];
            let Some((d, e)) = edges.iter().map(|e| (e.plane.distance(p), e)).min_by(|x, y| x.0.total_cmp(&y.0))
            else {
                continue;
            };
            if best.is_some_and(|(b, _)| b <= d) {
                continue;
            }
            let (a, b) = e.caster;
            let ab = b - a;
            let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
            let q = a + ab * t;
            let width = match volume.size {
                Source::Point { at, radius } => 2.0 * radius * p.distance(q) / q.distance(at).max(1e-3),
                Source::Distant { spread, .. } => {
                    2.0 * spread / (1.0 - spread * spread).max(1e-6).sqrt() * p.distance(q)
                }
            };
            best = Some((d, width));
        }
        best.map_or(0.0, |(_, w)| w)
    }

    /// The shadow slot bits of static lights: those whose shadows' static parts (windows and
    /// static occluders) are cached on static polygons.
    pub fn static_slots(&self) -> u32 {
        self.casters.iter().filter(|c| c.is_static).fold(0, |bits, c| bits | c.bit)
    }

    /// The shadow slot bits of static lights, for a static polygon (world space, in its own
    /// order: `polygon`, facing `receiver.normal`): what their shadows' cached static parts
    /// would cover it with. Carves them the first time (see [`Carver::carve_cached`]).
    pub fn cache(&mut self, pieces: &mut Pieces, key: (u8, u32, u32), polygon: &[Vec3], receiver: &Receiver) -> u32 {
        let bits = self.static_slots();
        let mut rest = bits;
        while rest != 0 {
            let slot = rest.trailing_zeros() as u8;
            rest &= rest - 1;
            if !self.cache.contains_key(&(slot, key)) {
                let cached = self.carve_cached(pieces, slot, polygon, receiver);
                self.cache.insert((slot, key), cached);
            }
        }
        bits
    }

    /// Keeps a static polygon's shadow from the static light in shadow slot `slot` (see
    /// [`Carver::carve_cached`]), unless it has one already.
    pub fn keep(&mut self, slot: u8, key: (u8, u32, u32), cached: Cached) {
        self.cache.entry((slot, key)).or_insert(cached);
    }

    /// Carves the shadow of the static light in shadow slot `slot` on a static polygon
    /// (world space, in its own order: `polygon`, facing `receiver.normal`), to keep: its
    /// static parts (see [`Parts::Static`]).
    pub fn carve_cached(&self, pieces: &mut Pieces, slot: u8, polygon: &[Vec3], receiver: &Receiver) -> Cached {
        let bit = 1u32 << slot;
        // Carve it in world space: world positions in place of clip coordinates, so
        // cuts carry world points, and edges along the polygon keep saying so.
        let n = polygon.len();
        let stride = 6 + n;
        let mut records = Vec::with_capacity(n * stride);
        for (i, p) in polygon.iter().enumerate() {
            records.extend_from_slice(&[p.x, p.y, p.z, p.x, p.y, p.z]);
            records.extend((0..n).map(|k| if k == i { 1.0 } else { 0.0 }));
        }
        let edges: Vec<Edge> = (0..n as u16).map(Edge::Input).collect();
        pieces.keep_polygon_edges = true;
        let only = Receiver {
            parts: Parts::Static(bit),
            hard: false,
            ..*receiver
        };
        let count = pieces.carve(self, &records, &edges, stride, 0, &only).len();
        pieces.keep_polygon_edges = false;
        let mut cached = Cached {
            full: count > 0,
            ..Cached::default()
        };
        // Soft edges already copied: volume index to index in `cached.soft`.
        let mut copied: HashMap<u32, u32> = HashMap::new();
        for i in 0..count {
            let piece = pieces.pieces[i];
            let dark = piece.shadowed & bit != 0;
            let soft = !dark && pieces.soft_slots(self, &piece) & bit != 0;
            cached.full &= dark;
            if !dark && !soft {
                continue;
            }
            // The soft edges it is in, kept with it (the renderer takes them at each pixel).
            let first_soft = cached.piece_soft.len() as u32;
            if soft {
                let volumes = &pieces.volume_lists
                    [piece.first_volume as usize..(piece.first_volume + piece.volume_count) as usize];
                for &v in volumes {
                    let volume = &self.volumes[v as usize];
                    if volume.slot != slot {
                        continue;
                    }
                    let index = *copied.entry(v).or_insert_with(|| {
                        let start = cached.wedges.len() as u32;
                        cached.wedges.extend_from_slice(
                            &self.wedges[volume.wedges.start as usize..volume.wedges.end as usize],
                        );
                        cached.soft.push((start..cached.wedges.len() as u32, volume.window));
                        cached.soft.len() as u32 - 1
                    });
                    cached.piece_soft.push(index);
                }
            }
            let piece_soft = first_soft..cached.piece_soft.len() as u32;
            let start = cached.vertices.len() as u32;
            let piece_records = pieces.records(&piece);
            let piece_edges = pieces.edges(&piece);
            let corners: Vec<Vec3> =
                piece_records.chunks_exact(stride).map(|r| Vec3::new(r[3], r[4], r[5])).collect();
            for (&world, &edge) in corners.iter().zip(piece_edges) {
                let edge = match edge {
                    PieceEdge::Clip(Edge::Input(e)) => CachedEdge::Polygon(e),
                    PieceEdge::Line(a, b) => (0..n)
                        .find(|&e| {
                            let (p, q) = (polygon[e], polygon[(e + 1) % n]);
                            (a, b) == (p, q) || (a, b) == (q, p)
                        })
                        .map_or(CachedEdge::Line(a, b), |e| CachedEdge::Polygon(e as u16)),
                    PieceEdge::Clip(Edge::Plane(_)) => unreachable!("no clip planes here"),
                };
                cached.vertices.push(CachedVertex { world, edge });
            }
            cached.pieces.push((start..cached.vertices.len() as u32, piece_soft));
        }
        cached
    }

    /// A static polygon's cached shadow from the static light in shadow slot `slot` (see
    /// [`Carver::cache`]).
    pub fn cached(&self, slot: u8, key: (u8, u32, u32)) -> Option<&Cached> {
        self.cache.get(&(slot, key))
    }
}

impl Pieces {
    /// The shadow slots of the lights whose soft edges `piece` is in.
    pub fn soft_slots(&self, carver: &Carver, piece: &Piece) -> u32 {
        self.volume_lists[piece.first_volume as usize..(piece.first_volume + piece.volume_count) as usize]
            .iter()
            .fold(0u32, |bits, &v| bits | 1 << carver.volumes[v as usize].slot)
    }

    /// How much of each light whose soft edges `piece` is in reaches its corners (as the
    /// renderer takes it at each pixel, see `soft_reach`), slot by slot in order, each twice
    /// (as arriving and leaving the corner); returns their slots.
    #[cfg(test)]
    pub fn soft_values(&self, carver: &Carver, piece: &Piece, out: &mut Vec<(f32, f32)>) -> u32 {
        let slots = self.soft_slots(carver, piece);
        let (mut softs, mut wedges) = (Vec::new(), Vec::new());
        for r in self.records(piece).chunks_exact(self.stride) {
            let p = Vec3::new(r[3], r[4], r[5]);
            let mut bits = slots;
            while bits != 0 {
                let slot = bits.trailing_zeros() as u8;
                bits &= bits - 1;
                softs.clear();
                wedges.clear();
                self.piece_softs(carver, piece, slot, &mut softs, &mut wedges);
                let v = crate::frame::soft_reach(&softs, &wedges, p);
                out.push((v, v));
            }
        }
        slots
    }

    /// The soft edges of `piece` from the light in shadow slot `slot` (those of the windows
    /// and occluders it is in the soft edge of), appended to `softs` and `wedges` for the
    /// renderer to take at each pixel (see [`crate::frame::soft_reach`]).
    pub fn piece_softs(&self, carver: &Carver, piece: &Piece, slot: u8, softs: &mut Vec<ShadowSoft>, wedges: &mut Vec<ShadowWedge>) {
        let volumes =
            &self.volume_lists[piece.first_volume as usize..(piece.first_volume + piece.volume_count) as usize];
        for &v in volumes {
            let volume = &carver.volumes[v as usize];
            if volume.slot != slot {
                continue;
            }
            let start = wedges.len() as u32;
            wedges.extend(carver.wedges[volume.wedges.start as usize..volume.wedges.end as usize].iter().map(Wedge::shadow));
            softs.push(ShadowSoft { wedges: start..wedges.len() as u32, window: volume.window });
        }
    }

    /// The `i`-th piece of the last polygon carved.
    pub fn piece(&self, i: usize) -> Piece {
        self.pieces[i]
    }

    /// A piece's records.
    pub fn records(&self, piece: &Piece) -> &[f32] {
        let s = self.stride;
        &self.records[piece.start as usize * s..(piece.start + piece.count) as usize * s]
    }

    /// How the edge leaving each of a piece's vertices is walked.
    pub fn edges(&self, piece: &Piece) -> &[PieceEdge] {
        &self.edges[piece.start as usize..(piece.start + piece.count) as usize]
    }

    /// Carves a clipped polygon (`records` of `stride` floats: clip x, y, w, then world
    /// x, y, z, then weights; `edges` from the clipper) for every shadow-casting light of
    /// `carver`.
    /// Clip-plane edges numbered `lined` or more have no line of their own. Returns its
    /// pieces.
    pub fn carve(
        &mut self,
        carver: &Carver,
        records: &[f32],
        edges: &[Edge],
        stride: usize,
        lined: usize,
        receiver: &Receiver,
    ) -> &[Piece] {
        let (sectors, normal, point) = (receiver.sectors, receiver.normal, receiver.point);
        // Its bounding sphere, for lights' range and cones.
        let (lo, hi) = records.chunks_exact(stride).fold(
            (Vec3::INFINITY, Vec3::NEG_INFINITY),
            |(lo, hi), r| {
                let p = Vec3::new(r[3], r[4], r[5]);
                (lo.min(p), hi.max(p))
            },
        );
        let (center, radius) = ((lo + hi) * 0.5, (hi - lo).length() * 0.5);
        // Its outline, for where each volume meets it (see `footprint`).
        let outline: Vec<Vec3> = records.chunks_exact(stride).map(|r| Vec3::new(r[3], r[4], r[5])).collect();
        self.stride = stride;
        self.records.clear();
        self.edges.clear();
        self.records.extend_from_slice(records);
        self.edges.extend(edges.iter().map(|&e| PieceEdge::Clip(e)));
        self.pieces.clear();
        self.volume_lists.clear();
        self.pieces.push(Piece {
            start: 0,
            count: edges.len() as u32,
            shadowed: 0,
            beamed: 0,
            blurred: 0,
            first_volume: 0,
            volume_count: 0,
        });
        for c in 0..carver.casters.len() {
            let (bit, source, range, light) = {
                let c = &carver.casters[c];
                (c.bit, c.source, c.range, c.light)
            };
            // Which of its parts: static ones (windows too), moving ones, or all.
            let (statics, moving) = match receiver.parts {
                Parts::All => (true, true),
                Parts::Static(mask) if mask & bit != 0 => (true, false),
                Parts::Static(_) => continue,
                Parts::Cached(mask) => (mask & bit == 0, true),
                Parts::Beams if carver.casters[c].beam.is_some() => (false, true),
                Parts::Beams => continue,
            };
            // Facing away from the light, or out of its reach (all of it beyond its range, or
            // outside a spot light's cone): it gets none of it anyway.
            let out_of_reach = match source {
                Source::Point { at, .. } => {
                    normal.dot(at - point) >= range
                        || center.distance(at) - radius >= range
                        || !light.cone_reaches(center, radius)
                }
                Source::Distant { .. } => false,
            };
            if !source.faces(normal, point) || out_of_reach {
                continue;
            }
            // A beam: outside the pyramid around its cone is dark, and inside it the cone
            // fades the light (see `Light::beam`), unless all of it is within the inner cone.
            if moving && receiver.beams && let Some(beam) = carver.casters[c].beam.clone() {
                let within = records.chunks_exact(stride).all(|r| {
                    let ray = beam.frame.ray(Vec3::new(r[3], r[4], r[5]));
                    ray.x >= light.cos_inner * ray.length()
                });
                if !within {
                    std::mem::swap(&mut self.work, &mut self.pieces);
                    self.pieces.clear();
                    for i in 0..self.work.len() {
                        self.rest.clear();
                        let inside = self.split_region(carver, self.work[i], beam.planes.clone(), lined);
                        for mut outside in self.rest.drain(..) {
                            outside.shadowed |= bit;
                            self.pieces.push(outside);
                        }
                        if let Some(mut inside) = inside {
                            inside.beamed |= bit;
                            self.pieces.push(inside);
                        }
                    }
                }
            }
            if receiver.parts == Parts::Beams || !carver.casters[c].shadows {
                continue;
            }
            // Portals: unless it is in the light's own sector, only what some window into
            // its sectors reaches is lit (softly at its edges, from a light with a size).
            // What is dark already stays so.
            if statics && !carver.casters[c].whole.is_some_and(|w| sectors.contains(&w)) {
                std::mem::swap(&mut self.work, &mut self.pieces);
                self.pieces.clear();
                self.work.retain(|piece| {
                    let dark = piece.shadowed & bit != 0;
                    if dark {
                        self.pieces.push(*piece);
                    }
                    !dark
                });
                for w in carver.casters[c].windows.clone() {
                    let (sector, v) = carver.windows[w as usize];
                    if !sectors.contains(&sector) {
                        continue;
                    }
                    let volume = &carver.volumes[v as usize];
                    let planes = if receiver.hard { volume.hard.clone() } else { volume.planes.clone() };
                    // What no window has reached yet waits for the next, and so does what
                    // one lets only part of the light through (its soft edge): another
                    // may let the rest through (see `reaching`).
                    let mut next = Vec::new();
                    for piece in std::mem::take(&mut self.work) {
                        self.rest.clear();
                        let inside = self.split_region(carver, piece, planes.clone(), lined);
                        next.append(&mut self.rest);
                        if let Some(inside) = inside {
                            if receiver.hard {
                                self.pieces.push(inside);
                            } else {
                                let done = self.pieces.len();
                                self.soft_split(carver, inside, v, bit, lined);
                                let mut k = done;
                                while k < self.pieces.len() {
                                    if self.in_volume(&self.pieces[k], v) {
                                        next.push(self.pieces.swap_remove(k));
                                    } else {
                                        k += 1;
                                    }
                                }
                            }
                        }
                    }
                    self.work = next;
                }
                // Outside every window: dark. In some window's soft edge: lit that much.
                for mut piece in std::mem::take(&mut self.work) {
                    if !self.in_window(carver, &piece, bit) {
                        piece.shadowed |= bit;
                    }
                    self.pieces.push(piece);
                }
            }
            // Occluders: each lit piece is split by each shadow volume.
            for v in carver.casters[c].volumes.clone() {
                let volume = &carver.volumes[v as usize];
                // Blurred (not in reflections), hard, or soft.
                let blur = volume.blur && !receiver.hard;
                let planes = if receiver.hard { volume.hard.clone() } else { volume.planes.clone() };
                let owner = volume.owner;
                // An occluder's shape stands in for its model, so it doesn't shadow it.
                if owner.is_some() && owner == receiver.entity {
                    continue;
                }
                if !(if volume.is_static { statics } else { moving }) {
                    continue;
                }
                // Where it meets the polygon, boxed: none of it, nothing to carve; else only
                // the pieces in that box can be in it (a small prop's shadow on a floor cut
                // in thousands of pieces touches a few).
                let Some((near_lo, near_hi)) = footprint(&outline, &carver.planes[planes.start as usize..planes.end as usize])
                else {
                    continue;
                };
                std::mem::swap(&mut self.work, &mut self.pieces);
                self.pieces.clear();
                let mut i = 0;
                while i < self.work.len() {
                    let piece = self.work[i];
                    i += 1;
                    if piece.shadowed & bit != 0 || (blur && piece.blurred & bit != 0) {
                        self.pieces.push(piece);
                        continue;
                    }
                    if !self.piece_meets(&piece, near_lo, near_hi) {
                        self.pieces.push(piece);
                        continue;
                    }
                    self.rest.clear();
                    let inside = self.split_region(carver, piece, planes.clone(), lined);
                    let rest = std::mem::take(&mut self.rest);
                    self.pieces.extend_from_slice(&rest);
                    self.rest = rest;
                    if let Some(mut inside) = inside {
                        if blur {
                            inside.blurred |= bit;
                            self.pieces.push(inside);
                        } else if receiver.hard {
                            inside.shadowed |= bit;
                            self.pieces.push(inside);
                        } else {
                            self.soft_split(carver, inside, v, bit, lined);
                        }
                    }
                }
            }
        }
        &self.pieces
    }

    /// Carves a piece inside volume `v`'s region: with no soft edges, all of it is in the
    /// occluder's full shadow (marked with `bit`) or lit by the window; otherwise it is
    /// carved sector by sector, each split by its wedge's core plane, the core carved out
    /// of what is past it, and the rest of it in the soft edge. Pieces go to `self.pieces`.
    fn soft_split(&mut self, carver: &Carver, piece: Piece, v: u32, bit: u32, lined: usize) {
        let volume = &carver.volumes[v as usize];
        let (core, sectors, window) = (volume.core.clone(), volume.sectors.clone(), volume.window);
        if core.is_empty() {
            let mut piece = piece;
            if window {
                // All of the light comes through: whatever other windows let through.
                piece = self.without_windows(carver, piece, bit);
            } else {
                piece.shadowed |= bit;
            }
            self.pieces.push(piece);
            return;
        }
        let saved = std::mem::take(&mut self.rest);
        let mut work = vec![piece];
        for k in 0..sectors.len() / 2 {
            let planes = sectors.start + 2 * k as u32..sectors.start + 2 * k as u32 + 2;
            let mut next = Vec::new();
            for part in work {
                self.rest.clear();
                let held = self.split_region(carver, part, planes.clone(), lined);
                next.append(&mut self.rest);
                if let Some(held) = held {
                    let core_k = carver.planes[(core.start + k as u32) as usize];
                    let (past, before) = self.split(held, core_k, lined);
                    if let Some(before) = before {
                        let before = self.with_volume(before, v);
                        self.pieces.push(before);
                    }
                    if let Some(past) = past {
                        self.soft_core(carver, past, core.clone(), v, bit, window, lined);
                    }
                }
            }
            work = next;
        }
        for part in work {
            self.soft_core(carver, part, core.clone(), v, bit, window, lined);
        }
        self.rest = saved;
    }

    /// Carves volume `v`'s core (within its `core` planes) out of `piece`: an occluder's
    /// full shadow (marked with `bit`), or the part a window lets all of the light through;
    /// the rest of `piece` is in the soft edge.
    #[allow(clippy::too_many_arguments)]
    fn soft_core(
        &mut self,
        carver: &Carver,
        piece: Piece,
        core: Range<u32>,
        v: u32,
        bit: u32,
        window: bool,
        lined: usize,
    ) {
        let saved = std::mem::take(&mut self.rest);
        if let Some(mut inside) = self.split_region(carver, piece, core, lined) {
            if window {
                // All of the light comes through: whatever other windows let through.
                inside = self.without_windows(carver, inside, bit);
            } else {
                inside.shadowed |= bit;
            }
            self.pieces.push(inside);
        }
        let ring = std::mem::replace(&mut self.rest, saved);
        for part in ring {
            let part = self.with_volume(part, v);
            self.pieces.push(part);
        }
    }

    /// `piece` with soft shadow volume `v` added to its list.
    /// Whether `piece` is in volume `v`'s soft edge.
    fn in_volume(&self, piece: &Piece, v: u32) -> bool {
        self.volume_lists[piece.first_volume as usize..(piece.first_volume + piece.volume_count) as usize].contains(&v)
    }

    /// Whether `piece` is in the soft edge of a window of the light with shadow bit `bit`.
    fn in_window(&self, carver: &Carver, piece: &Piece, bit: u32) -> bool {
        self.volume_lists[piece.first_volume as usize..(piece.first_volume + piece.volume_count) as usize]
            .iter()
            .any(|&v| {
                let volume = &carver.volumes[v as usize];
                volume.window && 1 << volume.slot == bit
            })
    }

    /// `piece` without the soft edges of the light with shadow bit `bit`'s windows.
    fn without_windows(&mut self, carver: &Carver, piece: Piece, bit: u32) -> Piece {
        if !self.in_window(carver, &piece, bit) {
            return piece;
        }
        let first = self.volume_lists.len() as u32;
        for k in piece.first_volume..piece.first_volume + piece.volume_count {
            let v = self.volume_lists[k as usize];
            let volume = &carver.volumes[v as usize];
            if !(volume.window && 1 << volume.slot == bit) {
                self.volume_lists.push(v);
            }
        }
        Piece {
            first_volume: first,
            volume_count: self.volume_lists.len() as u32 - first,
            ..piece
        }
    }

    fn with_volume(&mut self, piece: Piece, v: u32) -> Piece {
        let first = self.volume_lists.len() as u32;
        self.volume_lists.extend_from_within(
            piece.first_volume as usize..(piece.first_volume + piece.volume_count) as usize,
        );
        self.volume_lists.push(v);
        Piece {
            first_volume: first,
            volume_count: piece.volume_count + 1,
            ..piece
        }
    }

    /// Splits `piece` by the region inside every plane of `planes` (in `carver.planes`):
    /// returns the part inside, if any, and appends the parts outside to `self.rest`.
    ///
    /// A piece the region misses is found out plane by plane: each plane before the one
    /// all of what is left lies outside has cut a part off it. Those cuts are undone, and
    /// it is appended whole: otherwise every region near a polygon would cut it up, and
    /// each part would be carved by every region after.
    /// Whether `piece`'s box meets the box `lo..hi`.
    fn piece_meets(&self, piece: &Piece, lo: Vec3, hi: Vec3) -> bool {
        let s = self.stride;
        let (mut plo, mut phi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for i in piece.start as usize..(piece.start + piece.count) as usize {
            let r = &self.records[i * s..];
            let p = Vec3::new(r[3], r[4], r[5]);
            (plo, phi) = (plo.min(p), phi.max(p));
        }
        plo.cmple(hi).all() && phi.cmpge(lo).all()
    }

    fn split_region(&mut self, carver: &Carver, piece: Piece, planes: Range<u32>, lined: usize) -> Option<Piece> {
        let (records, edges, rest) = (self.records.len(), self.edges.len(), self.rest.len());
        let mut current = piece;
        for k in planes {
            let plane = carver.planes[k as usize];
            let (front, back) = self.split(current, plane, lined);
            if let Some(back) = back {
                self.rest.push(back);
            }
            let Some(front) = front else {
                self.records.truncate(records);
                self.edges.truncate(edges);
                self.rest.truncate(rest);
                self.rest.push(piece);
                return None;
            };
            current = front;
        }
        Some(current)
    }

    /// Splits a piece by a plane into the parts in front of it and behind it (either may
    /// be missing), each keeping the piece's shadow mask. Points on the plane go to both.
    fn split(&mut self, piece: Piece, plane: Half, lined: usize) -> (Option<Piece>, Option<Piece>) {
        let s = self.stride;
        let n = piece.count as usize;
        let base = piece.start as usize;
        self.distances.clear();
        for i in 0..n {
            let r = &self.records[(base + i) * s..];
            let d = plane.distance(Vec3::new(r[3], r[4], r[5]));
            self.distances.push(if d.abs() <= ON_PLANE { 0.0 } else { d });
        }
        if self.distances.iter().all(|&d| d >= 0.0) {
            return (Some(piece), None);
        }
        if self.distances.iter().all(|&d| d <= 0.0) {
            return (None, Some(piece));
        }
        let mut front = std::mem::take(&mut self.front);
        let mut back = std::mem::take(&mut self.back);
        front.clear();
        back.clear();
        for i in 0..n {
            let j = (i + 1) % n;
            let (di, dj) = (self.distances[i], self.distances[j]);
            let crosses = (di > 0.0 && dj < 0.0) || (di < 0.0 && dj > 0.0);
            // The edge leaving vertex i on each side: along the cut where it leaves that
            // side from the plane, part of edge i where edge i is cut, or edge i whole.
            let edge = if crosses { self.part(base, n, i, lined) } else { self.edges[base + i] };
            if di >= 0.0 {
                front.push((base + i, if di == 0.0 && dj < 0.0 { Tag::Cut } else { Tag::Edge(edge) }));
            }
            if di <= 0.0 {
                back.push((base + i, if di == 0.0 && dj > 0.0 { Tag::Cut } else { Tag::Edge(edge) }));
            }
            if crosses {
                // The cut point, computed once for both sides.
                let t = di / (di - dj);
                let at = self.records.len() / s;
                for c in 0..s {
                    let (p, q) = (self.records[(base + i) * s + c], self.records[(base + j) * s + c]);
                    self.records.push(p + (q - p) * t);
                }
                self.edges.push(edge); // keeps edges parallel to records; not read
                // Entering a side, the edge continues along edge i; leaving it, along the cut.
                let (to_front, to_back) = if di < 0.0 {
                    (Tag::Edge(edge), Tag::Cut)
                } else {
                    (Tag::Cut, Tag::Edge(edge))
                };
                front.push((at, to_front));
                back.push((at, to_back));
            }
        }
        let keep = |p: Piece| Piece {
            shadowed: piece.shadowed,
            beamed: piece.beamed,
            blurred: piece.blurred,
            first_volume: piece.first_volume,
            volume_count: piece.volume_count,
            ..p
        };
        let f = self.append(&front).map(keep);
        let b = self.append(&back).map(keep);
        self.front = front;
        self.back = back;
        (f, b)
    }

    /// The clip-space point of record `v`.
    fn clip_point(&self, v: usize) -> Vec3 {
        let s = self.stride;
        Vec3::new(self.records[v * s], self.records[v * s + 1], self.records[v * s + 2])
    }

    /// How a part of edge `i` of the piece at `base` (of `n` vertices) is walked: along the
    /// whole edge.
    fn part(&self, base: usize, n: usize, i: usize, lined: usize) -> PieceEdge {
        match self.edges[base + i] {
            e @ PieceEdge::Clip(Edge::Plane(k)) if (k as usize) < lined => e,
            e @ PieceEdge::Line(..) => e,
            e @ PieceEdge::Clip(Edge::Input(_)) if self.keep_polygon_edges => e,
            PieceEdge::Clip(_) => {
                PieceEdge::Line(self.clip_point(base + i), self.clip_point(base + (i + 1) % n))
            }
        }
    }

    /// Appends a piece of existing records (by index), with the edge leaving each; a cut
    /// gets the line through its two endpoints, which the piece on its other side shares.
    fn append(&mut self, vertices: &[(usize, Tag)]) -> Option<Piece> {
        let n = vertices.len();
        if n < 3 {
            return None;
        }
        let s = self.stride;
        let start = self.records.len() / s;
        for &(v, _) in vertices {
            self.records.extend_from_within(v * s..(v + 1) * s);
        }
        for (i, &(_, tag)) in vertices.iter().enumerate() {
            let edge = match tag {
                Tag::Edge(e) => e,
                Tag::Cut => PieceEdge::Line(
                    self.clip_point(start + i),
                    self.clip_point(start + (i + 1) % n),
                ),
            };
            self.edges.push(edge);
        }
        Some(Piece {
            start: start as u32,
            count: n as u32,
            shadowed: 0,
            beamed: 0,
            blurred: 0,
            first_volume: 0,
            volume_count: 0,
        })
    }
}

/// How the edge leaving a vertex of a new piece is walked, while it is built.
#[derive(Clone, Copy)]
enum Tag {
    Edge(PieceEdge),
    /// Along the cutting plane.
    Cut,
}


/// A point on a portal (its first corner).
/// Whether directional `light` comes into a sector through level polygon `p`: a sky
/// surface facing away from it.
fn lets_in(geometry: &Mesh, light: &Light, p: u32) -> bool {
    let polygon = &geometry.polygons[p as usize];
    polygon.flags.sky() && polygon.plane.normal.dot(light.direction) > 0.0
}

/// Whether an opening into `sector` (its outline's position indices: a sky surface of it,
/// `own`, or a portal into it) meets one of the sector's other sky surfaces that directional
/// `light` comes in through, at an edge. The two let the light through together, so it has
/// no soft edge there; carved soft, each would let only part of it through at their shared
/// edge, leaving a dim seam (as between an open-air sector's walls and ceiling). Such an
/// opening is carved hard: the edges of openings that show (bounded by solid walls) are
/// soft as before.
fn open_air(geometry: &Mesh, light: &Light, sector: &moose_assets::Sector, outline: &[u32], own: Option<u32>) -> bool {
    sector.polygons.clone().filter(|&q| Some(q) != own && lets_in(geometry, light, q)).any(|q| {
        let other = &geometry.vertex_positions[geometry.polygons[q as usize].vertices()];
        (0..outline.len()).any(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
            (0..other.len()).any(|k| {
                let (c, d) = (other[k], other[(k + 1) % other.len()]);
                (c, d) == (b, a) || (c, d) == (a, b)
            })
        })
    })
}

/// The edges of portal `p` (out of `sector`) that another portal out of the sector shares
/// (the same two positions, either way round), where the light can go on out through that
/// one too. Nothing is there to block any of the light: what passes the edge on one side
/// goes out through the one portal, on the other side through the other (a room's floor
/// and wall openings meeting at a curb, say). So the window through `p` has no soft edge
/// there. Carved soft, it would take away the part of a light with a size on the far side
/// of the edge, and nothing would give it back where that part can't come round another
/// way (a light just inside the wall opening's plane, its sphere reaching past it: the
/// part beyond lights the floor below only back through the room, which isn't followed).
fn joined_edges(world: &World, geometry: &Mesh, source: &Source, sector: u32, p: u32) -> Vec<(Vec3, Vec3)> {
    let outline = &world.portals[p as usize].positions;
    let n = outline.len();
    let mut joined = Vec::new();
    for q in world.sectors[sector as usize].portals.clone().filter(|&q| q != p) {
        let other = &world.portals[q as usize];
        if !other.flags.render_through() || !source.faces(other.plane.normal, portal_point(geometry, other)) {
            continue;
        }
        let m = other.positions.len();
        for i in 0..n {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let shared = (0..m).any(|k| {
                let (c, d) = (other.positions[k], other.positions[(k + 1) % m]);
                (c, d) == (b, a) || (c, d) == (a, b)
            });
            if shared {
                joined.push((geometry.positions[a as usize], geometry.positions[b as usize]));
            }
        }
    }
    joined
}

/// Whether point `p` is on the line through `u` and `v`.
/// Whether the edge `a`-`b` lies along the edge `u`-`v`: on its line, its middle within it.
fn along(a: Vec3, b: Vec3, (u, v): (Vec3, Vec3)) -> bool {
    let d = v - u;
    let t = ((a + b) * 0.5 - u).dot(d) / d.length_squared().max(1e-12);
    on_line(a, u, v) && on_line(b, u, v) && (-1e-4..=1.0 + 1e-4).contains(&t)
}

/// A window's outline cut, at each corner between two of its edges on one line where one
/// is hard (along an edge of `joined`) and the other soft, across that line: into windows
/// each hard or soft all along it. A window's region is inside every one of its edges'
/// planes, and the hard edge's plane (the shadow's edge from the light's center) cut the
/// soft edge's penumbra off along all of the line. The cuts are joined edges (pushed to
/// `joined`): what passes one side goes through the one, the other side through the other,
/// as where two openings meet.
fn split_mixed(points: &[Vec3], joined: &mut Vec<(Vec3, Vec3)>) -> Vec<Vec<Vec3>> {
    let mut done = Vec::new();
    let mut work = vec![points.to_vec()];
    let mut next = Vec::new();
    while let Some(part) = work.pop() {
        let n = part.len();
        let hard = |i: usize| joined.iter().any(|&line| along(part[i], part[(i + 1) % n], line));
        let corner = (0..n).find(|&i| {
            let before = (i + n - 1) % n;
            on_line(part[(i + 1) % n], part[before], part[i]) && hard(before) != hard(i)
        });
        let Some(i) = corner.filter(|_| done.len() + work.len() < 8) else {
            done.push(part);
            continue;
        };
        let d = (part[(i + 1) % n] - part[i]).normalize();
        let across = Half { normal: d, offset: -d.dot(part[i]) };
        for side in [across, across.flip()] {
            let mut half = part.clone();
            clip_points(&mut half, &mut next, side);
            drop_near_duplicates(&mut half);
            if half.len() < 3 {
                continue;
            }
            let on: Vec<Vec3> = half.iter().copied().filter(|&q| across.distance(q).abs() < 1e-5).collect();
            if let [a, b] = on[..] {
                joined.push((a, b));
            }
            work.push(half);
        }
    }
    done
}

fn on_line(p: Vec3, u: Vec3, v: Vec3) -> bool {
    let d = v - u;
    let len2 = d.length_squared();
    len2 > 1e-12 && (p - u).cross(d).length() / len2.sqrt() < 1e-4
}

fn portal_point(geometry: &Mesh, portal: &moose_assets::Portal) -> Vec3 {
    geometry.positions[portal.positions[0] as usize]
}

/// Whether a mesh is convex: every position on or behind every polygon's plane (within a
/// small tolerance for its size).
/// Whether polygons `polygons` of `mesh` bound a convex shape: every one of their points
/// on or behind each of their planes.
fn is_convex(mesh: &Mesh, polygons: &[usize]) -> bool {
    let tolerance = 1e-4 * (mesh.bounds.max - mesh.bounds.min).length().max(1e-3);
    polygons.iter().all(|&k| {
        let plane = mesh.polygons[k].plane;
        polygons
            .iter()
            .flat_map(|&j| mesh.polygon_points(&mesh.polygons[j]))
            .all(|p| plane.distance(p) <= tolerance)
    })
}

/// The polygons a model casts shadows with, in parts (each convex, or cast face by face):
/// its shadow proxies, one part per bone (by their first corner's bone), if it has any (an
/// unskinned model's: one part per shape, its proxies that share corners); otherwise all
/// its polygons as one.
pub(crate) fn occluder_parts(mesh: &Mesh) -> Vec<Vec<usize>> {
    let proxies: Vec<usize> = (0..mesh.polygons.len()).filter(|&k| mesh.polygons[k].flags.proxy()).collect();
    if proxies.is_empty() {
        return vec![(0..mesh.polygons.len()).collect()];
    }
    let Some(skin) = &mesh.skin else {
        return connected_parts(mesh, &proxies);
    };
    let mut parts: Vec<(u16, Vec<usize>)> = Vec::new();
    for k in proxies {
        let first = mesh.vertex_positions[mesh.polygons[k].first_vertex as usize];
        let bone = skin.position_bones[first as usize];
        match parts.iter_mut().find(|(b, _)| *b == bone) {
            Some((_, part)) => part.push(k),
            None => parts.push((bone, vec![k])),
        }
    }
    parts.into_iter().map(|(_, part)| part).collect()
}

/// `polygons` in groups that share corners (positions), each a shape of its own: a model's
/// shadow proxies, boxes say, each convex where the whole isn't.
fn connected_parts(mesh: &Mesh, polygons: &[usize]) -> Vec<Vec<usize>> {
    // Union-find over the positions the polygons' corners use.
    let mut parent: Vec<u32> = (0..mesh.positions.len() as u32).collect();
    fn root(parent: &mut [u32], mut i: u32) -> u32 {
        while parent[i as usize] != i {
            parent[i as usize] = parent[parent[i as usize] as usize];
            i = parent[i as usize];
        }
        i
    }
    let corners = |k: usize| mesh.polygons[k].vertices().map(|v| mesh.vertex_positions[v]);
    for &k in polygons {
        let mut first = None;
        for p in corners(k) {
            let r = root(&mut parent, p);
            match first {
                None => first = Some(r),
                Some(f) if f != r => parent[r as usize] = f,
                _ => {}
            }
        }
    }
    let mut parts: Vec<(u32, Vec<usize>)> = Vec::new();
    for &k in polygons {
        let Some(p) = corners(k).next() else { continue };
        let r = root(&mut parent, p);
        match parts.iter_mut().find(|(q, _)| *q == r) {
            Some((_, part)) => part.push(k),
            None => parts.push((r, vec![k])),
        }
    }
    parts.into_iter().map(|(_, part)| part).collect()
}

/// Clips a convex outline to the half-space of `plane` (keeping points on it).
/// How close two corners of a window's outline are to count as one, in meters.
const SAME_POINT: f32 = 1e-4;

/// Drops corners of the closed outline `points` within [`SAME_POINT`] of the one before
/// them (and the last, of the first).
fn drop_near_duplicates(points: &mut Vec<Vec3>) {
    points.dedup_by(|b, a| a.distance(*b) < SAME_POINT);
    while points.len() > 1 && points[0].distance(points[points.len() - 1]) < SAME_POINT {
        points.pop();
    }
}

fn clip_points(points: &mut Vec<Vec3>, next: &mut Vec<Vec3>, plane: Half) {
    next.clear();
    let n = points.len();
    for i in 0..n {
        let (a, b) = (points[i], points[(i + 1) % n]);
        let (da, db) = (plane.distance(a), plane.distance(b));
        if da >= 0.0 {
            next.push(a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            next.push(a + (b - a) * (da / (da - db)));
        }
    }
    std::mem::swap(points, next);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An unskinned model's proxies that share no corners are parts of their own: two
    /// boxes, each convex, where both together aren't.
    #[test]
    fn unskinned_proxies_part_by_shape() {
        use moose_assets::{Aabb, Plane, PolyFlags, Polygon};
        const FACES: [[u32; 4]; 6] = [[4, 6, 2, 0], [3, 7, 5, 1], [1, 5, 4, 0], [6, 7, 3, 2], [2, 3, 1, 0], [5, 7, 6, 4]];
        let mut positions = Vec::new();
        let mut vertex_positions = Vec::new();
        let mut polygons = Vec::new();
        for offset in [Vec3::ZERO, Vec3::new(3.0, 0.0, 0.0)] {
            let base = positions.len() as u32;
            positions.extend((0..8).map(|c| {
                offset + Vec3::new((c & 1) as f32, (c >> 1 & 1) as f32, (c >> 2 & 1) as f32)
            }));
            for face in FACES {
                let first_vertex = vertex_positions.len() as u32;
                vertex_positions.extend(face.iter().map(|&c| base + c));
                polygons.push(Polygon {
                    first_vertex,
                    vertex_count: 4,
                    plane: Plane { normal: Vec3::Y, d: 0.0 },
                    flags: PolyFlags(PolyFlags::PROXY),
                    material: moose_assets::NO_MATERIAL,
                });
            }
        }
        let mut mesh = Mesh {
            name: "boxes".into(),
            positions: positions.clone(),
            vertex_positions,
            attribs: Vec::new(),
            polygons,
            bounds: Aabb::from_points([]),
            skin: None,
        };
        mesh.set_positions(&positions);
        let parts = occluder_parts(&mesh);
        assert_eq!(parts.len(), 2);
        assert!(parts.iter().all(|part| part.len() == 6 && is_convex(&mesh, part)));
        let all: Vec<usize> = (0..12).collect();
        assert!(!is_convex(&mesh, &all));
    }

    /// As the tests carve: one polygon at a time, into the carver's own pieces.
    impl Carver {
        fn carve(&mut self, records: &[f32], edges: &[Edge], stride: usize, lined: usize, receiver: &Receiver) -> &[Piece] {
            let mut own = std::mem::take(&mut self.own);
            own.carve(self, records, edges, stride, lined, receiver);
            self.own = own;
            &self.own.pieces
        }

        fn piece(&self, i: usize) -> Piece {
            self.own.piece(i)
        }

        fn records(&self, piece: &Piece) -> &[f32] {
            self.own.records(piece)
        }

        fn edges(&self, piece: &Piece) -> &[PieceEdge] {
            self.own.edges(piece)
        }

        fn soft_values(&self, piece: &Piece, out: &mut Vec<(f32, f32)>) -> u32 {
            self.own.soft_values(self, piece, out)
        }
    }

    /// A carver with one caster: a light at `light` casting the shadows of the given
    /// convex occluders (each a list of faces), lighting its own sector 0 whole.
    fn carver(light: Vec3, occluders: &[&[&[Vec3]]]) -> Carver {
        let mut c = Carver::default();
        for faces in occluders {
            c.points.clear();
            c.faces.clear();
            for face in *faces {
                let start = c.points.len();
                c.points.extend_from_slice(face);
                c.faces.push(start..c.points.len());
            }
            c.add_volume(&Light::point(0, light, Vec3::ONE, 100.0), 0, None);
        }
        c.casters.push(Caster {
            bit: 1,
            is_static: false,
            source: Source::Point { at: light, radius: 0.0 },
            range: 100.0,
            light: Light::point(0, light, Vec3::ONE, 100.0),
            whole: Some(0),
            windows: 0..0,
            volumes: 0..c.volumes.len() as u32,
            shadows: true,
            beam: None,
        });
        c
    }

    /// Clip records for a world-space polygon: clip coordinates are the world ones (any
    /// affine map would do), then one weight per vertex.
    fn records(points: &[Vec3]) -> Vec<f32> {
        let n = points.len();
        points
            .iter()
            .enumerate()
            .flat_map(|(i, p)| {
                let mut r = vec![p.x, p.z, p.y + 10.0, p.x, p.y, p.z];
                r.extend((0..n).map(|k| if k == i { 1.0 } else { 0.0 }));
                r
            })
            .collect()
    }

    /// A level polygon in sector 0 on the plane through `point` facing `normal`.
    fn at(normal: Vec3, point: Vec3) -> Receiver<'static> {
        Receiver { sectors: &[0], entity: None, normal, point, parts: Parts::All, beams: true, hard: false }
    }

    fn area(records: &[f32], stride: usize) -> f32 {
        let p: Vec<Vec3> = records.chunks(stride).map(|r| Vec3::new(r[3], r[4], r[5])).collect();
        (1..p.len() - 1)
            .map(|i| (p[i] - p[0]).cross(p[i + 1] - p[0]))
            .sum::<Vec3>()
            .length()
            / 2.0
    }

    #[test]
    fn a_square_shadows_the_floor_below_it() {
        // A light 3 m above a 4 m floor, a 1 m square 2 m below it: its shadow on the floor
        // is 1.5 m square.
        let light = Vec3::new(0.0, 3.0, 0.0);
        let square = [
            Vec3::new(-0.5, 1.0, -0.5),
            Vec3::new(-0.5, 1.0, 0.5),
            Vec3::new(0.5, 1.0, 0.5),
            Vec3::new(0.5, 1.0, -0.5),
        ];
        let mut c = carver(light, &[&[&square]]);
        assert_eq!(c.volumes.len(), 1, "the square faces the light");
        let floor = [
            Vec3::new(-2.0, 0.0, -2.0),
            Vec3::new(-2.0, 0.0, 2.0),
            Vec3::new(2.0, 0.0, 2.0),
            Vec3::new(2.0, 0.0, -2.0),
        ];
        let stride = RECORD_FLOATS + 4;
        let input = records(&floor);
        let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
        let n = c.carve(&input, &edges, stride, 0, &at(Vec3::Y, floor[0])).len();
        let (mut lit, mut dark) = (0.0, 0.0);
        for i in 0..n {
            let piece = c.piece(i);
            let a = area(c.records(&piece), stride);
            if piece.shadowed & 1 != 0 {
                dark += a;
                // Inside the shadow's square.
                for r in c.records(&piece).chunks(stride) {
                    assert!(r[3].abs() <= 0.7501 && r[5].abs() <= 0.7501, "{r:?}");
                }
            } else {
                lit += a;
            }
            // Every edge made by a cut, or part of a cut edge, is walked along a line.
            let whole = c
                .edges(&piece)
                .iter()
                .filter(|e| matches!(e, PieceEdge::Clip(_)))
                .count();
            assert!(whole <= 2, "at most two of the floor's corners survive whole in a piece");
        }
        assert!((dark - 2.25).abs() < 1e-4, "shadow area {dark}");
        assert!((lit + dark - 16.0).abs() < 1e-3, "pieces cover the floor: {}", lit + dark);

        // The square itself (on its own cap) and the floor seen from below are lit.
        let n = c.carve(&records(&square), &edges, stride, 0, &at(Vec3::Y, square[0])).len();
        assert!((0..n).all(|i| c.piece(i).shadowed == 0));
    }

    #[test]
    fn a_shadow_that_misses_the_floor_leaves_it_whole() {
        // A square off to one side: its shadow lands past the floor, but the planes through
        // the light and its two edges toward the floor cross it, and those are tried before
        // the plane through its near edge, which all of the floor is outside.
        let light = Vec3::new(0.0, 3.0, 0.0);
        let square = [
            Vec3::new(9.5, 1.0, 0.5),
            Vec3::new(10.5, 1.0, 0.5),
            Vec3::new(10.5, 1.0, -0.5),
            Vec3::new(9.5, 1.0, -0.5),
        ];
        let floor = [
            Vec3::new(-2.0, 0.0, -2.0),
            Vec3::new(-2.0, 0.0, 2.0),
            Vec3::new(2.0, 0.0, 2.0),
            Vec3::new(2.0, 0.0, -2.0),
        ];
        let stride = RECORD_FLOATS + 4;
        let input = records(&floor);
        let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
        let mut c = carver(light, &[&[&square]]);
        // Not cut along those planes: left as it was.
        let n = c.carve(&input, &edges, stride, 0, &at(Vec3::Y, floor[0])).len();
        assert_eq!(n, 1);
        let piece = c.piece(0);
        assert_eq!(c.records(&piece), &input[..]);
        assert_eq!(piece.shadowed, 0);
        assert!(c.edges(&piece).iter().all(|e| matches!(e, PieceEdge::Clip(Edge::Input(_)))));

        // With a shadow that does fall on it as well, that one alone is carved.
        let over = [
            Vec3::new(-0.5, 1.0, -0.5),
            Vec3::new(-0.5, 1.0, 0.5),
            Vec3::new(0.5, 1.0, 0.5),
            Vec3::new(0.5, 1.0, -0.5),
        ];
        let alone = carver(light, &[&[&over]]).carve(&input, &edges, stride, 0, &at(Vec3::Y, floor[0])).len();
        let mut c = carver(light, &[&[&square], &[&over]]);
        let n = c.carve(&input, &edges, stride, 0, &at(Vec3::Y, floor[0])).len();
        assert_eq!(n, alone, "the square's shadow cuts nothing");
        let (mut lit, mut dark) = (0.0, 0.0);
        for i in 0..n {
            let piece = c.piece(i);
            let a = area(c.records(&piece), stride);
            if piece.shadowed & 1 != 0 { dark += a } else { lit += a }
        }
        assert!((dark - 2.25).abs() < 1e-4, "shadow area {dark}");
        assert!((lit + dark - 16.0).abs() < 1e-3, "pieces cover the floor: {}", lit + dark);
    }

    #[test]
    fn a_point_is_as_lit_as_carving_would_have_it() {
        // A light 3 m above the floor, a 1 m square 2 m below it: its shadow on the floor is
        // 1.5 m square.
        let light = Vec3::new(0.0, 3.0, 0.0);
        let square = [
            Vec3::new(-0.5, 1.0, -0.5),
            Vec3::new(-0.5, 1.0, 0.5),
            Vec3::new(0.5, 1.0, 0.5),
            Vec3::new(0.5, 1.0, -0.5),
        ];
        let c = carver(light, &[&[&square]]);
        let at = |x: f32, z: f32| c.reaching(0, Vec3::new(x, 0.0, z), 0, None);
        assert_eq!(at(0.0, 0.0), 0.0);
        assert_eq!(at(0.7, -0.7), 0.0);
        assert_eq!(at(0.8, 0.0), 1.0);
        assert_eq!(at(2.0, 2.0), 1.0);
        // Its own entity's surface isn't shadowed by it; another light's slot, none at all.
        assert_eq!(c.reaching(5, Vec3::ZERO, 0, None), 1.0);
    }

    #[test]
    fn cut_points_are_shared_by_both_sides() {
        let light = Vec3::new(0.0, 3.0, 0.0);
        let half = [
            Vec3::new(0.0, 1.0, -5.0),
            Vec3::new(0.0, 1.0, 5.0),
            Vec3::new(5.0, 1.0, 5.0),
            Vec3::new(5.0, 1.0, -5.0),
        ];
        let mut c = carver(light, &[&[&half]]);
        let floor = [
            Vec3::new(-2.0, 0.0, -2.0),
            Vec3::new(-2.0, 0.0, 2.0),
            Vec3::new(2.0, 0.0, 2.0),
            Vec3::new(2.0, 0.0, -2.0),
        ];
        let stride = RECORD_FLOATS + 4;
        let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
        let n = c.carve(&records(&floor), &edges, stride, 0, &at(Vec3::Y, floor[0])).len();
        assert_eq!(n, 2);
        let (a, b) = (c.piece(0), c.piece(1));
        let points = |p: &Piece| -> Vec<[u32; 3]> {
            c.records(p)
                .chunks(stride)
                .map(|r| [r[0].to_bits(), r[1].to_bits(), r[2].to_bits()])
                .collect()
        };
        let (pa, pb) = (points(&a), points(&b));
        assert_eq!(pa.iter().filter(|p| pb.contains(p)).count(), 2, "two bit-identical cut points");
    }

    /// A cube's faces, counter-clockwise from outside.
    fn cube(center: Vec3, half: f32) -> Vec<Vec<Vec3>> {
        let c = |x: f32, y: f32, z: f32| center + Vec3::new(x, y, z) * half;
        vec![
            vec![c(-1., -1., 1.), c(1., -1., 1.), c(1., 1., 1.), c(-1., 1., 1.)],
            vec![c(1., -1., -1.), c(-1., -1., -1.), c(-1., 1., -1.), c(1., 1., -1.)],
            vec![c(1., -1., 1.), c(1., -1., -1.), c(1., 1., -1.), c(1., 1., 1.)],
            vec![c(-1., -1., -1.), c(-1., -1., 1.), c(-1., 1., 1.), c(-1., 1., -1.)],
            vec![c(-1., 1., 1.), c(1., 1., 1.), c(1., 1., -1.), c(-1., 1., -1.)],
            vec![c(-1., -1., -1.), c(1., -1., -1.), c(1., -1., 1.), c(-1., -1., 1.)],
        ]
    }

    #[test]
    fn a_cube_casts_one_volume_its_outline_bounds() {
        // A light off the cube's corner sees three of its faces; its outline is six edges.
        let light = Vec3::new(2.0, 4.0, 1.0);
        let faces = cube(Vec3::new(0.0, 1.5, 0.0), 0.5);
        let refs: Vec<&[Vec3]> = faces.iter().map(|f| f.as_slice()).collect();
        let mut c = carver(light, &[&refs]);
        assert_eq!(c.volumes.len(), 1);
        assert_eq!(c.volumes[0].planes.len(), 6 + 3, "six outline planes, three faces'");

        // Its shadow on the floor: the convex hull of its corners projected from the light.
        let corners: Vec<Vec3> = faces.iter().flatten().copied().collect();
        let mut shadow: Vec<(f32, f32)> = corners
            .iter()
            .map(|&p| {
                let t = light.y / (light.y - p.y);
                let q = light + (p - light) * t;
                (q.x, q.z)
            })
            .collect();
        shadow.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let cross = |o: (f32, f32), a: (f32, f32), b: (f32, f32)| {
            (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
        };
        let mut hull: Vec<(f32, f32)> = Vec::new();
        for pass in 0..2 {
            let start = hull.len();
            let points: Vec<_> = if pass == 0 { shadow.clone() } else { shadow.iter().rev().copied().collect() };
            for p in points {
                while hull.len() >= start + 2 && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0 {
                    hull.pop();
                }
                hull.push(p);
            }
            hull.pop();
        }
        let expected: f32 = (0..hull.len())
            .map(|i| cross((0.0, 0.0), hull[i], hull[(i + 1) % hull.len()]))
            .sum::<f32>()
            .abs()
            / 2.0;

        let floor = [
            Vec3::new(-10.0, 0.0, -10.0),
            Vec3::new(-10.0, 0.0, 10.0),
            Vec3::new(10.0, 0.0, 10.0),
            Vec3::new(10.0, 0.0, -10.0),
        ];
        let stride = RECORD_FLOATS + 4;
        let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
        let n = c.carve(&records(&floor), &edges, stride, 0, &at(Vec3::Y, floor[0])).len();
        let dark: f32 = (0..n)
            .map(|i| c.piece(i))
            .filter(|p| p.shadowed != 0)
            .map(|p| area(c.records(&p), stride))
            .sum();
        assert!((dark - expected).abs() < 1e-3 * expected, "shadow {dark}, expected {expected}");
        // The shadow, and a ring of pieces around it: at most one per outline plane.
        assert!(n <= 1 + 6, "{n} pieces");

        // Its own faces toward the light stay lit.
        for face in &faces {
            let normal = (face[1] - face[0]).cross(face[2] - face[0]).normalize();
            if normal.dot(light - face[0]) <= 0.0 {
                continue;
            }
            let edges: Vec<Edge> = (0..face.len() as u16).map(Edge::Input).collect();
            let n = c.carve(&records(face), &edges, RECORD_FLOATS + 4, 0, &at(normal, face[0])).len();
            assert!((0..n).all(|i| c.piece(i).shadowed == 0));
        }
    }

    #[test]
    fn a_big_light_over_many_faces_shadows_about_as_much_as_over_one() {
        // A 1 m square 0.8 m under a light of radius 0.6, 3 m over the floor, cut into
        // triangles: the light it keeps off the floor, summed over it, is the square's
        // area seen from the light's points, about (3 / 0.8)^2 = 14 m^2. Carved face by
        // face with every edge soft, the triangles' penumbras added up to the whole floor
        // dark (34 m^2 cut 4 by 4); with their shared edges hard, about the square's.
        for (radius, height, split) in [(0.6_f32, 2.2_f32, 1usize), (0.6, 2.2, 4)] {
            {
                let center = Vec3::new(0.0, 3.0, 0.0);
                let mut light = Light::point(0, center, Vec3::ONE, 100.0);
                light.radius = radius;
                let mut c = Carver::default();
                let mut faces = Vec::new();
                let n = split;
                for i in 0..n {
                    for j in 0..n {
                        let x0 = -0.5 + i as f32 / n as f32;
                        let z0 = -0.5 + j as f32 / n as f32;
                        let s = 1.0 / n as f32;
                        let (a, b, cc, d) = (
                            Vec3::new(x0, height, z0),
                            Vec3::new(x0, height, z0 + s),
                            Vec3::new(x0 + s, height, z0 + s),
                            Vec3::new(x0 + s, height, z0),
                        );
                        let k = c.points.len();
                        c.points.extend_from_slice(&[a, b, cc, a, cc, d]);
                        faces.push(k..k + 3);
                        faces.push(k + 3..k + 6);
                    }
                }
                let joined = faces_joined(&c.points, &faces, &Source::of(&light));
                for (face, joined) in faces.iter().zip(&joined) {
                    c.faces.clear();
                    c.faces.push(face.clone());
                    c.add_volume_joined(&light, 0, None, joined);
                }
                let nv = c.volumes.len() as u32;
                c.casters.push(Caster {
                    bit: 1,
                    is_static: false,
                    source: Source::Point { at: center, radius: 0.0 },
                    range: 100.0,
                    light: Light::point(0, center, Vec3::ONE, 100.0),
                    whole: Some(0),
                    windows: 0..0,
                    volumes: 0..nv,
                    shadows: true,
                    beam: None,
                });
                let floor = [
                    Vec3::new(-3.0, 0.0, -3.0),
                    Vec3::new(-3.0, 0.0, 3.0),
                    Vec3::new(3.0, 0.0, 3.0),
                    Vec3::new(3.0, 0.0, -3.0),
                ];
                let stride = RECORD_FLOATS + 4;
                let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
                let np = c.carve(&records(&floor), &edges, stride, 0, &at(Vec3::Y, floor[0])).len();
                let (mut core, mut soft, mut dark) = (0.0, 0.0, 0.0);
                for i in 0..np {
                    let p = c.piece(i);
                    let a = area(c.records(&p), stride);
                    if p.shadowed != 0 {
                        core += a;
                        dark += a;
                    } else if p.volume_count > 0 {
                        soft += a;
                        let mut values = Vec::new();
                        c.soft_values(&p, &mut values);
                        let mean = values.iter().map(|v| v.0).sum::<f32>() / values.len().max(1) as f32;
                        dark += a * (1.0 - mean);
                    }
                }
                let _ = (core, soft, radius, height);
                assert!((8.0..20.0).contains(&dark), "cut {split} by {split}: {dark} m^2 dark, of {np} pieces");
            }
        }
    }

    #[test]
    fn faces_sharing_an_edge_shadow_as_one() {
        // The square of `a_light_with_a_size_casts_a_core_and_a_soft_edge` as two triangles,
        // carved face by face as a non-convex occluder's are: their shared edge is hard, so
        // they cast the square's core and soft edge.
        let center = Vec3::new(0.0, 3.0, 0.0);
        let mut light = Light::point(0, center, Vec3::ONE, 100.0);
        light.radius = 0.2;
        let (a, b, cc, d) = (
            Vec3::new(-0.5, 1.0, -0.5),
            Vec3::new(-0.5, 1.0, 0.5),
            Vec3::new(0.5, 1.0, 0.5),
            Vec3::new(0.5, 1.0, -0.5),
        );
        let mut c = Carver::default();
        c.points.extend_from_slice(&[a, b, cc, a, cc, d]);
        let faces = vec![0..3, 3..6];
        let joined = faces_joined(&c.points, &faces, &Source::of(&light));
        assert_eq!(joined, vec![vec![(cc, a)], vec![(a, cc)]], "the diagonal");
        for (face, joined) in faces.iter().zip(&joined) {
            c.faces.clear();
            c.faces.push(face.clone());
            c.add_volume_joined(&light, 0, None, joined);
        }
        assert_eq!(c.volumes.len(), 2);
        c.casters.push(Caster {
            bit: 1,
            is_static: false,
            source: Source::Point { at: center, radius: 0.0 },
            range: 100.0,
            light: Light::point(0, center, Vec3::ONE, 100.0),
            whole: Some(0),
            windows: 0..0,
            volumes: 0..2,
            shadows: true,
            beam: None,
        });
        let floor = [
            Vec3::new(-3.0, 0.0, -3.0),
            Vec3::new(-3.0, 0.0, 3.0),
            Vec3::new(3.0, 0.0, 3.0),
            Vec3::new(3.0, 0.0, -3.0),
        ];
        let stride = RECORD_FLOATS + 4;
        let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
        let n = c.carve(&records(&floor), &edges, stride, 0, &at(Vec3::Y, floor[0])).len();
        let (mut core, mut soft, mut total) = (0.0, 0.0, 0.0);
        for i in 0..n {
            let p = c.piece(i);
            let a = area(c.records(&p), stride);
            total += a;
            if p.shadowed != 0 {
                core += a;
            } else if p.volume_count > 0 {
                soft += a;
            }
        }
        assert!((total - 36.0).abs() < 1e-3, "pieces cover the floor: {total}");
        assert!((core - 1.3 * 1.3).abs() < 0.1, "core {core}");
        assert!((core + soft - 1.7 * 1.7).abs() < 0.15, "core and soft edge {}", core + soft);
    }

    #[test]
    fn a_light_with_a_size_casts_a_core_and_a_soft_edge() {
        // A 1 m square 2 m below a light of radius 0.2, over a floor 1 m below it. Seen in
        // section, the core's edge runs from the light's far side past the square's edge
        // (x = 0.5 + 0.3 / 2 = 0.65 on the floor) and the soft edge's outer side from its
        // near side (0.5 + 0.7 / 2 = 0.85); tangent planes differ from those a little.
        let center = Vec3::new(0.0, 3.0, 0.0);
        let mut light = Light::point(0, center, Vec3::ONE, 100.0);
        light.radius = 0.2;
        let square = [
            Vec3::new(-0.5, 1.0, -0.5),
            Vec3::new(-0.5, 1.0, 0.5),
            Vec3::new(0.5, 1.0, 0.5),
            Vec3::new(0.5, 1.0, -0.5),
        ];
        let mut c = Carver::default();
        c.points.extend_from_slice(&square);
        c.faces.push(0..4);
        c.add_volume(&light, 0, None);
        c.casters.push(Caster {
            bit: 1,
            is_static: false,
            source: Source::Point { at: center, radius: 0.0 },
            range: 100.0,
            light: Light::point(0, center, Vec3::ONE, 100.0),
            whole: Some(0),
            windows: 0..0,
            volumes: 0..1,
            shadows: true,
            beam: None,
        });
        assert_eq!(c.wedges.len(), 4, "a wedge per outline edge");
        let floor = [
            Vec3::new(-3.0, 0.0, -3.0),
            Vec3::new(-3.0, 0.0, 3.0),
            Vec3::new(3.0, 0.0, 3.0),
            Vec3::new(3.0, 0.0, -3.0),
        ];
        let stride = RECORD_FLOATS + 4;
        let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
        let n = c.carve(&records(&floor), &edges, stride, 0, &at(Vec3::Y, floor[0])).len();
        let (mut core, mut soft, mut total) = (0.0, 0.0, 0.0);
        let mut reach: f32 = 0.0;
        for i in 0..n {
            let p = c.piece(i);
            let a = area(c.records(&p), stride);
            total += a;
            if p.shadowed != 0 {
                core += a;
            } else if p.volume_count > 0 {
                soft += a;
                for r in c.records(&p).chunks(stride) {
                    reach = reach.max(r[3].abs()).max(r[5].abs());
                }
            }
        }
        assert!((total - 36.0).abs() < 1e-3, "pieces cover the floor: {total}");
        assert!((core - 1.3 * 1.3).abs() < 0.1, "core {core}");
        assert!((core + soft - 1.7 * 1.7).abs() < 0.15, "core and soft edge {}", core + soft);
        assert!((reach - 0.85).abs() < 0.02, "soft edge reaches {reach}");

        // The light reaching the soft pieces' vertices: all of it where the soft edge
        // starts, none where the core does, and between on the way.
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        for i in 0..n {
            let p = c.piece(i);
            let mut values = Vec::new();
            let slots = c.soft_values(&p, &mut values);
            if p.volume_count == 0 {
                assert_eq!(slots, 0);
                continue;
            }
            assert_eq!(slots, 1);
            for (r, &(v, _)) in c.records(&p).chunks(stride).zip(&values) {
                assert!((0.0..=1.0).contains(&v), "{v}");
                let (x, z) = (r[3].abs(), r[5].abs());
                if x.max(z) > 0.84 && x.min(z) < 0.5 {
                    assert!(v > 0.99, "outer edge {v} at {x}, {z}");
                }
                if x.max(z) < 0.66 && x.min(z) < 0.5 && x.max(z) > 0.6 {
                    assert!(v < 0.01, "core's edge {v} at {x}, {z}");
                }
                (lo, hi) = (lo.min(v), hi.max(v));
            }
        }
        assert!(lo < 0.01 && hi > 0.99, "{lo}..{hi}");
    }

    /// A 1 m square 2 m below a light of radius 0.2 and 1 m above a floor, as in
    /// `a_light_with_a_size_casts_a_core_and_a_soft_edge`: the carver, the floor's records
    /// and edges.
    fn square_over_floor(light: &Light) -> (Carver, Vec<f32>, Vec<Edge>, usize) {
        let center = light.position;
        let square = [
            Vec3::new(-0.5, 1.0, -0.5),
            Vec3::new(-0.5, 1.0, 0.5),
            Vec3::new(0.5, 1.0, 0.5),
            Vec3::new(0.5, 1.0, -0.5),
        ];
        let mut c = Carver::default();
        c.points.extend_from_slice(&square);
        c.faces.push(0..4);
        c.add_volume(light, 0, None);
        c.casters.push(Caster {
            bit: 1,
            is_static: false,
            source: Source::Point { at: center, radius: 0.0 },
            range: 100.0,
            light: Light::point(0, center, Vec3::ONE, 100.0),
            whole: Some(0),
            windows: 0..0,
            volumes: 0..1,
            shadows: true,
            beam: None,
        });
        let floor = [
            Vec3::new(-3.0, 0.0, -3.0),
            Vec3::new(-3.0, 0.0, 3.0),
            Vec3::new(3.0, 0.0, 3.0),
            Vec3::new(3.0, 0.0, -3.0),
        ];
        (c, records(&floor), (0..4).map(Edge::Input).collect(), RECORD_FLOATS + 4)
    }

    #[test]
    fn a_surface_in_a_mirror_takes_hard_shadows() {
        // The square's hard shadow, from the light's center: 1.5 m across on the floor.
        let center = Vec3::new(0.0, 3.0, 0.0);
        let mut light = Light::point(0, center, Vec3::ONE, 100.0);
        light.radius = 0.2;
        let (mut c, floor, edges, stride) = square_over_floor(&light);
        let receiver = Receiver { hard: true, ..at(Vec3::Y, Vec3::ZERO) };
        let n = c.carve(&floor, &edges, stride, 0, &receiver).len();
        let mut dark = 0.0;
        for i in 0..n {
            let p = c.piece(i);
            assert_eq!(p.volume_count, 0, "no soft edges");
            if p.shadowed != 0 {
                dark += area(c.records(&p), stride);
            }
        }
        assert!((dark - 1.5 * 1.5).abs() < 1e-3, "hard shadow {dark}");
    }

    #[test]
    fn a_blurred_caster_marks_its_hard_shadow_and_how_wide_its_edge_is() {
        // Carved hard and marked blurred, not dark; its edge on the floor at x = 0.75 is
        // 1.03 m from the square's edge, which is 2.06 m from the light: 0.4 * 1.03 / 2.06
        // = 0.2 m wide.
        let center = Vec3::new(0.0, 3.0, 0.0);
        let light = Light::point(0, center, Vec3::ONE, 100.0);
        let (mut c, floor, edges, stride) = square_over_floor(&light);
        c.volumes[0].blur = true;
        c.volumes[0].size = Source::Point { at: center, radius: 0.2 };
        let n = c.carve(&floor, &edges, stride, 0, &at(Vec3::Y, Vec3::ZERO)).len();
        let mut blurred = 0.0;
        for i in 0..n {
            let p = c.piece(i);
            assert_eq!(p.shadowed, 0, "not in full shadow");
            if p.blurred != 0 {
                blurred += area(c.records(&p), stride);
            }
        }
        assert!((blurred - 1.5 * 1.5).abs() < 1e-3, "blurred shadow {blurred}");
        let width = c.penumbra_width(0, Vec3::new(0.75, 0.0, 0.0), None);
        assert!((width - 0.2).abs() < 1e-3, "width {width}");
        assert_eq!(c.penumbra_width(0, Vec3::new(2.0, 0.0, 0.0), None), 0.0, "outside it");
    }

    #[test]
    fn a_light_level_with_a_face_still_softens_the_edge_past_it() {
        // A crate turned 15 degrees, its top 0.13 m below a light of radius 0.2 some 4 m
        // away, which shines past it at a wall behind: the light straddles the plane of the
        // crate's top. Its top edges' soft edges stop at that plane rather than cutting
        // through the crate, and the shadow on the wall fades at its top.
        use glam::Quat;
        let at_light = Vec3::new(-1.22, 2.13, 6.0);
        let mut light = Light::point(0, at_light, Vec3::ONE, 100.0);
        light.radius = 0.2;
        let turn = Quat::from_rotation_y(15f32.to_radians());
        let corners: Vec<Vec3> =
            cube(Vec3::ZERO, 0.5).concat().iter().map(|&p| Vec3::new(-2.5, 1.5, 2.0) + turn * p).collect();
        let mut c = Carver::default();
        for face in corners.chunks(4) {
            let start = c.points.len();
            c.points.extend_from_slice(face);
            c.faces.push(start..c.points.len());
        }
        c.add_volume(&light, 0, None);
        assert_eq!(c.wedges.len(), 6);
        for w in &c.wedges {
            let cut = corners.iter().map(|&p| w.outer.distance(p)).fold(f32::INFINITY, f32::min);
            assert!(cut > -1e-4, "an outer plane passes {cut} m into the crate");
        }
        c.casters.push(Caster {
            bit: 1,
            is_static: false,
            source: Source::Point { at: at_light, radius: 0.0 },
            range: 100.0,
            light: Light::point(0, at_light, Vec3::ONE, 100.0),
            whole: Some(0),
            windows: 0..0,
            volumes: 0..1,
            shadows: true,
            beam: None,
        });
        // The wall at z = 0, facing the light; clip x and y are the wall's.
        let wall = [
            Vec3::new(-4.0, 0.0, 0.0),
            Vec3::new(-1.0, 0.0, 0.0),
            Vec3::new(-1.0, 4.0, 0.0),
            Vec3::new(-4.0, 4.0, 0.0),
        ];
        let records: Vec<f32> = wall
            .iter()
            .enumerate()
            .flat_map(|(i, p)| {
                let mut r = vec![p.x, p.y, 10.0, p.x, p.y, p.z];
                r.extend((0..4).map(|k| if k == i { 1.0 } else { 0.0 }));
                r
            })
            .collect();
        let stride = RECORD_FLOATS + 4;
        let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
        let n = c.carve(&records, &edges, stride, 0, &at(Vec3::Z, wall[0])).len();
        // Up the wall through the middle of the crate's shadow: full shadow, then its soft
        // edge (some centimeters of it), then light.
        // Each piece's outline, and what it is: full shadow, soft, or lit.
        let pieces: Vec<(Vec<(f32, f32)>, char)> = (0..n)
            .map(|i| {
                let p = c.piece(i);
                let outline = c.records(&p).chunks(stride).map(|r| (r[3], r[4])).collect();
                let kind = if p.shadowed != 0 { 'F' } else if p.volume_count > 0 { 'S' } else { 'L' };
                (outline, kind)
            })
            .collect();
        let inside = |outline: &[(f32, f32)], (x, y): (f32, f32)| {
            let signs = (0..outline.len()).map(|i| {
                let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
                (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0)
            });
            let signs: Vec<f32> = signs.filter(|d| d.abs() > 1e-7).collect();
            signs.iter().all(|&d| d > 0.0) || signs.iter().all(|&d| d < 0.0)
        };
        let kinds: Vec<char> = (0..160)
            .map(|k| {
                let q = (-3.0, 1.5 + k as f32 * 0.004);
                pieces.iter().find(|(o, _)| inside(o, q)).map_or('?', |&(_, kind)| kind)
            })
            .collect();
        let line: String = kinds.iter().collect();
        let (full, lit) = (line.rfind('F').unwrap(), line.find('L').unwrap());
        assert!(full < lit && line[full + 1..lit].chars().all(|k| k == 'S'), "{line}");
        assert!(lit - full > 8, "a soft edge over 3 cm: {line}");
    }

    #[test]
    fn soft_edges_are_taken_at_the_point() {
        use crate::frame::{ShadowSoft, ShadowWedge, soft_reach};
        use glam::Vec4;
        // A soft edge along z: covering none of the light at x <= 0 (its outer plane, facing
        // +x into the shadow), all of it at x >= 1 (its inner one), smoothstep between.
        let edge = ShadowWedge { outer: Vec4::new(1.0, 0.0, 0.0, 0.0), inner: Vec4::new(1.0, 0.0, 0.0, -1.0) };
        let wedges = [edge];
        let window = [ShadowSoft { wedges: 0..1, window: true }];
        let occluder = [ShadowSoft { wedges: 0..1, window: false }];
        let at = |softs: &[ShadowSoft], x: f32| soft_reach(softs, &wedges, Vec3::new(x, 0.0, 3.0));
        // A window lets through what the edge doesn't cover; an occluder takes what it does.
        assert_eq!((at(&window, -0.5), at(&window, 0.5), at(&window, 1.5)), (1.0, 0.5, 0.0));
        assert_eq!((at(&occluder, -0.5), at(&occluder, 0.5), at(&occluder, 1.5)), (1.0, 0.5, 0.0));
        assert!((at(&window, 0.25) - (1.0 - 0.15625)).abs() < 1e-6);
        // Two windows' parts add up (capped); an occluder takes its part of that.
        let both = [ShadowSoft { wedges: 0..1, window: true }, ShadowSoft { wedges: 0..1, window: true }];
        assert_eq!(soft_reach(&both, &wedges, Vec3::new(0.5, 0.0, 0.0)), 1.0);
        let shaded = [ShadowSoft { wedges: 0..0, window: true }, ShadowSoft { wedges: 0..1, window: false }];
        assert_eq!(soft_reach(&shaded, &wedges, Vec3::new(0.5, 0.0, 0.0)), 0.5);
    }

    #[test]
    fn a_beam_darkens_all_outside_its_pyramid() {
        // A beam 3 m above the floor, pointing down, fading from 10 to 20 degrees off its
        // axis: its pyramid meets the floor in a square 2 * 3 tan 20 = 2.18 m across.
        let center = Vec3::new(0.0, 3.0, 0.0);
        let mut light = Light::spot(0, center, Vec3::ONE, 100.0, Vec3::NEG_Y, 10.0, 20.0);
        light.beam = true;
        let mut c = Carver::default();
        let beam = c.add_beam(&light);
        assert_eq!(beam.planes.len(), 4);
        c.casters.push(Caster {
            bit: 1,
            is_static: false,
            source: Source::of(&light),
            range: 100.0,
            light,
            whole: Some(0),
            windows: 0..0,
            volumes: 0..0,
            shadows: false,
            beam: Some(beam),
        });
        let stride = RECORD_FLOATS + 4;
        let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
        let floor = [
            Vec3::new(-3.0, 0.0, -3.0),
            Vec3::new(-3.0, 0.0, 3.0),
            Vec3::new(3.0, 0.0, 3.0),
            Vec3::new(3.0, 0.0, -3.0),
        ];
        let n = c.carve(&records(&floor), &edges, stride, 0, &at(Vec3::Y, floor[0])).len();
        let (mut inside, mut dark) = (0.0, 0.0);
        for i in 0..n {
            let p = c.piece(i);
            let a = area(c.records(&p), stride);
            assert!((p.beamed == 1) != (p.shadowed == 1), "in the beam or dark: {p:?}");
            if p.beamed == 1 {
                inside += a;
            } else {
                dark += a;
            }
        }
        let side = 2.0 * 3.0 * 20f32.to_radians().tan();
        assert!((inside - side * side).abs() < 1e-3, "inside {inside}");
        assert!((inside + dark - 36.0).abs() < 1e-3);

        // All within the inner cone: whole, and not in the beam.
        let small = floor.map(|p| p * 0.05);
        let n = c.carve(&records(&small), &edges, stride, 0, &at(Vec3::Y, small[0])).len();
        assert_eq!(n, 1);
        let p = c.piece(0);
        assert_eq!((p.beamed, p.shadowed), (0, 0));
    }

    /// Carves the floor (y = 0, 6 m square) for `c`'s caster and returns the light
    /// reaching each vertex of every piece in its shadow, with the vertex: 0 in full shadow.
    fn floor_light(c: &mut Carver) -> Vec<(Vec3, f32)> {
        let floor = [
            Vec3::new(-3.0, 0.0, -3.0),
            Vec3::new(-3.0, 0.0, 3.0),
            Vec3::new(3.0, 0.0, 3.0),
            Vec3::new(3.0, 0.0, -3.0),
        ];
        let stride = RECORD_FLOATS + 4;
        let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
        let n = c.carve(&records(&floor), &edges, stride, 0, &at(Vec3::Y, floor[0])).len();
        let mut out = Vec::new();
        for i in 0..n {
            let p = c.piece(i);
            let mut values = Vec::new();
            let soft = c.soft_values(&p, &mut values);
            for (k, r) in c.records(&p).chunks(stride).enumerate() {
                let v = Vec3::new(r[3], r[4], r[5]);
                if p.shadowed != 0 {
                    out.push((v, 0.0));
                } else if soft != 0 {
                    out.push((v, values[k].0));
                }
            }
        }
        out
    }

    #[test]
    fn occluders_side_by_side_leave_no_light_between_them() {
        // Two squares meeting along x = 0, 1 m below a light of radius 0.2, 3 m above the
        // floor: across their seam's soft edges (|x| < 0.4 on the floor) what one leaves
        // uncovered the other covers (smoothstep(t) + smoothstep(1 - t) = 1), so none gets
        // past.
        let center = Vec3::new(0.0, 3.0, 0.0);
        let mut light = Light::point(0, center, Vec3::ONE, 100.0);
        light.radius = 0.2;
        let mut c = Carver::default();
        for x in [-1.0f32, 0.0] {
            c.points.clear();
            c.faces.clear();
            c.points.extend_from_slice(&[
                Vec3::new(x, 2.0, -0.5),
                Vec3::new(x, 2.0, 0.5),
                Vec3::new(x + 1.0, 2.0, 0.5),
                Vec3::new(x + 1.0, 2.0, -0.5),
            ]);
            c.faces.push(0..4);
            c.add_volume(&light, 0, None);
        }
        c.casters.push(Caster {
            bit: 1,
            is_static: false,
            source: Source::Point { at: center, radius: 0.0 },
            range: 100.0,
            light: Light::point(0, center, Vec3::ONE, 100.0),
            whole: Some(0),
            windows: 0..0,
            volumes: 0..2,
            shadows: true,
            beam: None,
        });
        let values = floor_light(&mut c);
        // Around the seam's shadow, well inside both squares' shadow along z.
        let seam: Vec<f32> = values
            .iter()
            .filter(|(v, _)| v.x.abs() < 0.45 && v.z.abs() < 1.0)
            .map(|&(_, l)| l)
            .collect();
        assert!(!seam.is_empty());
        assert!(seam.iter().all(|&l| l < 1e-3), "{seam:?}");
    }

    #[test]
    fn a_window_lets_light_through_with_soft_edges() {
        // A light of radius 0.2 in sector 0, 3 m above the floor of sector 1, which it
        // lights through a 1 m square opening 1 m below it: fully in the middle of the
        // patch below, softly at its edges.
        let center = Vec3::new(0.0, 3.0, 0.0);
        let mut light = Light::point(0, center, Vec3::ONE, 100.0);
        light.radius = 0.2;
        let opening: Vec<(Vec3, Vec3)> = {
            let p = [
                Vec3::new(-0.5, 2.0, -0.5),
                Vec3::new(0.5, 2.0, -0.5),
                Vec3::new(0.5, 2.0, 0.5),
                Vec3::new(-0.5, 2.0, 0.5),
            ];
            (0..4).map(|i| (p[i], p[(i + 1) % 4])).collect()
        };
        let mut c = Carver::default();
        c.add_outline(&light, 0, None, &opening, true, Vec3::new(0.0, 2.0, 0.0), &[], true, &[], &[], &[]);
        c.windows.push((1, 0));
        c.casters.push(Caster {
            bit: 1,
            is_static: false,
            source: Source::Point { at: center, radius: 0.0 },
            range: 100.0,
            light: Light::point(0, center, Vec3::ONE, 100.0),
            whole: Some(0),
            windows: 0..1,
            volumes: 0..0,
            shadows: true,
            beam: None,
        });
        let floor = [
            Vec3::new(-3.0, 0.0, -3.0),
            Vec3::new(-3.0, 0.0, 3.0),
            Vec3::new(3.0, 0.0, 3.0),
            Vec3::new(3.0, 0.0, -3.0),
        ];
        let stride = RECORD_FLOATS + 4;
        let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
        let receiver = Receiver {
            sectors: &[1],
            entity: None,
            normal: Vec3::Y,
            point: floor[0],
            parts: Parts::All,
            beams: true,
            hard: false,
        };
        let n = c.carve(&records(&floor), &edges, stride, 0, &receiver).len();
        // The opening is 1 m below the light and the floor 3 m. Planes through an edge of it
        // (0.5 m out) tangent to the light's sphere leave the vertical at 26.57° ± 10.30°
        // (the edge seen from the light's center, and the sphere from the edge's line), so
        // they reach the floor 2 m further down at 0.5 + 2 tan 16.26° = 1.083 and
        // 0.5 + 2 tan 36.87° = 2.0 from the middle: all of the light gets through within
        // the one, some within the other.
        let (mut lit, mut soft, mut dark) = (0.0, 0.0, 0.0);
        for i in 0..n {
            let p = c.piece(i);
            let a = area(c.records(&p), stride);
            let mut values = Vec::new();
            if p.shadowed != 0 {
                dark += a;
            } else if c.soft_values(&p, &mut values) != 0 {
                soft += a;
                assert!(values.iter().all(|(v, _)| (0.0..=1.0).contains(v)));
            } else {
                lit += a;
            }
        }
        assert!((lit - 2.1667 * 2.1667).abs() < 0.01, "fully lit {lit}");
        assert!((lit + soft - 16.0).abs() < 0.01, "lit at all {}", lit + soft);
        assert!((lit + soft + dark - 36.0).abs() < 1e-2);
    }

    #[test]
    fn windows_side_by_side_let_all_the_light_through_between_them() {
        // Two openings meeting along x = 0 (a room's floor and wall openings at their
        // corner, say: each a way into the sector below), 1 m by 4 m, 1 m below a light of radius 0.2,
        // 3 m above the floor: across their shared edge's soft edges (|x| < 0.4 on the
        // floor) what one lets through and the other add up to all of it
        // (smoothstep(t) + smoothstep(1 - t) = 1), so there is no dark seam.
        let center = Vec3::new(0.0, 3.0, 0.0);
        let mut light = Light::point(0, center, Vec3::ONE, 100.0);
        light.radius = 0.2;
        let mut c = Carver::default();
        for (k, x) in [-1.0f32, 0.0].into_iter().enumerate() {
            let p = [
                Vec3::new(x, 2.0, -2.0),
                Vec3::new(x + 1.0, 2.0, -2.0),
                Vec3::new(x + 1.0, 2.0, 2.0),
                Vec3::new(x, 2.0, 2.0),
            ];
            let opening: Vec<(Vec3, Vec3)> = (0..4).map(|i| (p[i], p[(i + 1) % 4])).collect();
            c.add_outline(&light, 0, None, &opening, true, Vec3::new(x + 0.5, 2.0, 0.0), &[], true, &[], &[], &[]);
            c.windows.push((1, k as u32));
        }
        c.casters.push(Caster {
            bit: 1,
            is_static: false,
            source: Source::Point { at: center, radius: 0.0 },
            range: 100.0,
            light: Light::point(0, center, Vec3::ONE, 100.0),
            whole: Some(0),
            windows: 0..2,
            volumes: 0..0,
            shadows: true,
            beam: None,
        });
        // A strip of floor across the seam, all of it well within the openings' light
        // along z (which reaches 6 m out).
        let floor = [
            Vec3::new(-3.0, 0.0, -1.0),
            Vec3::new(-3.0, 0.0, 1.0),
            Vec3::new(3.0, 0.0, 1.0),
            Vec3::new(3.0, 0.0, -1.0),
        ];
        let stride = RECORD_FLOATS + 4;
        let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
        let receiver = Receiver {
            sectors: &[1],
            entity: None,
            normal: Vec3::Y,
            point: floor[0],
            parts: Parts::All,
            beams: true,
            hard: false,
        };
        let n = c.carve(&records(&floor), &edges, stride, 0, &receiver).len();
        // Every piece over the seam (its middle within the soft edges) gets all of it at
        // every corner: none is dark between them.
        let mut seen = 0;
        for i in 0..n {
            let p = c.piece(i);
            let corners: Vec<Vec3> = c.records(&p).chunks(stride).map(|r| Vec3::new(r[3], r[4], r[5])).collect();
            let middle = corners.iter().sum::<Vec3>() / corners.len() as f32;
            if middle.x.abs() >= 0.4 {
                continue;
            }
            seen += 1;
            assert_eq!(p.shadowed, 0, "the piece at {middle} is in shadow");
            let mut values = Vec::new();
            if c.soft_values(&p, &mut values) != 0 {
                for (v, (along_in, along_out)) in corners.iter().zip(values) {
                    assert!(along_in > 0.999 && along_out > 0.999, "{v} (of the piece at {middle}): {along_in}, {along_out}");
                }
            }
        }
        assert!(seen > 0);
    }

    #[test]
    fn a_windows_corners_a_hair_apart_make_no_plane_of_their_own() {
        // A window's outline as clipping can leave it (cheese_1, round a sidewalk's corner):
        // a wall opening's top corner twice, a millionth of a meter apart, off a little in x
        // and z by rounding. The plane through the light and that edge would point any way
        // at all and cut a wedge out of the windows beyond.
        let light = Light::point(0, Vec3::new(2.0, 1.76, 6.78), Vec3::ONE, 100.0);
        let mut c = Carver {
            points: vec![
                Vec3::new(16.26, 13.5, 5.0),
                Vec3::new(5.0, 13.5, 5.0),
                Vec3::new(5.0000005, 13.499999, 4.9999995),
                Vec3::new(5.0, 0.0, 5.0),
                Vec3::new(16.26, 0.0, 5.0),
            ],
            ..Carver::default()
        };
        drop_near_duplicates(&mut c.points);
        assert_eq!(c.points.len(), 4);
        let (planes, _) = c.add_window(&light, 0, &[], &[]);
        // Every plane goes through the light and a whole edge of the outline.
        let edges: Vec<(Vec3, Vec3)> = (0..4).map(|i| (c.points[i], c.points[(i + 1) % 4])).collect();
        for k in planes {
            let h = c.planes[k as usize];
            assert!(h.distance(light.position).abs() < 1e-4);
            assert!(edges.iter().any(|&(a, b)| h.distance(a).abs() < 1e-4 && h.distance(b).abs() < 1e-4));
        }
        // And the outline's ends meeting the start go too.
        let mut ring = vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::new(0.00001, 0.0, 0.0)];
        drop_near_duplicates(&mut ring);
        assert_eq!(ring.len(), 3);
    }

    #[test]
    fn a_windows_edge_joined_to_another_opening_is_hard() {
        // A light of radius 0.2 just inside a wall opening's plane (z = 0.01 behind it),
        // 1 m above a floor opening that meets the wall opening along x at z = 0, y = 0.
        // Soft, the floor opening's edge there would take away the half of the light past
        // the wall's plane (all along the floor below, near the edge); joined, it is hard:
        // what is below it gets all of the light.
        let center = Vec3::new(0.0, 1.0, -0.01);
        let mut light = Light::point(0, center, Vec3::ONE, 100.0);
        light.radius = 0.2;
        let p = [
            Vec3::new(-2.0, 0.0, -2.0),
            Vec3::new(2.0, 0.0, -2.0),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(-2.0, 0.0, 0.0),
        ];
        let opening: Vec<(Vec3, Vec3)> = (0..4).map(|i| (p[i], p[(i + 1) % 4])).collect();
        let lit_near_the_edge = |joined: &[(Vec3, Vec3)]| {
            let mut c = Carver::default();
            c.add_outline(&light, 0, None, &opening, true, Vec3::new(0.0, 0.0, -1.0), &[], true, &[], joined, &[]);
            c.windows.push((1, 0));
            c.casters.push(Caster {
                bit: 1,
                is_static: false,
                source: Source::Point { at: center, radius: 0.0 },
                range: 100.0,
                light: Light::point(0, center, Vec3::ONE, 100.0),
                whole: Some(0),
                windows: 0..1,
                volumes: 0..0,
                shadows: true,
                beam: None,
            });
            // The floor below (0.25 m down), between x = -0.5 and 0.5, from the edge back.
            let floor = [
                Vec3::new(-0.5, -0.25, -0.3),
                Vec3::new(-0.5, -0.25, 0.0),
                Vec3::new(0.5, -0.25, 0.0),
                Vec3::new(0.5, -0.25, -0.3),
            ];
            let stride = RECORD_FLOATS + 4;
            let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
            let receiver = Receiver {
                sectors: &[1],
                entity: None,
                normal: Vec3::Y,
                point: floor[0],
                parts: Parts::All,
                beams: true,
                hard: false,
            };
            let n = c.carve(&records(&floor), &edges, stride, 0, &receiver).len();
            // The least light at any corner.
            let mut least: f32 = 1.0;
            for i in 0..n {
                let piece = c.piece(i);
                let mut values = Vec::new();
                if piece.shadowed != 0 {
                    least = 0.0;
                } else if c.soft_values(&piece, &mut values) != 0 {
                    least = values.iter().fold(least, |m, v| m.min(v.0).min(v.1));
                }
            }
            least
        };
        assert!(lit_near_the_edge(&[]) < 0.75, "soft, the far half is taken away");
        assert!(lit_near_the_edge(&[(p[2], p[3])]) > 0.999);
    }

    #[test]
    fn the_sun_casts_parallel_shadows_softened_by_its_angle() {
        // Sunlight straight down, 2 degrees across, over a 1 m square 2 m above the floor:
        // its shadow is the square itself, its soft edge 2 m * tan 1 degree = 3.5 cm wide
        // either side of the square's edges, wherever the square is.
        let sun = Light::directional(Vec3::NEG_Y, Vec3::ONE, 2.0);
        let square = [
            Vec3::new(1.0, 2.0, -0.5),
            Vec3::new(1.0, 2.0, 0.5),
            Vec3::new(2.0, 2.0, 0.5),
            Vec3::new(2.0, 2.0, -0.5),
        ];
        let mut c = Carver::default();
        c.points.extend_from_slice(&square);
        c.faces.push(0..4);
        c.add_volume(&sun, 0, None);
        c.casters.push(Caster {
            bit: 1,
            is_static: false,
            source: Source::of(&sun),
            range: sun.range,
            light: sun,
            whole: None,
            windows: 0..0,
            volumes: 0..1,
            shadows: true,
            beam: None,
        });
        assert_eq!(c.wedges.len(), 4);
        let floor = [
            Vec3::new(-3.0, 0.0, -3.0),
            Vec3::new(-3.0, 0.0, 3.0),
            Vec3::new(3.0, 0.0, 3.0),
            Vec3::new(3.0, 0.0, -3.0),
        ];
        let stride = RECORD_FLOATS + 4;
        let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
        // A directional light reaches only what it shines in to: a sky window over the floor.
        // (Wider than the floor, so its own soft edges miss it.)
        let sky = [
            Vec3::new(-4.0, 4.0, -4.0),
            Vec3::new(4.0, 4.0, -4.0),
            Vec3::new(4.0, 4.0, 4.0),
            Vec3::new(-4.0, 4.0, 4.0),
        ];
        c.points.clear();
        c.points.extend_from_slice(&sky);
        let (_, v) = c.add_window(&sun, 0, &[], &[]);
        c.windows.push((0, v));
        c.casters[0].windows = 0..1;
        let n = c.carve(&records(&floor), &edges, stride, 0, &at(Vec3::Y, floor[0])).len();
        let (mut lit, mut soft, mut dark) = (0.0, 0.0, 0.0);
        for i in 0..n {
            let p = c.piece(i);
            let a = area(c.records(&p), stride);
            let mut values = Vec::new();
            if p.shadowed != 0 {
                dark += a;
            } else if c.soft_values(&p, &mut values) != 0 {
                soft += a;
            } else {
                lit += a;
            }
        }
        let e = 2.0 * 1f32.to_radians().tan();
        assert!((dark - (1.0 - 2.0 * e).powi(2)).abs() < 1e-3, "core {dark}");
        assert!((dark + soft - (1.0 + 2.0 * e).powi(2)).abs() < 1e-3, "shadow {}", dark + soft);
        assert!((lit + soft + dark - 36.0).abs() < 1e-2);
    }

    #[test]
    fn a_cached_shadow_is_the_carved_one() {
        // A static light of radius 0.2 over a floor, a static square occluder between: the
        // cached pieces cover what carving covers, fully and softly, with the same light
        // at their corners.
        let center = Vec3::new(0.0, 3.0, 0.0);
        let mut light = Light::point(0, center, Vec3::ONE, 100.0);
        light.radius = 0.2;
        light.is_static = true;
        let square = [
            Vec3::new(-0.5, 1.0, -0.5),
            Vec3::new(-0.5, 1.0, 0.5),
            Vec3::new(0.5, 1.0, 0.5),
            Vec3::new(0.5, 1.0, -0.5),
        ];
        let mut c = Carver::default();
        c.points.extend_from_slice(&square);
        c.faces.push(0..4);
        c.add_volume(&light, 0, None);
        c.casters.push(Caster {
            bit: 1,
            is_static: true,
            source: Source::of(&light),
            range: 100.0,
            light,
            whole: Some(0),
            windows: 0..0,
            volumes: 0..1,
            shadows: true,
            beam: None,
        });
        let floor = [
            Vec3::new(-3.0, 0.0, -3.0),
            Vec3::new(-3.0, 0.0, 3.0),
            Vec3::new(3.0, 0.0, 3.0),
            Vec3::new(3.0, 0.0, -3.0),
        ];
        let receiver = at(Vec3::Y, floor[0]);
        assert_eq!(c.cache(&mut Pieces::default(), (0, 7, 0), &floor, &receiver), 1);
        // Carved directly.
        let stride = RECORD_FLOATS + 4;
        let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
        let n = c.carve(&records(&floor), &edges, stride, 0, &receiver).len();
        let (mut dark, mut soft) = (0.0, 0.0);
        for i in 0..n {
            let p = c.piece(i);
            let mut values = Vec::new();
            if p.shadowed != 0 {
                dark += area(c.records(&p), stride);
            } else if c.soft_values(&p, &mut values) != 0 {
                soft += area(c.records(&p), stride);
            }
        }
        // Cached.
        let cached = c.cached(0, (0, 7, 0)).unwrap();
        assert!(!cached.full);
        let (mut cached_dark, mut cached_soft) = (0.0, 0.0);
        for (range, soft_edges) in &cached.pieces {
            let v = &cached.vertices[range.start as usize..range.end as usize];
            let a = (1..v.len() - 1)
                .map(|i| (v[i].world - v[0].world).cross(v[i + 1].world - v[0].world))
                .sum::<Vec3>()
                .length()
                / 2.0;
            if soft_edges.is_empty() {
                cached_dark += a;
            } else {
                cached_soft += a;
                let (mut softs, mut wedges) = (Vec::new(), Vec::new());
                cached.softs(soft_edges, &mut softs, &mut wedges);
                for x in v {
                    let light = crate::frame::soft_reach(&softs, &wedges, x.world);
                    assert!((0.0..=1.0).contains(&light));
                }
            }
        }
        assert!((dark - cached_dark).abs() < 1e-3, "{dark} {cached_dark}");
        assert!((soft - cached_soft).abs() < 1e-3, "{soft} {cached_soft}");
        // Once cached, it isn't carved again: a changed light drops it.
        assert_eq!(c.cache.len(), 1);
    }

    #[test]
    fn a_window_hard_along_part_of_a_line_and_soft_along_the_rest_is_two() {
        // An opening 2 m square (z = 0), its left side two edges on the line x = 0: from
        // y = 2 to 1 joined to another opening (hard: open air over a building), from 1 to
        // 0 a wall's corner (soft). One window, inside every edge's plane, took the hard
        // edge's plane all along the line: the corner's shadow came out hard (cheese_1's
        // sidewalk). Cut across the line at y = 1, each window is one or the other.
        let p = |x: f32, y: f32| Vec3::new(x, y, 0.0);
        let outline = [p(0.0, 0.0), p(2.0, 0.0), p(2.0, 2.0), p(0.0, 2.0), p(0.0, 1.0)];
        let mut joined = vec![(p(0.0, 2.0), p(0.0, 1.0))];
        let parts = split_mixed(&outline, &mut joined);
        assert_eq!(parts.len(), 2, "{parts:?}");
        // The cut is joined: hard on both sides.
        let cut = (p(0.0, 1.0), p(2.0, 1.0));
        assert!(joined.iter().any(|&(a, b)| along(a, b, cut) && along(cut.0, cut.1, (a, b))), "{joined:?}");
        for part in &parts {
            let n = part.len();
            let left: Vec<bool> = (0..n)
                .filter(|&i| part[i].x == 0.0 && part[(i + 1) % n].x == 0.0)
                .map(|i| joined.iter().any(|&line| along(part[i], part[(i + 1) % n], line)))
                .collect();
            assert_eq!(left.len(), 1, "{part:?}");
        }
        // Along a joined edge only within it: the corner's edge is on its line, not along it.
        assert!(!along(p(0.0, 1.0), p(0.0, 0.0), (p(0.0, 2.0), p(0.0, 1.0))));
        assert!(along(p(0.0, 1.5), p(0.0, 1.2), (p(0.0, 2.0), p(0.0, 1.0))));
    }

    #[test]
    fn a_turned_occluder_casts_from_a_light_near_it_but_not_from_one_inside_it() {
        // two_rooms' crate_a3, a 1 m crate turned 30° about y at (2.5, 0, 5): the sphere
        // round its world box is about 1.09 m across from its center. A light 1 m from the
        // center along x is in it, but 0.37 m outside the crate; dropped as inside, its
        // shadow went (cheese_1's crate and the flashlight).
        let mut assets = Assets::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
        let level = assets.load_level("two_rooms.mmp").unwrap();
        let world = World::new(level, &assets);
        let index = world.entities.iter().position(|e| (e.position - Vec3::new(2.5, 0.0, 5.0)).length() < 1e-3).unwrap();
        let volumes = |at: Vec3| {
            let mut light = Light::point(0, at, Vec3::ONE, 10.0);
            light.shadow = Some(0);
            let mut c = Carver::default();
            c.prepare(&world, &assets, &[light], (true, 1.0));
            c.volumes.iter().filter(|v| v.owner == Some(index as u32)).count()
        };
        assert!(volumes(Vec3::new(3.5, 0.5, 5.0)) > 0);
        assert_eq!(volumes(Vec3::new(2.5, 0.5, 5.0)), 0);
    }

    #[test]
    fn a_light_reaching_through_an_openings_plane_lights_what_is_just_past_it() {
        // two_rooms: a light of radius 0.2 in room_a, 2 cm from its doorway's plane (z = 0;
        // the doorway is x from -1 to 1, y from 0 to 3), its sphere reaching 18 cm into the
        // hallway. The hallway's side wall by the doorway (x = -1) is lit straight through it
        // all along; soft, the doorway's far edges took the strip within the sphere's reach
        // (rays from the part past the plane don't cross the doorway) as full shadow.
        let mut assets = Assets::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
        let level = assets.load_level("two_rooms.mmp").unwrap();
        let world = World::new(level, &assets);
        let mut light = Light::point(0, Vec3::new(0.0, 1.5, 0.02), Vec3::ONE, 10.0);
        light.radius = 0.2;
        light.shadow = Some(0);
        let mut c = Carver::default();
        c.prepare(&world, &assets, &[light], (true, 1.0));
        let wall = [
            Vec3::new(-1.0, 0.5, 0.0),
            Vec3::new(-1.0, 0.5, -1.0),
            Vec3::new(-1.0, 2.5, -1.0),
            Vec3::new(-1.0, 2.5, 0.0),
        ];
        let stride = RECORD_FLOATS + 4;
        let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
        let receiver = Receiver {
            sectors: &[1],
            entity: None,
            normal: Vec3::X,
            point: wall[0],
            parts: Parts::All,
            beams: true,
            hard: false,
        };
        let n = c.carve(&records(&wall), &edges, stride, 0, &receiver).len();
        for i in 0..n {
            let p = c.piece(i);
            let corners: Vec<Vec3> = c.records(&p).chunks(stride).map(|r| Vec3::new(r[3], r[4], r[5])).collect();
            assert_eq!(p.shadowed, 0, "a piece in shadow: {corners:?}");
            let mut values = Vec::new();
            c.soft_values(&p, &mut values);
            assert!(values.iter().all(|v| v.0 > 0.999 && v.1 > 0.999), "{corners:?}: {values:?}");
        }
    }

    #[test]
    fn windows_meeting_where_openings_meet_are_hard_on_both_paths() {
        // Three rooms (beside two_rooms, far off): A tall on the left, B low and C above it
        // on the right. A's east wall is open to both (its lower half to B, its upper half
        // to C) and B's ceiling to C, the three openings meeting along one line (x = 104,
        // y = 2). A light in A reaches C two ways, straight through A's upper opening and
        // through B, the two windows meeting at the plane through it and that line, where
        // nothing blocks any light: C's far wall is all lit. The straight window is hard
        // there (A's openings meet); the one through B has its edge there shared with the
        // opening the light came into B by, hard too. Soft, it took a band out of the wall
        // past the plane, which the straight window, hard, didn't give back.
        use moose_assets::LevelDoc;
        let mut assets = Assets::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/levels/two_rooms.mmp");
        let mut doc = LevelDoc::parse(std::path::Path::new(path), &std::fs::read_to_string(path).unwrap()).unwrap();
        let room = |doc: &mut LevelDoc, min: Vec3, max: Vec3, name: &str| doc.add_box(min, max, name).unwrap();
        let a = room(&mut doc, Vec3::new(100.0, 0.0, 0.0), Vec3::new(104.0, 4.0, 4.0), "a");
        let b = room(&mut doc, Vec3::new(104.0, 0.0, 0.0), Vec3::new(106.0, 2.0, 4.0), "b");
        let c = room(&mut doc, Vec3::new(104.0, 2.0, 0.0), Vec3::new(106.0, 4.0, 4.0), "c");
        let wall = |doc: &LevelDoc, sector: usize, normal: Vec3| {
            doc.sector_surfaces(sector)
                .find(|&i| doc.surfaces[i].adjoin.is_none() && doc.surface_normal(i).normalize().dot(normal) > 0.99)
                .unwrap()
        };
        // A's east wall in two at y = 2: its upper half stays, its lower half follows it.
        let east = wall(&doc, a, Vec3::NEG_X);
        let lower = doc.cut_surface(east, Vec3::Y, Vec3::new(104.0, 2.0, 0.0)).unwrap();
        doc.adjoin(east).unwrap();
        doc.adjoin(lower).unwrap();
        let ceiling = wall(&doc, b, Vec3::NEG_Y);
        doc.adjoin(ceiling).unwrap();
        let level = assets.parse_level("four.mmp", &doc.to_text()).unwrap();
        let world = World::new(level, &assets);
        let mut light = Light::point(a as u32, Vec3::new(102.0, 1.5, 2.0), Vec3::ONE, 20.0);
        light.radius = 0.1;
        light.shadow = Some(0);
        let mut c_carver = Carver::default();
        c_carver.prepare(&world, &assets, &[light], (true, 1.0));
        // C's far wall (x = 106, facing -x).
        let far = [
            Vec3::new(106.0, 2.1, 0.5),
            Vec3::new(106.0, 2.1, 3.5),
            Vec3::new(106.0, 3.9, 3.5),
            Vec3::new(106.0, 3.9, 0.5),
        ];
        let stride = RECORD_FLOATS + 4;
        let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
        let sectors = [c as u32];
        let receiver = Receiver {
            sectors: &sectors,
            entity: None,
            normal: Vec3::NEG_X,
            point: far[0],
            parts: Parts::All,
            beams: true,
            hard: false,
        };
        let n = c_carver.carve(&records(&far), &edges, stride, 0, &receiver).len();
        for i in 0..n {
            let p = c_carver.piece(i);
            let corners: Vec<Vec3> =
                c_carver.records(&p).chunks(stride).map(|r| Vec3::new(r[3], r[4], r[5])).collect();
            assert_eq!(p.shadowed, 0, "a piece in shadow: {corners:?}");
            let mut values = Vec::new();
            c_carver.soft_values(&p, &mut values);
            assert!(values.iter().all(|v| v.0 > 0.999 && v.1 > 0.999), "{corners:?}: {values:?}");
        }
    }

    #[test]
    fn a_soft_edge_seen_through_another_opening_keeps_its_penumbra() {
        // Three rooms (beside two_rooms, far off): A with the light, its east wall open
        // (z from 0 to 4) into B, wider (z from -2 to 6); B's floor open into C, 25 cm
        // deep below it (a road below a sidewalk). The doorway's edge at z = 4 shadows C's
        // floor softly, its penumbra widening with the distance from that edge: about 21 cm
        // across (in z) at x = 105.5, 31 cm over a strip 10 cm wide there (the edge crosses
        // it at 45 degrees). C's window is B's floor opening clipped by the
        // doorway's window, so its edge there is where the doorway's plane meets B's floor,
        // 25 cm above C's: turned about that, the penumbra was about 5 cm wide (15 over the
        // strip), and as wide all along (cheese_1's porch entry, on the road).
        use moose_assets::LevelDoc;
        let mut assets = Assets::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/levels/two_rooms.mmp");
        let mut doc = LevelDoc::parse(std::path::Path::new(path), &std::fs::read_to_string(path).unwrap()).unwrap();
        let room = |doc: &mut LevelDoc, min: Vec3, max: Vec3, name: &str| doc.add_box(min, max, name).unwrap();
        let a = room(&mut doc, Vec3::new(100.0, 0.0, 0.0), Vec3::new(104.0, 3.0, 4.0), "a");
        let b = room(&mut doc, Vec3::new(104.0, 0.0, -2.0), Vec3::new(108.0, 3.0, 6.0), "b");
        let c = room(&mut doc, Vec3::new(104.0, -0.25, -2.0), Vec3::new(108.0, 0.0, 6.0), "c");
        let wall = |doc: &LevelDoc, sector: usize, normal: Vec3| {
            doc.sector_surfaces(sector)
                .find(|&i| doc.surfaces[i].adjoin.is_none() && doc.surface_normal(i).normalize().dot(normal) > 0.99)
                .unwrap()
        };
        // B's west wall cut to A's east wall (z from 0 to 4), and the two opened; B's
        // floor opened to C.
        let west = wall(&doc, b, Vec3::X);
        doc.cut_surface(west, Vec3::Z, Vec3::new(104.0, 0.0, 0.0)).unwrap();
        doc.cut_surface(west, Vec3::NEG_Z, Vec3::new(104.0, 0.0, 4.0)).unwrap();
        let east = wall(&doc, a, Vec3::NEG_X);
        doc.adjoin(east).unwrap();
        let floor = wall(&doc, b, Vec3::Y);
        doc.adjoin(floor).unwrap();
        let level = assets.parse_level("three.mmp", &doc.to_text()).unwrap();
        let world = World::new(level, &assets);
        let mut light = Light::point(a as u32, Vec3::new(102.0, 1.5, 2.0), Vec3::ONE, 20.0);
        light.radius = 0.1;
        light.shadow = Some(0);
        let mut carver = Carver::default();
        carver.prepare(&world, &assets, &[light], (true, 1.0));
        // A strip of C's floor across the shadow's edge (at z = 5.5 there).
        let strip = [
            Vec3::new(105.45, -0.25, 4.5),
            Vec3::new(105.45, -0.25, 5.99),
            Vec3::new(105.55, -0.25, 5.99),
            Vec3::new(105.55, -0.25, 4.5),
        ];
        let stride = RECORD_FLOATS + 4;
        let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
        let sectors = [c as u32];
        let receiver = Receiver {
            sectors: &sectors,
            entity: None,
            normal: Vec3::Y,
            point: strip[0],
            parts: Parts::All,
            beams: true,
            hard: false,
        };
        // The penumbra: the pieces partly lit, from where it starts to where it ends.
        let n = carver.carve(&records(&strip), &edges, stride, 0, &receiver).len();
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        for i in 0..n {
            let p = carver.piece(i);
            let mut values = Vec::new();
            carver.soft_values(&p, &mut values);
            if p.shadowed == 0 && values.iter().any(|v| v.0 < 0.999) && values.iter().any(|v| v.0 > 0.001) {
                for r in carver.records(&p).chunks(stride) {
                    (lo, hi) = (lo.min(r[5]), hi.max(r[5]));
                }
            }
        }
        assert!(hi - lo > 0.2 && hi - lo < 0.4, "the penumbra spans z from {lo} to {hi}");
    }

    #[test]
    fn surfaces_out_of_reach_are_not_carved() {
        // A 1 m square occluder under a light; a floor square under it is carved. The same
        // square beyond the light's range isn't, nor one outside a spot light's cone, though
        // their planes are in range and face the light.
        let square = [
            Vec3::new(-0.5, 1.0, -0.5),
            Vec3::new(-0.5, 1.0, 0.5),
            Vec3::new(0.5, 1.0, 0.5),
            Vec3::new(0.5, 1.0, -0.5),
        ];
        let floor_at = |x: f32| {
            [
                Vec3::new(x - 1.0, 0.0, -1.0),
                Vec3::new(x - 1.0, 0.0, 1.0),
                Vec3::new(x + 1.0, 0.0, 1.0),
                Vec3::new(x + 1.0, 0.0, -1.0),
            ]
        };
        let carved = |light: Light, x: f32| {
            let mut c = Carver::default();
            c.points.extend_from_slice(&square);
            c.faces.push(0..4);
            c.add_volume(&light, 0, None);
            c.casters.push(Caster {
                bit: 1,
                is_static: false,
                source: Source::of(&light),
                range: light.range,
                light,
                whole: Some(0),
                windows: 0..0,
                volumes: 0..1,
                shadows: true,
                beam: None,
            });
            let floor = floor_at(x);
            let stride = RECORD_FLOATS + 4;
            let edges: Vec<Edge> = (0..4).map(Edge::Input).collect();
            let n = c.carve(&records(&floor), &edges, stride, 0, &at(Vec3::Y, floor[0])).len();
            n > 1
        };
        let point = Light::point(0, Vec3::new(0.0, 3.0, 0.0), Vec3::ONE, 10.0);
        assert!(carved(point, 0.0));
        // 20 m off to the side: its plane is 3 m from the light, but all of it is past 10 m.
        assert!(!carved(point, 20.0));
        // A spot light pointing straight down, 20 degrees at most: the floor under it is
        // in its cone; one 5 m off to the side isn't.
        let spot = Light::spot(0, Vec3::new(0.0, 3.0, 0.0), Vec3::ONE, 10.0, Vec3::NEG_Y, 10.0, 20.0);
        assert!(carved(spot, 0.0));
        assert!(!carved(spot, 5.0));
    }
}

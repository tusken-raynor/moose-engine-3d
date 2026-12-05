use std::ops::Range;

use glam::Vec3;

use crate::geom::{Aabb, Plane, best_plane, convex_polygon_plane_within};
use crate::half::{f16_bits_to_f32, f32_to_f16_bits};

/// How an attribute's components are stored in memory. The interpolation format
/// (16.16, 8.8 or f32) is chosen by the shader, not the mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageFormat {
    U8,
    I8,
    I16,
    F16,
    F32,
}

impl StorageFormat {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "u8" => Self::U8,
            "i8" => Self::I8,
            "i16" => Self::I16,
            "f16" => Self::F16,
            "f32" => Self::F32,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::U8 => "u8",
            Self::I8 => "i8",
            Self::I16 => "i16",
            Self::F16 => "f16",
            Self::F32 => "f32",
        }
    }
}

/// Typed component storage for one attribute.
#[derive(Clone, Debug, PartialEq)]
pub enum AttribData {
    U8(Vec<u8>),
    I8(Vec<i8>),
    I16(Vec<i16>),
    /// IEEE 754 half-precision bit patterns.
    F16(Vec<u16>),
    F32(Vec<f32>),
}

impl AttribData {
    pub fn new(format: StorageFormat) -> Self {
        match format {
            StorageFormat::U8 => Self::U8(Vec::new()),
            StorageFormat::I8 => Self::I8(Vec::new()),
            StorageFormat::I16 => Self::I16(Vec::new()),
            StorageFormat::F16 => Self::F16(Vec::new()),
            StorageFormat::F32 => Self::F32(Vec::new()),
        }
    }

    pub fn format(&self) -> StorageFormat {
        match self {
            Self::U8(_) => StorageFormat::U8,
            Self::I8(_) => StorageFormat::I8,
            Self::I16(_) => StorageFormat::I16,
            Self::F16(_) => StorageFormat::F16,
            Self::F32(_) => StorageFormat::F32,
        }
    }

    /// Total number of components stored.
    pub fn len(&self) -> usize {
        match self {
            Self::U8(v) => v.len(),
            Self::I8(v) => v.len(),
            Self::I16(v) => v.len(),
            Self::F16(v) => v.len(),
            Self::F32(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Component `index` as an f32 holding its stored numeric value: a u8 of 255 reads
    /// as 255.0 (not normalized), and f16 bits are decoded.
    pub fn get_f32(&self, index: usize) -> f32 {
        match self {
            Self::U8(v) => v[index] as f32,
            Self::I8(v) => v[index] as f32,
            Self::I16(v) => v[index] as f32,
            Self::F16(v) => f16_bits_to_f32(v[index]),
            Self::F32(v) => v[index],
        }
    }

    /// Parses one component written exactly as stored and appends it.
    pub(crate) fn push_token(&mut self, token: &str) -> Result<(), String> {
        let format = self.format().name();
        let bad = || format!("'{token}' is not a valid {format} value");
        match self {
            Self::U8(v) => v.push(token.parse().map_err(|_| bad())?),
            Self::I8(v) => v.push(token.parse().map_err(|_| bad())?),
            Self::I16(v) => v.push(token.parse().map_err(|_| bad())?),
            Self::F16(v) => {
                let x: f32 = token
                    .parse()
                    .ok()
                    .filter(|x: &f32| x.abs() <= 65504.0)
                    .ok_or_else(bad)?;
                v.push(f32_to_f16_bits(x));
            }
            Self::F32(v) => v.push(
                token
                    .parse()
                    .ok()
                    .filter(|x: &f32| x.is_finite())
                    .ok_or_else(bad)?,
            ),
        }
        Ok(())
    }

    /// Appends one component given as its numeric value (as [`get_f32`](Self::get_f32)
    /// reads it): rounded, and clamped to the format's range, for integer formats.
    pub(crate) fn push_f32(&mut self, x: f32) {
        match self {
            Self::U8(v) => v.push(x.round().clamp(0.0, 255.0) as u8),
            Self::I8(v) => v.push(x.round().clamp(-128.0, 127.0) as i8),
            Self::I16(v) => v.push(x.round().clamp(-32768.0, 32767.0) as i16),
            Self::F16(v) => v.push(f32_to_f16_bits(x.clamp(-65504.0, 65504.0))),
            Self::F32(v) => v.push(x),
        }
    }

    /// Appends components `range` of `src`, which must have the same format.
    pub(crate) fn extend_from(&mut self, src: &AttribData, range: Range<usize>) {
        match (self, src) {
            (Self::U8(d), Self::U8(s)) => d.extend_from_slice(&s[range]),
            (Self::I8(d), Self::I8(s)) => d.extend_from_slice(&s[range]),
            (Self::I16(d), Self::I16(s)) => d.extend_from_slice(&s[range]),
            (Self::F16(d), Self::F16(s)) => d.extend_from_slice(&s[range]),
            (Self::F32(d), Self::F32(s)) => d.extend_from_slice(&s[range]),
            _ => unreachable!("attribute format mismatch"),
        }
    }
}

/// A named per-vertex attribute (varying). The name exists only so shaders can
/// match it; the data carries no meaning of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Attrib {
    pub name: String,
    /// Components per vertex.
    pub count: u8,
    /// `count` components for each polygon vertex, parallel to `Mesh::vertex_positions`.
    pub data: AttribData,
}

impl Attrib {
    pub fn format(&self) -> StorageFormat {
        self.data.format()
    }

    pub fn vertex_count(&self) -> usize {
        self.data.len() / self.count as usize
    }
}

/// Polygon-wide flags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PolyFlags(pub u32);

impl PolyFlags {
    /// The surface reflects its sector like a mirror (level surfaces only). It is drawn
    /// over its reflection, typically translucent with a Fresnel falloff.
    pub const REFLECTIVE: u32 = 0x1;
    /// Directional lights (the sun) enter its sector through it (level surfaces only).
    pub const SKY: u32 = 0x2;
    /// Not drawn at all, not even as sky: for a sector's faces that something always
    /// covers, such as the floor under a terrain (level surfaces only). It still bounds
    /// the sector.
    pub const HIDDEN: u32 = 0x4;
    /// Every flag the level format defines.
    pub const ALL: u32 = Self::REFLECTIVE | Self::SKY | Self::HIDDEN;
    /// A model's shadow proxy: not drawn; its model casts shadows with its proxy polygons
    /// (grouped by bone) instead of the drawn ones. Model polygons only.
    pub const PROXY: u32 = 0x100;

    pub fn proxy(self) -> bool {
        self.0 & Self::PROXY != 0
    }

    pub fn reflective(self) -> bool {
        self.0 & Self::REFLECTIVE != 0
    }

    pub fn sky(self) -> bool {
        self.0 & Self::SKY != 0
    }

    pub fn hidden(self) -> bool {
        self.0 & Self::HIDDEN != 0
    }
}

/// A planar, convex n-gon. It owns a contiguous run of the mesh's polygon vertices,
/// listed counter-clockwise as seen from the front.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Polygon {
    pub first_vertex: u32,
    pub vertex_count: u16,
    pub plane: Plane,
    pub flags: PolyFlags,
    /// What it is drawn with: an index into its owner's bindings (a level's
    /// `Level::bindings`), or [`NO_MATERIAL`].
    pub material: u32,
}

/// [`Polygon::material`] of a polygon that names no material (drawn with its vertex
/// colors).
pub const NO_MATERIAL: u32 = u32::MAX;

impl Polygon {
    /// Range of this polygon's vertices in `Mesh::vertex_positions` and every attribute.
    pub fn vertices(&self) -> Range<usize> {
        self.first_vertex as usize..self.first_vertex as usize + self.vertex_count as usize
    }
}

/// Renderable geometry: positions as authored plus polygons that own their vertices.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    pub name: String,
    /// Positions as authored, in file order. Polygons that reference the same index share
    /// that position, and each position is transformed once. Separate positions at the same
    /// coordinates are never merged; positions no polygon uses are dropped.
    pub positions: Vec<Vec3>,
    /// For each polygon vertex, an index into `positions`.
    pub vertex_positions: Vec<u32>,
    /// Per-polygon-vertex attribute values, parallel to `vertex_positions`.
    pub attribs: Vec<Attrib>,
    pub polygons: Vec<Polygon>,
    pub bounds: Aabb,
    /// For an animated model, its skeleton and animations.
    pub skin: Option<crate::skin::Skin>,
}

impl Mesh {
    pub fn attrib(&self, name: &str) -> Option<&Attrib> {
        self.attribs.iter().find(|a| a.name == name)
    }

    /// The polygon's points in order.
    pub fn polygon_points(&self, polygon: &Polygon) -> impl Iterator<Item = Vec3> + '_ {
        self.vertex_positions[polygon.vertices()]
            .iter()
            .map(|&i| self.positions[i as usize])
    }

    /// Moves its positions to `positions` (as many as it has), and its polygons' planes and
    /// its box with them: for posing an animated model. Unchecked: a polygon spanning
    /// bones may bend a little, and gets the plane that fits its corners best (Newell's).
    pub fn set_positions(&mut self, positions: &[Vec3]) {
        self.positions.copy_from_slice(positions);
        let mut points = Vec::new();
        for polygon in &mut self.polygons {
            points.clear();
            points.extend(
                self.vertex_positions[polygon.vertices()]
                    .iter()
                    .map(|&i| self.positions[i as usize]),
            );
            if let Some(plane) = best_plane(&points) {
                polygon.plane = plane;
            }
        }
        self.bounds = Aabb::from_points(self.positions.iter().copied());
    }
}

/// Builds a mesh over a fixed position list, validating each polygon.
pub(crate) struct MeshBuilder {
    mesh: Mesh,
    /// How far polygons may stray from flat and convex, in meters (see
    /// `convex_polygon_plane_within`): 0 but for levels that say otherwise.
    slack: f32,
}

impl MeshBuilder {
    pub fn new(
        name: &str,
        positions: Vec<Vec3>,
        attribs: impl IntoIterator<Item = (String, u8, StorageFormat)>,
    ) -> Self {
        let attribs = attribs
            .into_iter()
            .map(|(name, count, format)| Attrib {
                name,
                count,
                data: AttribData::new(format),
            })
            .collect();
        Self {
            mesh: Mesh {
                name: name.to_string(),
                positions,
                vertex_positions: Vec::new(),
                attribs,
                polygons: Vec::new(),
                bounds: Aabb::from_points([]),
                skin: None,
            },
            slack: 0.0,
        }
    }

    /// Lets polygons stray from flat and convex by up to `slack` meters (a level's
    /// `tolerance=`).
    pub fn with_slack(mut self, slack: f32) -> Self {
        self.slack = slack;
        self
    }

    pub fn polygon_count(&self) -> u32 {
        self.mesh.polygons.len() as u32
    }

    /// Adds a polygon over the given position indices, which the caller has range-checked.
    /// The caller then appends each vertex's values to every attribute.
    pub fn push_polygon(&mut self, indices: &[u32], flags: PolyFlags) -> Result<(), String> {
        let vertex_count = u16::try_from(indices.len())
            .map_err(|_| format!("polygon has {} vertices, max is 65535", indices.len()))?;
        let points: Vec<Vec3> = indices
            .iter()
            .map(|&i| self.mesh.positions[i as usize])
            .collect();
        let plane = convex_polygon_plane_within(&points, self.slack)?;
        let first_vertex = self.mesh.vertex_positions.len() as u32;
        self.mesh.vertex_positions.extend_from_slice(indices);
        self.mesh.polygons.push(Polygon {
            first_vertex,
            vertex_count,
            plane,
            flags,
            material: NO_MATERIAL,
        });
        Ok(())
    }

    /// Sets the material of the polygon pushed last (see [`Polygon::material`]).
    pub fn set_material(&mut self, material: u32) {
        if let Some(p) = self.mesh.polygons.last_mut() {
            p.material = material;
        }
    }

    pub fn attrib_data(&mut self, index: usize) -> &mut AttribData {
        &mut self.mesh.attribs[index].data
    }

    /// Drops positions nothing uses, keeping the rest in order, and returns the mesh.
    /// `extra` index lists (such as portal outlines) also keep their positions and are
    /// remapped in place along with the polygons.
    pub fn finish(self, extra: &mut [&mut Vec<u32>]) -> Mesh {
        self.finish_remapped(extra).0
    }

    /// As [`finish`](Self::finish), also returning where each position went (`u32::MAX`
    /// for one dropped).
    pub fn finish_remapped(mut self, extra: &mut [&mut Vec<u32>]) -> (Mesh, Vec<u32>) {
        let vertices = self.mesh.vertex_positions.len();
        for a in &self.mesh.attribs {
            debug_assert_eq!(
                a.data.len(),
                vertices * a.count as usize,
                "attribute '{}' is incomplete",
                a.name
            );
        }
        const UNUSED: u32 = u32::MAX;
        let mut remap = vec![UNUSED; self.mesh.positions.len()];
        for &i in self
            .mesh
            .vertex_positions
            .iter()
            .chain(extra.iter().flat_map(|l| l.iter()))
        {
            remap[i as usize] = 0;
        }
        let mut kept = Vec::with_capacity(remap.len());
        for (i, r) in remap.iter_mut().enumerate() {
            if *r != UNUSED {
                *r = kept.len() as u32;
                kept.push(self.mesh.positions[i]);
            }
        }
        self.mesh.positions = kept;
        for i in self
            .mesh
            .vertex_positions
            .iter_mut()
            .chain(extra.iter_mut().flat_map(|l| l.iter_mut()))
        {
            *i = remap[*i as usize];
        }
        self.mesh.bounds = Aabb::from_points(self.mesh.positions.iter().copied());
        (self.mesh, remap)
    }
}

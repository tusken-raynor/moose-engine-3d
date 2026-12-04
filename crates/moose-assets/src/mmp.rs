//! Parser and validator for `.mmp` levels. See `Level Format Spec.md`.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::str::FromStr;

use glam::{EulerRot, Quat, Vec3};

use crate::error::LoadError;
use crate::geom::{Aabb, Plane, TOLERANCE, convex_polygon_plane_within};
use crate::level::{
    Body, BodyShape, DirectionalLight, EntityKind, EntitySpawn, FLASHLIGHT_ID, Level, Light, LightMask, NO_LIGHT_ID, Occluder,
    ScriptPlacement, ShadowKind, Oscillation, Portal, PortalFlags, Sector, Sky, Terrain,
};
use crate::material::{Binding, binding_of};
use crate::meta::{MetaKeys, MetaValues, take_meta};
use crate::terrain::{self, Region};
use crate::mesh::{AttribData, MeshBuilder, PolyFlags, StorageFormat};
use crate::store::Assets;
use crate::text::{Line, tokenize};

struct SectorRec {
    line: usize,
    name: String,
    first: usize,
    count: usize,
    meta: MetaValues,
    /// The lights it names in `exclude_lights=`, resolved once the lights are read.
    exclude: Vec<String>,
}

struct SurfaceRec {
    line: usize,
    sector: usize,
    adjoin: Option<usize>,
    flags: u32,
    verts: Vec<usize>,
    /// Per vertex, one row index per declared attribute. Empty for portals, but drawn
    /// ones (see `Portal::face`).
    attr_rows: Vec<Vec<usize>>,
    plane: Plane,
    /// What it is drawn with (`material=` after its vertices).
    binding: Option<Binding>,
    meta: MetaValues,
    exclude: Vec<String>,
}

struct AdjoinRec {
    line: usize,
    surface: usize,
    mirror: usize,
    flags: u32,
}

struct EntityRec {
    line: usize,
    name: String,
    kind: EntityKind,
    sector: usize,
    model: Option<String>,
    position: Vec3,
    rotation: Quat,
    scale: f32,
    is_static: bool,
    in_probes: bool,
    occluder: OccluderRec,
    shadow: ShadowKind,
    animation: Option<String>,
    meta: MetaValues,
    binding: Option<Binding>,
    exclude: Vec<String>,
    script: Option<ScriptPlacement>,
    body: Option<Body>,
}

/// The light names in an `exclude_lights=` option among `options`, if any, and the other
/// options.
fn take_exclusions<'a>(
    options: impl IntoIterator<Item = &'a String>,
) -> Result<(Vec<String>, Vec<&'a String>), String> {
    let (mut names, mut rest) = (Vec::new(), Vec::new());
    for option in options {
        match option.strip_prefix("exclude_lights=") {
            // None, over a template's.
            Some("none") => {}
            Some(list) => {
                for name in list.split(',') {
                    if name.is_empty() {
                        return Err(format!("'{option}': light names, separated by commas"));
                    }
                    names.push(name.to_string());
                }
            }
            None => rest.push(option),
        }
    }
    Ok((names, rest))
}

/// An option's key: the part before `=`, or the whole word for a flag.
pub fn option_key(option: &str) -> &str {
    option.split_once('=').map_or(option, |(key, _)| key)
}

/// An entity's options, over its template's: the template's, but those it sets itself
/// (by key) as it sets them.
pub fn merged_options(template: &[String], own: &[String]) -> Vec<String> {
    template
        .iter()
        .filter(|t| !own.iter().any(|o| option_key(o) == option_key(t)))
        .chain(own)
        .cloned()
        .collect()
}

/// Checks a script's file as levels name it (`script=FILE`, a `scripts` row): a path
/// under `assets/scripts`, in lowercase letters, digits, `_` and `/`, ending in `.ts`.
fn script_file(file: &str) -> Result<String, String> {
    let word = |part: &str| {
        !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    if file.strip_suffix(".ts").is_some_and(|stem| stem.split('/').all(word)) {
        Ok(file.to_string())
    } else {
        Err(format!(
            "'{file}' is not a script file (lowercase letters, digits, '_' and '/', ending in .ts)"
        ))
    }
}

/// Adds input `name` to a script's `inputs`, with its value as written (what it means is
/// the script's to say). A name is an identifier, and a script gets each of its inputs once.
fn add_script_input(inputs: &mut Vec<(String, String)>, name: &str, value: &str) -> Result<(), String> {
    let mut chars = name.chars();
    if !chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(format!("'{name}' is not an input name (letters, digits and '_', not starting with a digit)"));
    }
    if value.is_empty() {
        return Err(format!("input '{name}' has no value"));
    }
    if inputs.iter().any(|(n, _)| n == name) {
        return Err(format!("input '{name}' is given twice"));
    }
    inputs.push((name.to_string(), value.to_string()));
    Ok(())
}

/// An entity's occluder as written: a proxy model is loaded with the entity's.
enum OccluderRec {
    Ready(Occluder),
    Model(String),
}

/// Parses an `occluder=` option's value: `none`, `mesh`, `lod:N`, `model:FILE` or
/// `facing:SIDES:RADIUS[:X:Y:Z]`.
fn occluder_option(value: &str) -> Result<OccluderRec, String> {
    let parts: Vec<&str> = value.split(':').collect();
    let number = |s: &str| {
        s.parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("'{s}' is not a number"))
    };
    Ok(match parts.as_slice() {
        ["none"] => OccluderRec::Ready(Occluder::None),
        ["mesh"] => OccluderRec::Ready(Occluder::Mesh),
        ["lod", n] => OccluderRec::Ready(Occluder::Lod(
            n.parse().map_err(|_| format!("'{n}' is not a level of detail"))?,
        )),
        ["model", file] if !file.is_empty() => OccluderRec::Model(file.to_string()),
        ["facing", sides, radius, rest @ ..] if rest.is_empty() || rest.len() == 3 => {
            let sides: u8 = sides
                .parse()
                .ok()
                .filter(|n| (3..=64).contains(n))
                .ok_or_else(|| format!("facing polygons have 3 to 64 sides, not '{sides}'"))?;
            let radius = number(radius)?;
            if radius <= 0.0 {
                return Err("a facing polygon's radius must be positive".to_string());
            }
            let center = match rest {
                [x, y, z] => Vec3::new(number(x)?, number(y)?, number(z)?),
                _ => Vec3::ZERO,
            };
            OccluderRec::Ready(Occluder::Facing { sides, radius, center })
        }
        _ => {
            return Err(format!(
                "unknown occluder '{value}' (expected none, mesh, lod:N, model:FILE or \
                 facing:SIDES:RADIUS[:X:Y:Z])"
            ));
        }
    })
}

pub(crate) struct Cursor<'a> {
    pub(crate) path: &'a Path,
    pub(crate) lines: Vec<Line>,
    pub(crate) pos: usize,
}

impl Cursor<'_> {
    pub(crate) fn err(&self, line: usize, msg: impl Into<String>) -> LoadError {
        LoadError::new(self.path, Some(line), msg)
    }

    /// Reads a header line `keyword arg...`, returning its line number and arguments.
    /// Reads a header line `keyword` with `args` arguments, then any options (`key=value`).
    pub(crate) fn header_with_options(&mut self, keyword: &str, args: usize) -> Result<(usize, Vec<String>), LoadError> {
        let Some(line) = self.lines.get(self.pos) else {
            return Err(LoadError::new(self.path, None, format!("missing '{keyword}' section")));
        };
        if line.tokens[0] != keyword {
            return Err(self.err(line.no, format!("expected '{keyword}', found '{}'", line.tokens[0])));
        }
        let fields = line.tokens[1..].iter().take_while(|t| !t.contains('=')).count();
        if fields != args || line.tokens[1 + args..].iter().any(|t| !t.contains('=')) {
            return Err(self.err(line.no, format!("'{keyword}' takes {args} argument(s), then options")));
        }
        self.pos += 1;
        Ok((line.no, line.tokens[1..].to_vec()))
    }

    pub(crate) fn header(&mut self, keyword: &str, args: usize) -> Result<(usize, Vec<String>), LoadError> {
        let Some(line) = self.lines.get(self.pos) else {
            return Err(LoadError::new(
                self.path,
                None,
                format!("missing '{keyword}' section"),
            ));
        };
        if line.tokens[0] != keyword {
            return Err(self.err(
                line.no,
                format!("expected '{keyword}', found '{}'", line.tokens[0]),
            ));
        }
        if line.tokens.len() != args + 1 {
            return Err(self.err(line.no, format!("'{keyword}' takes {args} argument(s)")));
        }
        self.pos += 1;
        Ok((line.no, line.tokens[1..].to_vec()))
    }

    /// Reads a section header `keyword [name] count` and its rows. Each row must
    /// start with its sequential id; rows are returned without it.
    pub(crate) fn section(
        &mut self,
        keyword: &str,
        named: bool,
        fields: Option<usize>,
    ) -> Result<Section, LoadError> {
        let (line, args) = self.header(keyword, if named { 2 } else { 1 })?;
        let count_arg = args.last().unwrap();
        let count: usize = count_arg
            .parse()
            .map_err(|_| self.err(line, format!("'{count_arg}' is not a valid count")))?;
        let mut rows = Vec::with_capacity(count);
        for i in 0..count {
            let Some(row) = self.lines.get(self.pos) else {
                return Err(self.err(
                    line,
                    format!("'{keyword}' declares {count} rows, but the file ends after {i}"),
                ));
            };
            if row.tokens[0].parse::<usize>().ok() != Some(i) {
                return Err(self.err(
                    row.no,
                    format!(
                        "'{keyword}' row has id '{}', expected {i} (declared {count} rows)",
                        row.tokens[0]
                    ),
                ));
            }
            if let Some(n) = fields.filter(|&n| row.tokens.len() - 1 != n) {
                return Err(self.err(
                    row.no,
                    format!(
                        "'{keyword}' row {i} needs {n} fields, found {}",
                        row.tokens.len() - 1
                    ),
                ));
            }
            rows.push(Line {
                no: row.no,
                tokens: row.tokens[1..].to_vec(),
            });
            self.pos += 1;
        }
        Ok(Section {
            line,
            name: named.then(|| args[0].clone()),
            rows,
        })
    }

    pub(crate) fn parse<T: FromStr>(&self, row: &Line, i: usize, what: &str) -> Result<T, LoadError> {
        let token = &row.tokens[i];
        token
            .parse()
            .map_err(|_| self.err(row.no, format!("'{token}' is not a valid {what}")))
    }

    pub(crate) fn float(&self, row: &Line, i: usize) -> Result<f32, LoadError> {
        let x: f32 = self.parse(row, i, "number")?;
        if x.is_finite() {
            Ok(x)
        } else {
            Err(self.err(
                row.no,
                format!("'{}' is not a finite number", row.tokens[i]),
            ))
        }
    }

    pub(crate) fn hex(&self, row: &Line, i: usize) -> Result<u32, LoadError> {
        let token = &row.tokens[i];
        token
            .strip_prefix("0x")
            .and_then(|h| u32::from_str_radix(h, 16).ok())
            .ok_or_else(|| {
                self.err(
                    row.no,
                    format!("'{token}' is not a valid hex value (like 0x3)"),
                )
            })
    }
}

pub(crate) struct Section {
    pub(crate) line: usize,
    pub(crate) name: Option<String>,
    pub(crate) rows: Vec<Line>,
}

pub(crate) fn parse_mmp(assets: &mut Assets, path: &Path, src: &str) -> Result<Level, LoadError> {
    let lines = tokenize(src).map_err(|(l, m)| LoadError::new(path, Some(l), m))?;
    let mut c = Cursor {
        path,
        lines,
        pos: 0,
    };

    // ---- Header and name
    let (line, args) = c.header("MOOSEMAP", 1)?;
    if args[0] != "1" {
        return Err(c.err(line, format!("unsupported format version '{}'", args[0])));
    }
    // The name, then the level's own meta values.
    let mut keys = MetaKeys::default();
    let Some(name_line) = c.lines.get(c.pos).filter(|l| l.tokens[0] == "name" && l.tokens.len() >= 2) else {
        let no = c.lines.get(c.pos).map(|l| l.no);
        return Err(LoadError::new(path, no, "expected 'name' and the level's name"));
    };
    let level_name = name_line.tokens[1].clone();
    let (level_meta, rest) =
        take_meta(&mut keys, &name_line.tokens[2..]).map_err(|m| c.err(name_line.no, format!("name: {m}")))?;
    // `tolerance=METERS`: how far the level's geometry may stray from flat and convex,
    // for levels made by other tools (Jedi Knight's bend a few millimeters): a surface's
    // points off its plane, a corner turned back off the line through its neighbors, a
    // sector's vertex behind one of its surfaces. Without it, the usual relative tolerance.
    let mut tolerance = 0.0_f32;
    for option in rest {
        match option.split_once('=') {
            Some(("tolerance", v)) => {
                tolerance = v
                    .parse::<f32>()
                    .ok()
                    .filter(|t| t.is_finite() && (0.0..=0.1).contains(t))
                    .ok_or_else(|| c.err(name_line.no, format!("name: tolerance '{v}' is not a number of meters from 0 to 0.1")))?;
            }
            _ => {
                return Err(c.err(
                    name_line.no,
                    format!("name: unknown option '{option}' (meta values are $KEY=VALUE; or tolerance=METERS)"),
                ));
            }
        }
    }
    c.pos += 1;

    // ---- Vertices
    let section = c.section("vertices", false, None)?;
    let vertices = section
        .rows
        .iter()
        .map(|r| Ok(Vec3::new(c.float(r, 0)?, c.float(r, 1)?, c.float(r, 2)?)))
        .collect::<Result<Vec<_>, LoadError>>()?;
    // After its position, a vertex's meta values (for materials that read them per vertex).
    let mut vertex_meta = Vec::with_capacity(vertices.len());
    for (i, r) in section.rows.iter().enumerate() {
        let (meta, rest) = take_meta(&mut keys, &r.tokens[3..]).map_err(|m| c.err(r.no, format!("vertex {i}: {m}")))?;
        if let Some(option) = rest.first() {
            return Err(c.err(r.no, format!("vertex {i}: unknown option '{option}' (meta values are $KEY=VALUE)")));
        }
        vertex_meta.push(meta);
    }

    // ---- Attribute declarations, then one values table per attribute
    let section = c.section("attributes", false, Some(3))?;
    let mut decls: Vec<(String, u8, StorageFormat)> = Vec::new();
    for r in &section.rows {
        let name = r.tokens[0].clone();
        if decls.iter().any(|d| d.0 == name) {
            return Err(c.err(r.no, format!("attribute '{name}' is declared twice")));
        }
        let format = StorageFormat::parse(&r.tokens[1]).ok_or_else(|| {
            c.err(
                r.no,
                format!(
                    "unknown storage format '{}' (expected u8, i8, i16, f16 or f32)",
                    r.tokens[1]
                ),
            )
        })?;
        let count: u8 = c.parse(r, 2, "component count (1-255)")?;
        if count == 0 {
            return Err(c.err(r.no, "component count must be at least 1"));
        }
        decls.push((name, count, format));
    }
    let mut tables: Vec<AttribData> = Vec::new();
    for (name, count, format) in &decls {
        let section = c.section("values", true, Some(*count as usize))?;
        let found = section.name.as_deref().unwrap();
        if found != name {
            return Err(c.err(
                section.line,
                format!("expected values for attribute '{name}', found '{found}'"),
            ));
        }
        let mut data = AttribData::new(*format);
        for r in &section.rows {
            for token in &r.tokens {
                data.push_token(token)
                    .map_err(|m| c.err(r.no, format!("values {name}: {m}")))?;
            }
        }
        tables.push(data);
    }
    let table_rows = |k: usize| tables[k].len() / decls[k].1 as usize;

    // ---- Sectors
    let sector_section = c.section("sectors", false, None)?;
    let mut sectors = Vec::new();
    for (i, r) in sector_section.rows.iter().enumerate() {
        if r.tokens.len() < 3 {
            return Err(c.err(r.no, format!("sector {i} needs a name, its first surface and its surface count")));
        }
        // Then its meta values.
        let (meta, rest) = take_meta(&mut keys, &r.tokens[3..]).map_err(|m| c.err(r.no, format!("sector {i}: {m}")))?;
        let (exclude, rest) = take_exclusions(rest).map_err(|m| c.err(r.no, format!("sector {i}: {m}")))?;
        if let Some(option) = rest.first() {
            return Err(c.err(r.no, format!("sector {i}: unknown option '{option}' (meta values are $KEY=VALUE)")));
        }
        sectors.push(SectorRec {
            line: r.no,
            name: r.tokens[0].clone(),
            first: c.parse(r, 1, "surface index")?,
            count: c.parse(r, 2, "surface count")?,
            meta,
            exclude,
        });
    }

    // ---- Surfaces
    let section = c.section("surfaces", false, None)?;
    let mut surfaces = Vec::new();
    for (i, r) in section.rows.iter().enumerate() {
        if r.tokens.len() < 4 {
            return Err(c.err(
                r.no,
                format!("surface {i} needs sector, adjoin, flags and nverts"),
            ));
        }
        let sector: usize = c.parse(r, 0, "sector index")?;
        if sector >= sectors.len() {
            return Err(c.err(r.no, format!("surface {i}: sector {sector} does not exist")));
        }
        let adjoin: i64 = c.parse(r, 1, "adjoin index")?;
        let adjoin = match adjoin {
            -1 => None,
            a if a >= 0 => Some(a as usize),
            _ => {
                return Err(c.err(
                    r.no,
                    format!("surface {i}: adjoin must be -1 or an adjoin index"),
                ));
            }
        };
        let flags = c.hex(r, 2)?;
        if flags & !PolyFlags::ALL != 0 {
            return Err(c.err(
                r.no,
                format!("surface {i}: unknown surface flags 0x{flags:x}"),
            ));
        }
        if flags & (PolyFlags::REFLECTIVE | PolyFlags::SKY) == PolyFlags::REFLECTIVE | PolyFlags::SKY {
            return Err(c.err(
                r.no,
                format!("surface {i}: a surface cannot be both reflective and sky"),
            ));
        }
        if flags & PolyFlags::HIDDEN != 0 && flags != PolyFlags::HIDDEN {
            return Err(c.err(
                r.no,
                format!("surface {i}: a hidden surface takes no other flags"),
            ));
        }
        if flags != 0 && adjoin.is_some() {
            return Err(c.err(
                r.no,
                format!("surface {i}: portal surfaces take no surface flags"),
            ));
        }
        let nverts: usize = c.parse(r, 3, "vertex count")?;
        // Its vertices, then its options (KEY=VALUE).
        let listed = r.tokens[4..].iter().take_while(|t| !t.contains('=')).count();
        let refs = &r.tokens[4..4 + listed];
        if refs.len() != nverts {
            return Err(c.err(
                r.no,
                format!(
                    "surface {i} declares {nverts} vertices but lists {}",
                    refs.len()
                ),
            ));
        }
        let mut verts = Vec::with_capacity(nverts);
        let mut attr_rows = Vec::new();
        let mut verts_only = false;
        for token in refs {
            let parts = token
                .split(':')
                .map(|p| p.parse::<usize>())
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| {
                    c.err(
                        r.no,
                        format!("surface {i}: '{token}' is not a valid vertex reference"),
                    )
                })?;
            let v = parts[0];
            if v >= vertices.len() {
                return Err(c.err(r.no, format!("surface {i}: vertex {v} does not exist")));
            }
            verts.push(v);
            let rows = &parts[1..];
            // A portal lists vertex indices only, unless it is drawn: then every vertex
            // has its attribute rows, as a solid surface's do.
            if adjoin.is_some() && rows.is_empty() {
                if !attr_rows.is_empty() {
                    return Err(c.err(r.no, format!("surface {i}: a drawn portal gives every vertex its attribute rows, '{token}' has none")));
                }
                verts_only = true;
                continue;
            }
            if verts_only {
                return Err(c.err(r.no, format!("surface {i}: a drawn portal gives every vertex its attribute rows, an earlier vertex has none")));
            }
            if rows.len() != decls.len() {
                return Err(c.err(
                    r.no,
                    format!("surface {i}: '{token}' references {} attribute rows, {} attributes are declared", rows.len(), decls.len()),
                ));
            }
            for (k, &row) in rows.iter().enumerate() {
                if row >= table_rows(k) {
                    return Err(c.err(
                        r.no,
                        format!("surface {i}: {} row {row} does not exist", decls[k].0),
                    ));
                }
            }
            attr_rows.push(rows.to_vec());
        }
        let points: Vec<Vec3> = verts.iter().map(|&v| vertices[v]).collect();
        let plane =
            convex_polygon_plane_within(&points, tolerance).map_err(|m| c.err(r.no, format!("surface {i}: {m}")))?;
        let options = &r.tokens[4 + listed..];
        if adjoin.is_some() && attr_rows.is_empty() && !options.is_empty() {
            return Err(c.err(r.no, format!("surface {i}: portal surfaces take no options (but drawn ones: see the Level Format Spec)")));
        }
        let (binding, rest) = binding_of(assets.materials(), options)
            .map_err(|m| c.err(r.no, format!("surface {i}: {m}")))?;
        let (meta, rest) = take_meta(&mut keys, rest).map_err(|m| c.err(r.no, format!("surface {i}: {m}")))?;
        let (exclude, rest) = take_exclusions(rest).map_err(|m| c.err(r.no, format!("surface {i}: {m}")))?;
        if let Some(option) = rest.first() {
            return Err(c.err(r.no, format!("surface {i}: unknown option '{option}'")));
        }
        surfaces.push(SurfaceRec {
            line: r.no,
            sector,
            adjoin,
            flags,
            verts,
            attr_rows,
            plane,
            binding,
            meta,
            exclude,
        });
    }

    // ---- Adjoins
    let section = c.section("adjoins", false, Some(3))?;
    let mut adjoins = Vec::new();
    for r in &section.rows {
        adjoins.push(AdjoinRec {
            line: r.no,
            surface: c.parse(r, 0, "surface index")?,
            mirror: c.parse(r, 1, "adjoin index")?,
            flags: c.hex(r, 2)?,
        });
    }

    // ---- Templates (optional): named models with default options, which entities can
    // place by name and override option by option.
    let mut templates: Vec<(String, String, Vec<String>)> = Vec::new();
    if c.lines.get(c.pos).is_some_and(|l| l.tokens[0] == "templates") {
        let section = c.section("templates", false, None)?;
        for r in &section.rows {
            if r.tokens.len() < 2 {
                return Err(c.err(r.no, format!("template row needs a name and a model, found {} field(s)", r.tokens.len())));
            }
            let name = r.tokens[0].clone();
            if templates.iter().any(|t| t.0 == name) {
                return Err(c.err(r.no, format!("template name '{name}' is used twice")));
            }
            templates.push((name, r.tokens[1].clone(), r.tokens[2..].to_vec()));
        }
    }

    // ---- Entities
    let section = c.section("entities", false, None)?;
    let mut entities = Vec::new();
    for r in &section.rows {
        if r.tokens.len() < 11 {
            return Err(c.err(
                r.no,
                format!("entity row needs 11 fields, found {}", r.tokens.len()),
            ));
        }
        let name = r.tokens[10].clone();
        let Some(kind) = EntityKind::named(&r.tokens[0]) else {
            return Err(c.err(
                r.no,
                format!(
                    "entity '{name}': unknown kind '{}' (expected spawn, prop, actor, terrain or blocker)",
                    r.tokens[0]
                ),
            ));
        };
        let sector: usize = c.parse(r, 1, "sector index")?;
        if sector >= sectors.len() {
            return Err(c.err(
                r.no,
                format!("entity '{name}': sector {sector} does not exist"),
            ));
        }
        // A template's model and options, or a model file.
        let template = templates.iter().find(|t| t.0 == r.tokens[2]);
        let model = match template {
            Some(t) => Some(t.1.clone()),
            None => (r.tokens[2] != "-").then(|| r.tokens[2].clone()),
        };
        match (kind, &model) {
            (EntityKind::Spawn, Some(_)) => {
                return Err(c.err(
                    r.no,
                    format!("entity '{name}': spawn points take no model ('-')"),
                ));
            }
            (EntityKind::Prop | EntityKind::Actor | EntityKind::Terrain | EntityKind::Blocker, None) => {
                return Err(c.err(r.no, format!("entity '{name}': needs a model")));
            }
            _ => {}
        }
        let position = Vec3::new(c.float(r, 3)?, c.float(r, 4)?, c.float(r, 5)?);
        let (pitch, yaw, roll) = (c.float(r, 6)?, c.float(r, 7)?, c.float(r, 8)?);
        let rotation = Quat::from_euler(
            EulerRot::YXZ,
            yaw.to_radians(),
            pitch.to_radians(),
            roll.to_radians(),
        );
        let scale = c.float(r, 9)?;
        if scale <= 0.0 {
            return Err(c.err(r.no, format!("entity '{name}': scale must be positive")));
        }
        // Options after the name.
        let (mut is_static, mut occluder) = (false, OccluderRec::Ready(Occluder::Mesh));
        let mut in_probes = false;
        let (mut shadow, mut animation) = (ShadowKind::Soft, None);
        let mut exclude = Vec::new();
        let (mut script, mut inputs) = (None, Vec::new());
        let (mut mass, mut shape) = (None, None);
        let options = merged_options(template.map_or(&[][..], |t| &t.2), &r.tokens[11..]);
        // What it's drawn with (props, actors and terrains).
        let (binding, options) = binding_of(assets.materials(), &options)
            .map_err(|m| c.err(r.no, format!("entity '{name}': {m}")))?;
        let (meta, options) = take_meta(&mut keys, options).map_err(|m| c.err(r.no, format!("entity '{name}': {m}")))?;
        if binding.is_some() && !matches!(kind, EntityKind::Prop | EntityKind::Actor | EntityKind::Terrain) {
            return Err(c.err(r.no, format!("entity '{name}': {} entities take no material", kind.name())));
        }
        for option in options {
            let fail = |m: String| c.err(r.no, format!("entity '{name}': {m}"));
            if kind == EntityKind::Spawn {
                return Err(fail(format!("spawn points take no options ('{option}')")));
            }
            if !kind.is_drawn() {
                return Err(fail(format!("{} entities take no options ('{option}')", kind.name())));
            }
            match option.split_once('=') {
                None | Some(("static", "on" | "off")) if option_key(option) == "static" => {
                    is_static = option != "static=off";
                    if is_static && kind == EntityKind::Actor {
                        return Err(fail("only props can be static".to_string()));
                    }
                }
                None | Some(("probes", "on" | "off")) if option_key(option) == "probes" => {
                    in_probes = option != "probes=off";
                }
                Some(("shadow", value)) => {
                    shadow = match value {
                        "soft" => ShadowKind::Soft,
                        "blurred" => ShadowKind::Blurred,
                        "hard" => ShadowKind::Hard,
                        _ => return Err(fail(format!("unknown shadow '{value}' (expected soft, blurred or hard)"))),
                    }
                }
                Some(("occluder", value)) => occluder = occluder_option(value).map_err(fail)?,
                // `none` overrides a template's.
                Some(("anim", value)) if !value.is_empty() => animation = (value != "none").then(|| value.to_string()),
                // Its own replace its template's.
                Some(("exclude_lights", _)) => exclude = take_exclusions([option]).map_err(fail)?.0,
                // `none` drops a template's.
                Some(("script", value)) => {
                    script = if value == "none" { None } else { Some(script_file(value).map_err(fail)?) };
                }
                Some((key, value)) if key.starts_with("input:") => {
                    add_script_input(&mut inputs, &key["input:".len()..], value).map_err(fail)?;
                }
                // A body, for physics to move it (props only; `mass=none` drops a
                // template's).
                Some(("mass", value)) => {
                    mass = match value {
                        "none" => None,
                        _ => match value.parse::<f32>() {
                            Ok(kg) if kg > 0.0 && kg.is_finite() => Some(kg),
                            _ => return Err(fail(format!("mass '{value}' isn't a number of kilograms over 0"))),
                        },
                    };
                }
                Some(("shape", value)) => {
                    shape = Some(match value {
                        "hull" => BodyShape::Hull,
                        "ball" => BodyShape::Ball,
                        "box" => BodyShape::Box,
                        _ => return Err(fail(format!("unknown shape '{value}' (expected hull, ball or box)"))),
                    })
                }
                _ => return Err(fail(format!("unknown option '{option}'"))),
            }
        }
        // Inputs are a script's. With none (or its template's dropped), its template's
        // inputs go with it, but its own have nothing to go to.
        if script.is_none() {
            if let Some(input) = r.tokens[11..].iter().find(|o| o.starts_with("input:")) {
                return Err(c.err(r.no, format!("entity '{name}': {} needs a script", option_key(input))));
            }
        }
        let script = script.map(|file| ScriptPlacement { file, inputs, line: r.no });
        // A body is a prop's, that can move; its shape is the body's.
        let body = mass.map(|mass| Body { mass, shape: shape.unwrap_or_default() });
        let fail = |m: &str| c.err(r.no, format!("entity '{name}': {m}"));
        if body.is_some() && kind != EntityKind::Prop {
            return Err(fail("only props can have a mass"));
        }
        if body.is_some() && is_static {
            return Err(fail("a prop with a mass moves: it can't be static"));
        }
        if body.is_none() && shape.is_some() {
            return Err(fail("shape= needs a mass"));
        }
        entities.push(EntityRec {
            line: r.no,
            name,
            kind,
            sector,
            model,
            position,
            rotation,
            scale,
            is_static,
            in_probes,
            occluder,
            shadow,
            animation,
            binding,
            meta,
            exclude,
            script,
            body,
        });
    }

    // Optional: ambient light (1 1 1 without it: surfaces show their full color), and how
    // it differs by direction, then point lights.
    let mut ambient = Vec3::ONE;
    let mut ambient_shape = [Vec3::ONE; 6];
    if c.lines.get(c.pos).is_some_and(|l| l.tokens[0] == "ambient") {
        let (line, args) = c.header_with_options("ambient", 3)?;
        let row = Line {
            no: line,
            tokens: args,
        };
        ambient = Vec3::new(c.float(&row, 0)?, c.float(&row, 1)?, c.float(&row, 2)?);
        if ambient.min_element() < 0.0 {
            return Err(c.err(line, "ambient light cannot be negative".to_string()));
        }
        ambient_shape = ambient_shape_of(&row.tokens[3..]).map_err(|e| c.err(line, e))?;
    }
    let (mut lights, mut light_names) = (Vec::new(), Vec::new());
    if c.lines.get(c.pos).is_some_and(|l| l.tokens[0] == "lights") {
        let section = c.section("lights", false, None)?;
        for (i, r) in section.rows.iter().enumerate() {
            // A point light, or a spot light with its direction and cone; then options.
            let fields = r.tokens.iter().take_while(|t| !t.contains('=')).count();
            if fields != 8 && fields != 13 {
                return Err(c.err(
                    r.no,
                    format!(
                        "light {i} needs 8 fields (a point light) or 13 (a spot light), found {fields}"
                    ),
                ));
            }
            let sector: usize = c.parse(r, 0, "sector index")?;
            if sector >= sectors.len() {
                return Err(c.err(r.no, format!("light {i}: sector {sector} does not exist")));
            }
            let position = Vec3::new(c.float(r, 1)?, c.float(r, 2)?, c.float(r, 3)?);
            let color = Vec3::new(c.float(r, 4)?, c.float(r, 5)?, c.float(r, 6)?);
            let range = c.float(r, 7)?;
            if color.min_element() < 0.0 {
                return Err(c.err(r.no, format!("light {i}: color cannot be negative")));
            }
            if range <= 0.0 {
                return Err(c.err(r.no, format!("light {i}: range must be positive")));
            }
            let mut light = if fields == 8 {
                Light::point(sector as u32, position, color, range)
            } else {
                let direction = Vec3::new(c.float(r, 8)?, c.float(r, 9)?, c.float(r, 10)?);
                let (inner, outer) = (c.float(r, 11)?, c.float(r, 12)?);
                if direction.length() < 1e-6 {
                    return Err(c.err(r.no, format!("light {i}: direction cannot be zero")));
                }
                if !(0.0 <= inner && inner <= outer && outer <= 180.0) {
                    return Err(c.err(
                        r.no,
                        format!("light {i}: cone angles need 0 <= inner <= outer <= 180"),
                    ));
                }
                Light::spot(sector as u32, position, color, range, direction, inner, outer)
            };
            light.is_static = true;
            light.id = if i < FLASHLIGHT_ID as usize { i as u8 } else { NO_LIGHT_ID };
            let mut name = None;
            for option in &r.tokens[fields..] {
                let fail = |m: String| c.err(r.no, format!("light {i}: {m}"));
                match option.split_once('=') {
                    Some(("radius", v)) => {
                        light.radius = v
                            .parse::<f32>()
                            .ok()
                            .filter(|r| r.is_finite() && *r >= 0.0)
                            .ok_or_else(|| fail(format!("radius '{v}' must be 0 or more")))?;
                    }
                    // What materials read it by (`light:NAME`).
                    Some(("name", v)) if !v.is_empty() => {
                        if light_names.iter().any(|n: &Option<String>| n.as_deref() == Some(v)) {
                            return Err(fail(format!("another light is named '{v}'")));
                        }
                        if v == "flashlight" || v == "none" {
                            return Err(fail(format!("a light can't be named '{v}' ('flashlight' is the player's, 'none' no light)")));
                        }
                        name = Some(v.to_string());
                    }
                    Some(("shadows", "on")) => light.shadows = true,
                    Some(("shadows", "off")) => light.shadows = false,
                    Some(("oscillate", v)) => {
                        let n: Vec<f32> = v
                            .split(':')
                            .map(|x| x.parse::<f32>().ok().filter(|x| x.is_finite()))
                            .collect::<Option<_>>()
                            .filter(|n: &Vec<f32>| n.len() == 4)
                            .ok_or_else(|| fail(format!("oscillate is DX:DY:DZ:PERIOD, not '{v}'")))?;
                        if n[3] <= 0.0 {
                            return Err(fail("an oscillation's period must be positive".into()));
                        }
                        light.motion = Some(Oscillation {
                            offset: Vec3::new(n[0], n[1], n[2]),
                            period: n[3],
                        });
                        // It moves: its shadows are worked out as it goes, not kept.
                        light.is_static = false;
                    }
                    _ => return Err(fail(format!("unknown option '{option}'"))),
                }
            }
            lights.push((r.no, light));
            light_names.push(name);
        }
    }

    // Optional: directional lights, entering through sky surfaces.
    let mut directional = Vec::new();
    if c.lines.get(c.pos).is_some_and(|l| l.tokens[0] == "directional") {
        let section = c.section("directional", false, None)?;
        for (i, r) in section.rows.iter().enumerate() {
            let fields = r.tokens.iter().take_while(|t| !t.contains('=')).count();
            if fields != 7 {
                return Err(c.err(
                    r.no,
                    format!("directional light {i} needs 7 fields, found {fields}"),
                ));
            }
            let direction = Vec3::new(c.float(r, 0)?, c.float(r, 1)?, c.float(r, 2)?);
            let color = Vec3::new(c.float(r, 3)?, c.float(r, 4)?, c.float(r, 5)?);
            let angle = c.float(r, 6)?;
            if direction.length() < 1e-6 {
                return Err(c.err(r.no, format!("directional light {i}: direction cannot be zero")));
            }
            if color.min_element() < 0.0 {
                return Err(c.err(r.no, format!("directional light {i}: color cannot be negative")));
            }
            if !(0.0..=45.0).contains(&angle) {
                return Err(c.err(
                    r.no,
                    format!("directional light {i}: angle must be from 0 to 45 degrees"),
                ));
            }
            let mut shadows = true;
            let mut name = None;
            let mut sky = Sky::default();
            for option in &r.tokens[fields..] {
                // A sky option's number, checked to be within `range`.
                let number = |key: &str, range: std::ops::RangeInclusive<f32>| -> Result<Option<f32>, LoadError> {
                    let Some(v) = option.strip_prefix(key).and_then(|o| o.strip_prefix('=')) else {
                        return Ok(None);
                    };
                    match v.parse::<f32>() {
                        Ok(x) if range.contains(&x) => Ok(Some(x)),
                        _ => Err(c.err(
                            r.no,
                            format!("directional light {i}: {key} is a number from {} to {}", range.start(), range.end()),
                        )),
                    }
                };
                if let Some(v) = number("cycle", 0.0..=1e6)? {
                    sky.cycle = v;
                    continue;
                }
                if let Some(v) = number("time", 0.0..=1.0)? {
                    sky.time = v;
                    continue;
                }
                if let Some(v) = number("weather", 0.0..=1.0)? {
                    sky.weather = v;
                    continue;
                }
                if let Some(v) = number("wind_from", -360.0..=360.0)? {
                    sky.wind_from = v;
                    continue;
                }
                if let Some(v) = number("wind", 0.0..=200.0)? {
                    sky.wind = v;
                    continue;
                }
                if let Some(seed) = option.strip_prefix("clouds=") {
                    sky.clouds = Some(seed.parse().map_err(|_| {
                        c.err(r.no, format!("directional light {i}: clouds is a seed, a whole number from 0"))
                    })?);
                    continue;
                }
                match option.as_str() {
                    "shadows=on" => shadows = true,
                    "shadows=off" => shadows = false,
                    // Named like the level's other lights, in the same names.
                    o if o.starts_with("name=") && o.len() > 5 => {
                        let v = &o[5..];
                        if light_names.iter().any(|n: &Option<String>| n.as_deref() == Some(v)) {
                            return Err(c.err(r.no, format!("directional light {i}: another light is named '{v}'")));
                        }
                        if v == "flashlight" || v == "none" {
                            return Err(c.err(r.no, format!("directional light {i}: a light can't be named '{v}'")));
                        }
                        name = Some(v.to_string());
                    }
                    _ => {
                        return Err(c.err(
                            r.no,
                            format!("directional light {i}: unknown option '{option}'"),
                        ));
                    }
                }
            }
            let k = lights.len() + i;
            directional.push(DirectionalLight {
                direction: direction.normalize(),
                color,
                angle,
                shadows,
                id: if k < FLASHLIGHT_ID as usize { k as u8 } else { NO_LIGHT_ID },
                sky,
            });
            light_names.push(name);
        }
    }

    // Optional: the level's own scripts, each a file and its inputs. They are kept as
    // written: the script engine compiles them, and knows what their inputs should be.
    let mut scripts = Vec::new();
    if c.lines.get(c.pos).is_some_and(|l| l.tokens[0] == "scripts") {
        let section = c.section("scripts", false, None)?;
        for (i, r) in section.rows.iter().enumerate() {
            let fail = |m: String| c.err(r.no, format!("script {i}: {m}"));
            let Some(file) = r.tokens.first() else {
                return Err(c.err(r.no, "script row needs a file"));
            };
            let file = script_file(file).map_err(fail)?;
            let mut inputs = Vec::new();
            for input in &r.tokens[1..] {
                let (name, value) = input
                    .split_once('=')
                    .ok_or_else(|| fail(format!("'{input}' is not an input (NAME=VALUE)")))?;
                add_script_input(&mut inputs, name, value).map_err(fail)?;
            }
            scripts.push(ScriptPlacement { file, inputs, line: r.no });
        }
    }

    if let Some(extra) = c.lines.get(c.pos) {
        return Err(c.err(
            extra.no,
            format!("unexpected '{}' after the last section", extra.tokens[0]),
        ));
    }

    // Exclusions, now the lights' names are known: each a mask of their bits.
    let excluded = |names: &[String], line: usize, what: &str| -> Result<LightMask, LoadError> {
        let mut mask: LightMask = 0;
        for name in names {
            let bit = match light_names.iter().position(|n| n.as_deref() == Some(name.as_str())) {
                _ if name == "flashlight" => FLASHLIGHT_ID as usize,
                Some(k) if k < FLASHLIGHT_ID as usize => k,
                Some(_) => {
                    return Err(c.err(line, format!("{what}: only the level's first {FLASHLIGHT_ID} lights can be excluded ('{name}')")));
                }
                None => {
                    return Err(c.err(line, format!("{what}: exclude_lights: no light is named '{name}' (lights take name=)")));
                }
            };
            mask |= 1 << bit;
        }
        Ok(mask)
    };
    let sector_excluded = sectors
        .iter()
        .enumerate()
        .map(|(i, s)| excluded(&s.exclude, s.line, &format!("sector {i}")))
        .collect::<Result<Vec<_>, _>>()?;

    // ---- Validation: sector ranges
    let mut expect = 0;
    for s in &sectors {
        if s.first != expect {
            return Err(c.err(
                s.line,
                format!("sector '{}': surfaces start at {}, expected {expect} (ranges must be contiguous and in order)", s.name, s.first),
            ));
        }
        if s.count == 0 {
            return Err(c.err(s.line, format!("sector '{}' has no surfaces", s.name)));
        }
        expect += s.count;
    }
    if expect != surfaces.len() {
        return Err(c.err(
            sector_section.line,
            format!(
                "sector ranges cover {expect} surfaces, but there are {}",
                surfaces.len()
            ),
        ));
    }
    for (si, s) in sectors.iter().enumerate() {
        for (i, surf) in surfaces.iter().enumerate().skip(s.first).take(s.count) {
            if surf.sector != si {
                return Err(c.err(
                    surf.line,
                    format!(
                        "surface {i} is in sector '{}' 's range but names sector {}",
                        s.name, surf.sector
                    ),
                ));
            }
        }
    }

    // ---- Validation: each sector faces inward, is convex, and is closed
    let mut centers = Vec::with_capacity(sectors.len());
    let mut bounds = Vec::with_capacity(sectors.len());
    for s in &sectors {
        let range = s.first..s.first + s.count;
        let mut ids: Vec<usize> = range
            .clone()
            .flat_map(|i| surfaces[i].verts.iter().copied())
            .collect();
        ids.sort_unstable();
        ids.dedup();
        let points: Vec<Vec3> = ids.iter().map(|&v| vertices[v]).collect();
        let center = points.iter().copied().sum::<Vec3>() / points.len() as f32;
        let size = points
            .iter()
            .map(|p| p.distance(center))
            .fold(0.0, f32::max);
        let tol = TOLERANCE * size.max(1.0);

        for i in range.clone() {
            let surf = &surfaces[i];
            if surf.plane.distance(center) <= tol {
                return Err(c.err(
                    surf.line,
                    format!(
                        "surface {i} does not face into sector '{}' (check its winding)",
                        s.name
                    ),
                ));
            }
            if points.iter().any(|&p| surf.plane.distance(p) < -tol.max(tolerance)) {
                return Err(c.err(
                    surf.line,
                    format!(
                        "sector '{}' is not convex: a vertex lies behind surface {i}",
                        s.name
                    ),
                ));
            }
        }

        let mut edges: HashMap<(usize, usize), usize> = HashMap::new();
        for i in range.clone() {
            let v = &surfaces[i].verts;
            for k in 0..v.len() {
                let edge = (v[k], v[(k + 1) % v.len()]);
                if let Some(other) = edges.insert(edge, i) {
                    return Err(c.err(
                        surfaces[i].line,
                        format!("sector '{}': edge {}->{} is used by surfaces {other} and {i} (inconsistent winding)", s.name, edge.0, edge.1),
                    ));
                }
            }
        }
        for i in range {
            let v = &surfaces[i].verts;
            for k in 0..v.len() {
                let (a, b) = (v[k], v[(k + 1) % v.len()]);
                if !edges.contains_key(&(b, a)) {
                    return Err(c.err(
                        surfaces[i].line,
                        format!("sector '{}' is not closed: edge {a}->{b} of surface {i} has no matching edge (a hole or T-junction)", s.name),
                    ));
                }
            }
        }
        centers.push(center);
        bounds.push(Aabb::from_points(points));
    }

    // ---- Validation: adjoins
    for (ai, a) in adjoins.iter().enumerate() {
        let err = |msg: String| Err(c.err(a.line, format!("adjoin {ai}: {msg}")));
        if a.surface >= surfaces.len() {
            return err(format!("surface {} does not exist", a.surface));
        }
        if surfaces[a.surface].adjoin != Some(ai) {
            return err(format!("surface {} does not name this adjoin", a.surface));
        }
        if a.mirror >= adjoins.len() || a.mirror == ai || adjoins[a.mirror].mirror != ai {
            return err(format!(
                "mirror {} does not point back to this adjoin",
                a.mirror
            ));
        }
        if a.flags & !PortalFlags::ALL != 0 {
            return err(format!("unknown flags 0x{:x}", a.flags));
        }
        let ms = adjoins[a.mirror].surface;
        let (verts, mut reversed) = (&surfaces[a.surface].verts, surfaces[ms].verts.clone());
        reversed.reverse();
        let rotation = reversed.iter().position(|&v| v == verts[0]);
        if rotation.is_none_or(|k| {
            reversed.rotate_left(k);
            &reversed != verts
        }) {
            return err(format!(
                "surfaces {} and {ms} must list the same vertices in reverse order",
                a.surface
            ));
        }
        if surfaces[a.surface].sector == surfaces[ms].sector {
            return err("both sides are in the same sector".into());
        }
    }
    for (i, surf) in surfaces.iter().enumerate() {
        if let Some(a) = surf.adjoin
            && (a >= adjoins.len() || adjoins[a].surface != i)
        {
            return Err(c.err(
                surf.line,
                format!("surface {i}: adjoin {a} does not name this surface"),
            ));
        }
    }

    // ---- Validation: entities sit inside their sector (a terrain spans many: its origin
    // can be anywhere)
    for e in entities.iter().filter(|e| e.kind != EntityKind::Terrain) {
        let s = &sectors[e.sector];
        let tol = TOLERANCE
            * (bounds[e.sector].max - bounds[e.sector].min)
                .length()
                .max(1.0);
        if (s.first..s.first + s.count).any(|i| surfaces[i].plane.distance(e.position) < -tol) {
            return Err(c.err(
                e.line,
                format!("entity '{}': origin is outside sector '{}'", e.name, s.name),
            ));
        }
    }

    // ---- Validation: moving lights stay inside the level (both ends of their swing)
    let inside_level = |p: Vec3| {
        sectors.iter().enumerate().any(|(si, s)| {
            let tol = TOLERANCE * (bounds[si].max - bounds[si].min).length().max(1.0);
            (s.first..s.first + s.count).all(|k| surfaces[k].plane.distance(p) >= -tol)
        })
    };
    for (i, (line, light)) in lights.iter().enumerate() {
        if let Some(m) = light.motion
            && !(inside_level(light.position + m.offset) && inside_level(light.position - m.offset))
        {
            return Err(c.err(*line, format!("light {i} swings outside the level")));
        }
    }

    // ---- Validation: lights sit inside their sector
    for (i, (line, light)) in lights.iter().enumerate() {
        let sector = light.sector as usize;
        let s = &sectors[sector];
        let tol = TOLERANCE * (bounds[sector].max - bounds[sector].min).length().max(1.0);
        if (s.first..s.first + s.count).any(|k| surfaces[k].plane.distance(light.position) < -tol)
        {
            return Err(c.err(*line, format!("light {i} is outside sector '{}'", s.name)));
        }
    }

    // ---- Build: geometry mesh (solid surfaces) and portals, in sector order
    let mut portal_ids = vec![0u32; adjoins.len()];
    let mut next = 0;
    for surf in &surfaces {
        if let Some(a) = surf.adjoin {
            portal_ids[a] = next;
            next += 1;
        }
    }
    // The vertex table becomes the mesh's positions in order; unused entries are dropped at finish.
    let mut builder = MeshBuilder::new(&level_name, vertices, decls.iter().cloned()).with_slack(tolerance);
    let mut bindings: Vec<Binding> = Vec::new();
    // Per geometry polygon, its surface's meta values.
    let mut faces: Vec<MetaValues> = Vec::new();
    let mut face_excluded_lights: Vec<LightMask> = Vec::new();
    let mut sectors_out = Vec::with_capacity(sectors.len());
    let mut portals = Vec::with_capacity(adjoins.len());
    // Adds a surface's face to the geometry: its polygon, meta values, excluded lights,
    // material and attributes.
    macro_rules! push_face {
        ($surf:expr, $si:expr, $indices:expr) => {{
            let surf = $surf;
            builder
                .push_polygon($indices, PolyFlags(surf.flags))
                .map_err(|m| c.err(surf.line, m))?;
            faces.push(surf.meta.clone());
            let own = excluded(&surf.exclude, surf.line, "surface")?;
            face_excluded_lights.push(own | sector_excluded[$si]);
            if let Some(binding) = &surf.binding {
                // Surfaces with the same binding share it.
                let index = match bindings.iter().position(|b| b == binding) {
                    Some(k) => k,
                    None => {
                        bindings.push(binding.clone());
                        bindings.len() - 1
                    }
                };
                builder.set_material(index as u32);
            }
            for rows in &surf.attr_rows {
                for (k, &row) in rows.iter().enumerate() {
                    let n = decls[k].1 as usize;
                    builder
                        .attrib_data(k)
                        .extend_from(&tables[k], row * n..(row + 1) * n);
                }
            }
        }};
    }
    // Drawn portals (index in `portals`, surface, sector), whose faces go after every
    // sector's own.
    let mut drawn = Vec::new();
    for (si, s) in sectors.iter().enumerate() {
        let (first_polygon, first_portal) = (builder.polygon_count(), portals.len() as u32);
        for surf in &surfaces[s.first..s.first + s.count] {
            let indices: Vec<u32> = surf.verts.iter().map(|&v| v as u32).collect();
            match surf.adjoin {
                None => push_face!(surf, si, &indices),
                Some(a) => {
                    if !surf.attr_rows.is_empty() {
                        drawn.push((portals.len(), surf, si));
                    }
                    let mirror = &adjoins[adjoins[a].mirror];
                    portals.push(Portal {
                        sector: si as u32,
                        target: surfaces[mirror.surface].sector as u32,
                        mirror: portal_ids[adjoins[a].mirror],
                        positions: indices,
                        plane: surf.plane,
                        flags: PortalFlags(adjoins[a].flags),
                        face: None,
                    });
                }
            }
        }
        sectors_out.push(Sector {
            name: s.name.clone(),
            polygons: first_polygon..builder.polygon_count(),
            portals: first_portal..portals.len() as u32,
            bounds: bounds[si],
            center: centers[si],
            meta: s.meta.clone(),
            excluded_lights: sector_excluded[si],
        });
    }
    for (pi, surf, si) in drawn {
        let face = builder.polygon_count();
        let indices: Vec<u32> = surf.verts.iter().map(|&v| v as u32).collect();
        push_face!(surf, si, &indices);
        portals[pi].face = Some(face);
    }

    // ---- Models, then register the geometry
    let mut spawns = Vec::with_capacity(entities.len());
    let mut used_names = HashSet::new();
    for e in entities {
        if !used_names.insert(e.name.clone()) {
            return Err(c.err(e.line, format!("entity name '{}' is used twice", e.name)));
        }
        let mesh = match &e.model {
            Some(model) => Some(
                assets
                    .load_mesh(model)
                    .map_err(|err| c.err(e.line, format!("entity '{}': {err}", e.name)))?,
            ),
            None => None,
        };
        // An animation its model has, on something that moves.
        if let Some(name) = &e.animation {
            if e.is_static {
                return Err(c.err(e.line, format!("entity '{}': a static prop can't be animated", e.name)));
            }
            let skin = mesh.and_then(|m| assets.mesh(m).skin.as_ref());
            if skin.and_then(|s| s.animation(name)).is_none() {
                return Err(c.err(
                    e.line,
                    format!("entity '{}': its model has no animation '{name}'", e.name),
                ));
            }
        }
        let occluder = match e.occluder {
            OccluderRec::Ready(o) => o,
            OccluderRec::Model(file) => Occluder::Model(
                assets
                    .load_mesh(&file)
                    .map_err(|err| c.err(e.line, format!("entity '{}': occluder: {err}", e.name)))?,
            ),
        };
        let excluded_lights = excluded(&e.exclude, e.line, &format!("entity '{}'", e.name))?;
        spawns.push(EntitySpawn {
            name: e.name,
            kind: e.kind,
            sector: e.sector as u32,
            mesh,
            position: e.position,
            rotation: e.rotation,
            scale: e.scale,
            is_static: e.is_static,
            in_probes: e.in_probes,
            occluder,
            shadow: e.shadow,
            animation: e.animation,
            binding: e.binding,
            meta: e.meta,
            excluded_lights,
            script: e.script,
            body: e.body,
        });
    }
    let mut outlines: Vec<&mut Vec<u32>> = portals.iter_mut().map(|p| &mut p.positions).collect();
    let (mesh, remap) = builder.finish_remapped(&mut outlines);
    let geometry = assets.add_mesh(mesh);
    // Vertex meta by the mesh's positions (unused vertices are dropped from it).
    let mut by_position = vec![MetaValues::default(); remap.iter().filter(|&&r| r != u32::MAX).count()];
    for (row, meta) in vertex_meta.into_iter().enumerate() {
        if let Some(&r) = remap.get(row).filter(|&&r| r != u32::MAX) {
            by_position[r as usize] = meta;
        }
    }
    let vertex_meta = by_position;

    // ---- Terrains, carved by the sectors. A portal's two sides cut with the same plane
    // (the lower surface's, reversed on the other side), so the pieces on both sides share
    // their points on it exactly.
    let plane_of = |i: usize| -> Plane {
        let surf = &surfaces[i];
        match surf.adjoin.map(|a| adjoins[adjoins[a].mirror].surface) {
            Some(other) if other < i => {
                let p = surfaces[other].plane;
                Plane { normal: -p.normal, d: -p.d }
            }
            _ => surf.plane,
        }
    };
    let regions: Vec<Region> = sectors
        .iter()
        .enumerate()
        .map(|(si, s)| Region {
            planes: (s.first..s.first + s.count).map(plane_of).collect(),
            bounds: bounds[si],
        })
        .collect();
    let mut terrain = Vec::new();
    for (k, spawn) in spawns.iter().enumerate() {
        if spawn.kind != EntityKind::Terrain {
            continue;
        }
        let transform = glam::Affine3A::from_scale_rotation_translation(
            Vec3::splat(spawn.scale),
            spawn.rotation,
            spawn.position,
        );
        let model = assets.mesh(spawn.mesh.expect("terrains have models"));
        let (mesh, ranges, _) =
            terrain::carve(&format!("{} (carved)", spawn.name), model, transform, spawn.rotation, &regions);
        terrain.push(Terrain {
            spawn: k as u32,
            mesh: assets.add_mesh(mesh),
            sectors: ranges,
        });
    }

    Ok(Level {
        name: level_name,
        geometry,
        sectors: sectors_out,
        portals,
        spawns,
        terrain,
        bindings,
        ambient,
        ambient_shape,
        lights: lights.into_iter().map(|(_, l)| l).collect(),
        light_names,
        directional,
        vertex_meta,
        meta_keys: keys,
        meta: level_meta,
        faces,
        face_excluded_lights,
        scripts,
    })
}

/// The ambient light's multipliers by direction (see `Level::ambient_shape`) from the
/// `ambient` line's options: `+x=R:G:B`, and likewise `-x`, `+y`, `-y`, `+z` and `-z`; one
/// for each direction not given.
pub(crate) fn ambient_shape_of(options: &[String]) -> Result<[Vec3; 6], String> {
    const KEYS: [&str; 6] = ["+x", "-x", "+y", "-y", "+z", "-z"];
    let mut shape = [Vec3::ONE; 6];
    let mut seen = [false; 6];
    for option in options {
        let (key, value) = option.split_once('=').unwrap_or((option, ""));
        let k = KEYS
            .iter()
            .position(|&name| name == key)
            .ok_or_else(|| format!("unknown ambient option '{key}' (the directions are +x, -x, +y, -y, +z and -z)"))?;
        if std::mem::replace(&mut seen[k], true) {
            return Err(format!("ambient direction {key} is given twice"));
        }
        let n: Vec<f32> = value
            .split(':')
            .map(|x| x.parse::<f32>().ok().filter(|x| x.is_finite() && *x >= 0.0))
            .collect::<Option<_>>()
            .filter(|n: &Vec<f32>| n.len() == 3)
            .ok_or_else(|| format!("ambient {key} is R:G:B, three numbers 0 or more, not '{value}'"))?;
        shape[k] = Vec3::new(n[0], n[1], n[2]);
    }
    Ok(shape)
}

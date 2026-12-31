//! Checks the graph and data files of a saved index before `hnsw_rs` reads them (GH #1119).
//!
//! `hnsw_rs` trusts these files: on damaged ones it panics, allocates from unchecked
//! lengths, or ends the process. Nothing here allocates or indexes by a value from a file
//! that was not checked against the file size first.
//!
//! The layout is dump format 4 of `hnsw_rs` 0.3.5 (`hnswio.rs`). A version that writes
//! another format needs a change here, and so does a change of M or `ef_construction` in
//! [`VectorConfig`]: files saved with other values are rejected.

use std::any::type_name;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::config::VectorConfig;
use crate::data_ids::MAX_DATA_ID;
use crate::error::{Result, VectorError};

/// Largest squared length of a vector. The dot product in `anndists` panics on x86 above
/// 1.001; the difference leaves room for rounding.
pub(crate) const MAX_SQUARED_NORM: f64 = 1.0005;
/// Smallest squared length in a file without checksums. Embeddings are unit vectors.
const MIN_SQUARED_NORM: f64 = 0.999;
/// Largest difference between a stored link distance and the one its vectors give.
/// Rounding explains about 2.3e-5 at 384 dimensions.
const DISTANCE_TOLERANCE: f64 = 1e-4;

const MAGIC_DESCRIPTION: u32 = 0x002a_6779;
const MAGIC_LAYER: u32 = 0x000a_676f;
const MAGIC_POINT: u32 = 0x000a_678f;
const MAGIC_DATA: u32 = 0xa67f_0000;
const FULL_DUMP: u8 = 1;
/// `hnsw_rs` saves only graphs with its maximum number of layers.
const LAYERS: u8 = 16;
/// Origin ID, layer, rank and distance of one link.
const LINK_BYTES: u64 = 8 + 1 + 4 + 4;
const DATA_HEADER_BYTES: u64 = 4 + 8;
/// Magic, origin ID and length before each vector.
const VECTOR_HEADER_BYTES: u64 = 4 + 8 + 8;
const BUFFER_BYTES: usize = 64 * 1024;

/// SHA-256 of both files, as lowercase hex.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Checksums {
    pub(crate) graph: String,
    pub(crate) data: String,
}

/// What the files are compared with.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Expected<'a> {
    pub(crate) config: &'a VectorConfig,
    /// `None` when the metadata does not say.
    pub(crate) point_count: Option<usize>,
    /// Also recompute vector lengths and link distances. For files without checksums.
    pub(crate) recompute: bool,
}

/// Read both files once. `Ok` means that `hnsw_rs` can load them.
pub(crate) fn check_files(graph: &Path, data: &Path, expected: Expected) -> Result<Checksums> {
    check_files_with_points(graph, data, expected).map(|(checksums, _)| checksums)
}

/// Like [`check_files`], and also returns the number of points of each origin ID.
pub(crate) fn check_files_with_points(
    graph: &Path,
    data: &Path,
    expected: Expected,
) -> Result<(Checksums, HashMap<u64, usize>)> {
    let mut graph = Source::open(graph, "graph")?;
    let mut data = Source::open(data, "data")?;
    let points = check_headers(&mut graph, &mut data, expected)?;

    let mut contents = Contents::default();
    let mut unread = points;
    for layer in 0..LAYERS {
        graph.expect(MAGIC_LAYER, "layer marker")?;
        let count = graph.u64()?;
        if count > unread {
            return Err(graph.damaged("layer point count"));
        }
        unread -= count;
        let mut layer_points = Vec::new();
        for rank in 0..count {
            let point = contents.points;
            contents.points += 1;
            let origin = check_point(&mut graph, layer, rank, point, &mut contents.links)?;
            check_vector(&mut data, origin, expected, &mut contents.vectors)?;
            layer_points.push((origin, point));
        }
        contents.layers.push(layer_points);
    }
    if unread != 0 {
        return Err(graph.damaged("total point count"));
    }
    let entry_point = Link {
        from: 0,
        origin: graph.u64()?,
        layer: graph.u8()?,
        rank: graph.i32()?,
        distance: 0.0,
    };
    contents
        .target(&entry_point)
        .ok_or_else(|| graph.damaged("entry point"))?;
    // hnsw_rs never reaches the points of layers above the entry point.
    let top_layer = contents.layers.iter().rposition(|layer| !layer.is_empty());
    if top_layer != Some(usize::from(entry_point.layer)) {
        return Err(graph.damaged("entry point layer"));
    }
    for link in &contents.links {
        let to = contents
            .target(link)
            .ok_or_else(|| graph.damaged("link target"))?;
        if expected.recompute && !contents.distance_matches(link, to, expected.config.dimension) {
            return Err(graph.damaged("link distance"));
        }
    }
    let checksums = Checksums {
        graph: graph.finish()?,
        data: data.finish()?,
    };
    Ok((checksums, contents.points_by_id()))
}

/// Returns the number of points, which the size of the data file confirms.
fn check_headers(graph: &mut Source, data: &mut Source, expected: Expected) -> Result<u64> {
    let config = expected.config;
    let dimension = config.dimension as u64;

    graph.expect(MAGIC_DESCRIPTION, "format marker")?;
    if graph.u8()? != FULL_DUMP {
        return Err(graph.damaged("dump mode"));
    }
    // hnsw_rs stores M in one byte.
    if graph.u8()? != config.max_nb_connection as u8 {
        return Err(graph.damaged("connection count"));
    }
    // Shrinks at every reload (upstream defect), so 0 is valid.
    let level_scale = f64::from_ne_bytes(graph.bytes()?);
    if !(0.0..=1.0).contains(&level_scale) {
        return Err(graph.damaged("level scale"));
    }
    if graph.u8()? != LAYERS {
        return Err(graph.damaged("layer count"));
    }
    if graph.u64()? != config.ef_construction as u64 {
        return Err(graph.damaged("construction width"));
    }
    let points = graph.u64()?;
    if points == 0 || expected.point_count.is_some_and(|n| n as u64 != points) {
        return Err(graph.damaged("point count"));
    }
    if graph.u64()? != dimension {
        return Err(graph.damaged("dimension"));
    }
    let distance = graph.short_text()?;
    if distance.rsplit(|b| *b == b':').next() != Some(b"DistDot".as_slice()) || !distance.is_ascii()
    {
        return Err(graph.damaged("distance name"));
    }
    if graph.short_text()? != type_name::<f32>().as_bytes() {
        return Err(graph.damaged("value type"));
    }
    if graph.u8()? != LAYERS {
        return Err(graph.damaged("layer count"));
    }

    let data_bytes = dimension
        .checked_mul(4)
        .and_then(|vector| vector.checked_add(VECTOR_HEADER_BYTES))
        .and_then(|vector| vector.checked_mul(points))
        .and_then(|vectors| vectors.checked_add(DATA_HEADER_BYTES));
    if data_bytes != Some(data.unread) {
        return Err(data.damaged("size"));
    }
    data.expect(MAGIC_DATA, "format marker")?;
    if data.u64()? != dimension {
        return Err(data.damaged("dimension"));
    }
    Ok(points)
}

/// Read one point of the graph file and return its origin ID.
fn check_point(
    graph: &mut Source,
    layer: u8,
    rank: u64,
    point: usize,
    links: &mut Vec<Link>,
) -> Result<u64> {
    graph.expect(MAGIC_POINT, "point marker")?;
    let origin = graph.u64()?;
    // Two points may share an ID: older versions saved such graphs. `load` handles them.
    if origin > MAX_DATA_ID {
        return Err(graph.damaged("point ID"));
    }
    if graph.u8()? != layer || i64::from(graph.i32()?) != rank as i64 {
        return Err(graph.damaged("point position"));
    }
    for _ in 0..LAYERS {
        let count = graph.u64()?;
        if count > graph.unread / LINK_BYTES {
            return Err(graph.damaged("link count"));
        }
        for _ in 0..count {
            let link = Link {
                from: point,
                origin: graph.u64()?,
                layer: graph.u8()?,
                rank: graph.i32()?,
                distance: graph.f32()?,
            };
            if !link.distance.is_finite() || link.distance < 0.0 {
                return Err(graph.damaged("link distance"));
            }
            links.push(link);
        }
    }
    Ok(origin)
}

/// Read one vector of the data file. Keeps it only when distances are recomputed.
fn check_vector(
    data: &mut Source,
    origin: u64,
    expected: Expected,
    vectors: &mut Vec<f32>,
) -> Result<()> {
    data.expect(MAGIC_DATA, "vector marker")?;
    if data.u64()? != origin {
        return Err(data.damaged("vector ID"));
    }
    if data.u64()? != expected.config.dimension as u64 * 4 {
        return Err(data.damaged("vector length"));
    }
    let mut squared_norm = 0.0;
    for _ in 0..expected.config.dimension {
        let value = data.f32()?;
        squared_norm += f64::from(value) * f64::from(value);
        if expected.recompute {
            vectors.push(value);
        }
    }
    // The comparison is false for NaN and infinity.
    let min = if expected.recompute {
        MIN_SQUARED_NORM
    } else {
        0.0
    };
    if !(min..=MAX_SQUARED_NORM).contains(&squared_norm) {
        return Err(data.damaged("vector values"));
    }
    Ok(())
}

/// A link of the graph file. `from` counts points in file order.
#[derive(Debug)]
struct Link {
    from: usize,
    origin: u64,
    layer: u8,
    rank: i32,
    distance: f32,
}

#[derive(Debug, Default)]
struct Contents {
    points: usize,
    /// `(origin ID, point)` by layer and rank.
    layers: Vec<Vec<(u64, usize)>>,
    links: Vec<Link>,
    /// All vectors in file order; empty unless distances are recomputed.
    vectors: Vec<f32>,
}

impl Contents {
    /// Counts all layers: a point is only in its own.
    fn points_by_id(&self) -> HashMap<u64, usize> {
        let mut points_by_id = HashMap::new();
        for (origin, _) in self.layers.iter().flatten() {
            *points_by_id.entry(*origin).or_default() += 1;
        }
        points_by_id
    }

    /// The point a link refers to, if it exists under the same origin ID.
    fn target(&self, link: &Link) -> Option<usize> {
        let layer = self.layers.get(usize::from(link.layer))?;
        let (origin, point) = layer.get(usize::try_from(link.rank).ok()?)?;
        (*origin == link.origin).then_some(*point)
    }

    fn distance_matches(&self, link: &Link, to: usize, dimension: usize) -> bool {
        let vector = |point: usize| self.vectors.chunks_exact(dimension).nth(point);
        let (Some(a), Some(b)) = (vector(link.from), vector(to)) else {
            return false;
        };
        let dot: f64 = a
            .iter()
            .zip(b)
            .map(|(x, y)| f64::from(*x) * f64::from(*y))
            .sum();
        let distance = (1.0 - dot).max(0.0);
        (distance - f64::from(link.distance)).abs() <= DISTANCE_TOLERANCE
    }
}

/// Hashes everything that is read through it.
struct Hashing {
    file: File,
    sha256: Sha256,
}

impl Read for Hashing {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let read = self.file.read(buf)?;
        self.sha256.update(&buf[..read]);
        Ok(read)
    }
}

/// One of the two files, read from start to end.
struct Source {
    reader: BufReader<Hashing>,
    /// Bytes up to the end of the file.
    unread: u64,
    name: &'static str,
}

impl Source {
    fn open(path: &Path, name: &'static str) -> Result<Self> {
        let failed = |e: std::io::Error| {
            VectorError::Persistence(format!("cannot open {name} file {}: {e}", path.display()))
        };
        // Checked before opening: opening a pipe would wait for a writer.
        let metadata = std::fs::metadata(path).map_err(failed)?;
        if !metadata.is_file() {
            return Err(VectorError::Persistence(format!(
                "{name} file {} is not a regular file",
                path.display()
            )));
        }
        let hashing = Hashing {
            file: File::open(path).map_err(failed)?,
            sha256: Sha256::new(),
        };
        Ok(Source {
            reader: BufReader::with_capacity(BUFFER_BYTES, hashing),
            unread: metadata.len(),
            name,
        })
    }

    fn damaged(&self, what: &str) -> VectorError {
        VectorError::Persistence(format!(
            "damaged {} file: {what} ({} bytes before its end)",
            self.name, self.unread
        ))
    }

    fn fill(&mut self, buf: &mut [u8]) -> Result<()> {
        let Some(unread) = self.unread.checked_sub(buf.len() as u64) else {
            return Err(self.damaged("truncated"));
        };
        self.reader.read_exact(buf).map_err(|e| {
            VectorError::Persistence(format!("cannot read {} file: {e}", self.name))
        })?;
        self.unread = unread;
        Ok(())
    }

    fn bytes<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut buf = [0; N];
        self.fill(&mut buf)?;
        Ok(buf)
    }

    fn u8(&mut self) -> Result<u8> {
        self.bytes().map(u8::from_ne_bytes)
    }

    fn i32(&mut self) -> Result<i32> {
        self.bytes().map(i32::from_ne_bytes)
    }

    fn f32(&mut self) -> Result<f32> {
        self.bytes().map(f32::from_ne_bytes)
    }

    /// A `u64` or a `usize`: every supported target is 64-bit.
    fn u64(&mut self) -> Result<u64> {
        self.bytes().map(u64::from_ne_bytes)
    }

    fn expect(&mut self, magic: u32, what: &str) -> Result<()> {
        if self.bytes().map(u32::from_ne_bytes)? == magic {
            return Ok(());
        }
        Err(self.damaged(what))
    }

    /// A text with its length in front. `hnsw_rs` accepts at most 256 bytes.
    fn short_text(&mut self) -> Result<Vec<u8>> {
        let len = self.u64()?;
        if len > 256 {
            return Err(self.damaged("text length"));
        }
        let mut text = vec![0; len as usize];
        self.fill(&mut text)?;
        Ok(text)
    }

    /// The checksum, provided that the file ends here.
    fn finish(mut self) -> Result<String> {
        let mut byte = [0];
        let at_end = self.unread == 0
            && self.reader.read(&mut byte).map_err(|e| {
                VectorError::Persistence(format!("cannot read {} file: {e}", self.name))
            })? == 0;
        if !at_end {
            return Err(self.damaged("data after the end"));
        }
        let digest = self.reader.into_inner().sha256.finalize();
        Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

#[cfg(test)]
#[path = "dump_check_tests.rs"]
mod tests;

//! Damaged index files never stop the server start (GH #1119, capability N7).
//!
//! Every variant of a damage corpus over the graph and the data file goes through
//! `open_vector_index`, the function that all start paths use. The variants run in child
//! processes, because before the fix some of them ended the process or aborted it.

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;

use unimatrix_server::infra::vector_boot::open_vector_index;
use unimatrix_store::{PoolConfig, SqlxStore};
use unimatrix_vector::test_helpers::{remove_checksums, seeded_unit_vectors};
use unimatrix_vector::{VectorConfig, VectorIndex};

const TEST: &str = "test_every_damage_variant_starts_the_server";
/// Set in a child process: its number.
const WORKER: &str = "UNIMATRIX_TEST_DAMAGE_WORKER";
const WORKERS: usize = 4;

const DIMENSION: usize = 384;
const POINTS: usize = 100;
const FILES: [&str; 2] = ["unimatrix.hnsw.graph", "unimatrix.hnsw.data"];
/// Header, and the first point or vector header behind it: every byte is damaged.
const DENSE_BYTES: usize = 128;
/// Bytes between two damaged positions behind that; a prime, so that all fields are hit.
const SPARSE_STEP: [usize; 2] = [907, 2711];
/// Largest change of a vector component that the check of a file without checksums can
/// miss (decision D-006 of bugfix-1119).
const MISSED_CHANGE: f32 = 0.0041;

/// Damaged copies of `original`, each with a description.
fn corpus(original: &[u8], step: usize) -> Vec<(String, Vec<u8>)> {
    let len = original.len();
    let mut variants = Vec::new();
    let cuts = (0..20).map(|part| len * part / 20).chain(len - 20..len);
    for keep in cuts {
        variants.push((format!("truncated to {keep}"), original[..keep].to_vec()));
    }
    for extra in [1, 4, 512] {
        let mut bytes = original.to_vec();
        bytes.resize(len + extra, 0);
        variants.push((format!("{extra} bytes appended"), bytes));
    }
    for start in (0..len).step_by(len / 25) {
        let mut bytes = original.to_vec();
        bytes[start..len.min(start + 512)].fill(0);
        variants.push((format!("512 bytes zeroed at {start}"), bytes));
    }
    // From 13 bytes on, the graph file names the first point of layer 0 as entry point.
    for count in 1..=64 {
        let mut bytes = original.to_vec();
        bytes[len - count..].fill(0);
        variants.push((format!("last {count} bytes zeroed"), bytes));
    }
    for position in (0..DENSE_BYTES).chain((DENSE_BYTES..len).step_by(step)) {
        for mask in [0x01, 0x40, 0x80, 0xff] {
            let mut bytes = original.to_vec();
            bytes[position] ^= mask;
            variants.push((format!("byte {position} ^ {mask:#04x}"), bytes));
        }
    }
    variants.retain(|(_, bytes)| bytes != original);
    variants
}

async fn open_store(project: &Path) -> Arc<SqlxStore> {
    let store = SqlxStore::open(&project.join("test.db"), PoolConfig::default()).await;
    Arc::new(store.expect("open store"))
}

fn vectors() -> Vec<Vec<f32>> {
    seeded_unit_vectors(1, POINTS, DIMENSION)
}

/// Entry `i + 1` has vector `i`.
async fn write_project(project: &Path) -> Arc<SqlxStore> {
    let store = open_store(project).await;
    let index = VectorIndex::new(Arc::clone(&store), VectorConfig::default()).unwrap();
    for (id, vector) in (1..).zip(vectors()) {
        index.insert(id, &vector).await.unwrap();
    }
    index.dump(&project.join("vector")).unwrap();
    store
}

#[tokio::test]
async fn test_every_damage_variant_starts_the_server() {
    if let Ok(worker) = std::env::var(WORKER) {
        return run_worker(worker.parse().expect("number")).await;
    }
    let children: Vec<_> = (0..WORKERS)
        .map(|worker| {
            Command::new(std::env::current_exe().unwrap())
                .args([TEST, "--exact", "--nocapture", "--test-threads=1"])
                .env(WORKER, worker.to_string())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let (mut rejected, mut accepted) = (0, 0);
    for child in children {
        let output = child.wait_with_output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let last = stdout.lines().rfind(|line| line.starts_with("variant "));
        let done = stdout.lines().find_map(|line| line.strip_prefix("done "));
        assert!(
            output.status.success() && done.is_some(),
            "{} at {last:?}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        let (r, a) = done.unwrap().split_once(' ').unwrap();
        rejected += r.parse::<usize>().unwrap();
        accepted += a.parse::<usize>().unwrap();
    }
    println!("{rejected} rejected, {accepted} accepted (files without checksums)");
    assert!(rejected > 2000, "{rejected}: the corpus is too small");
}

/// Runs its share of the variants and prints `done <rejected> <accepted>`.
async fn run_worker(worker: usize) {
    let dir = tempfile::TempDir::new().unwrap();
    let store = write_project(dir.path()).await;
    let files = dir.path().join("vector");
    let vectors = vectors();
    let (mut rejected, mut accepted) = (0, 0);

    for checksums in [true, false] {
        if !checksums {
            remove_checksums(&files);
        }
        let intact = open_vector_index(&store, &files).await.unwrap();
        assert_eq!(intact.point_count(), POINTS, "the undamaged files load");
        assert_eq!(intact.reembed_pending(), !checksums);

        for (name, step) in FILES.iter().zip(SPARSE_STEP) {
            let bytes = std::fs::read(files.join(name)).unwrap();
            for (description, damaged) in corpus(&bytes, step)
                .into_iter()
                .skip(worker)
                .step_by(WORKERS)
            {
                // Tells the parent where a process ended that did not return. The line break
                // in front ends the line that the test harness started.
                println!("\nvariant {name}, checksums {checksums}: {description}");
                std::fs::write(files.join(name), damaged).unwrap();
                let index = open_vector_index(&store, &files).await.unwrap();
                assert!(index.reembed_pending(), "the first tick repairs it");
                if index.point_count() == 0 {
                    rejected += 1;
                } else {
                    assert!(!checksums, "every damage is found with checksums");
                    accepted += 1;
                    use_index(&index, &vectors, dir.path());
                }
            }
            std::fs::write(files.join(name), bytes).unwrap();
        }
    }
    println!("\ndone {rejected} {accepted}");
}

/// What a server does with an index: nothing panics, and no vector changed by more than the
/// known limit.
fn use_index(index: &VectorIndex, vectors: &[Vec<f32>], dir: &Path) {
    for (id, vector) in (1..).zip(vectors) {
        let loaded = index.get_embedding(id).expect("mapped");
        let change = loaded.iter().zip(vector).map(|(a, b)| (a - b).abs());
        assert!(change.fold(0.0, f32::max) <= MISSED_CHANGE);
    }
    for (id, vector) in (1..).zip(vectors).step_by(9) {
        let hits = index.search(vector, 3, 100).unwrap();
        assert_eq!(hits[0].entry_id, id);
        index.search_filtered(vector, 3, 100, &[1, 2, 3]).unwrap();
    }
    for (id, vector) in (1000..).zip(seeded_unit_vectors(9, 3, DIMENSION)) {
        let data_id = index.allocate_data_id();
        index.insert_hnsw_only(id, data_id, &vector).unwrap();
    }
    index.dump(&dir.join("saved")).unwrap();
}

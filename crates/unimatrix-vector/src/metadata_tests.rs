//! Tests of `metadata.rs`, declared there via `#[path]`.

use super::*;

const SUM: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn parse_with(line: &str) -> Result<Metadata> {
    Metadata::parse(&format!(
        "basename=unimatrix\npoint_count=2\ndimension=16\nnext_data_id=7\n{line}"
    ))
}

#[test]
fn test_render_round_trip() {
    let text = format!(
        "basename=unimatrix\npoint_count=2\ndimension=16\nnext_data_id=7\ngraph_revision=1\n\
         graph_sha256={SUM}\ndata_sha256={SUM}\nreembed_pending=1\n"
    );
    assert_eq!(Metadata::parse(&text).unwrap().render(), text);

    let plain = "basename=unimatrix\nnext_data_id=7\n";
    let metadata = Metadata::parse(plain).unwrap();
    assert!(metadata.checksums.is_none() && !metadata.reembed_pending);
    assert_eq!(metadata.render(), plain);
}

#[test]
fn test_checksums_are_complete_and_well_formed() {
    let both = |graph: &str, data: &str| {
        parse_with(&format!("graph_sha256={graph}\ndata_sha256={data}\n"))
    };
    assert!(both(SUM, SUM).unwrap().checksums.is_some());
    assert!(parse_with(&format!("graph_sha256={SUM}")).is_err());
    assert!(parse_with(&format!("data_sha256={SUM}")).is_err());
    for bad in ["", &SUM[1..], &SUM.to_uppercase(), &SUM.replace('0', "g")] {
        assert!(both(bad, SUM).is_err(), "{bad}");
        assert!(both(SUM, bad).is_err(), "{bad}");
    }
}

#[test]
fn test_basename_cannot_leave_the_directory() {
    let parse = |name: &str| Metadata::parse(&format!("basename={name}\nnext_data_id=0\n"));
    for name in ["unimatrix", "unimatrix-1234"] {
        assert_eq!(parse(name).unwrap().basename, name);
    }
    for name in [
        "",
        "../x",
        "../unimatrix",
        "/etc/unimatrix",
        "unimatrix/../x",
        "unimatrix-",
        "unimatrix-1/2",
        "unimatrix2",
        "other",
    ] {
        assert!(parse(name).is_err(), "{name:?}");
    }
}

#[test]
fn test_next_data_id_out_of_range_is_rejected() {
    let parse = |id: u64| Metadata::parse(&format!("basename=unimatrix\nnext_data_id={id}\n"));
    assert!(parse(MAX_NEXT_DATA_ID).is_ok());
    assert!(parse(MAX_NEXT_DATA_ID + 1).is_err());
    assert!(parse(i64::MAX as u64).is_err());
}

#[test]
fn test_next_data_id_is_read_from_damaged_metadata() {
    let dir = tempfile::TempDir::new().unwrap();
    let read = |content: &[u8]| {
        std::fs::write(dir.path().join(METADATA_FILENAME), content).unwrap();
        read_next_data_id(dir.path())
    };
    assert_eq!(
        read(b"basename=\xff\xfe\nnext_data_id=42\npoint_c"),
        Some(42)
    );
    assert_eq!(read(b"next_data_id=4x2\n"), None);
    let limit = |id: u64| read(format!("next_data_id={id}\n").as_bytes());
    assert_eq!(limit(MAX_NEXT_DATA_ID), Some(MAX_NEXT_DATA_ID));
    assert_eq!(limit(MAX_NEXT_DATA_ID + 1), None);
    assert_eq!(read(b"next_data_id=18446744073709551615\n"), None);
    assert_eq!(read(b""), None);
    assert_eq!(read_next_data_id(&dir.path().join("absent")), None);
}

/// Like `parse`: every line must be valid and the last one counts.
#[test]
fn test_saved_basename_is_checked_without_the_other_fields() {
    let damaged = "basename=unimatrix\nnext_data_id=x\nbasename = unimatrix-12\n";
    assert_eq!(saved_basename(damaged).unwrap(), "unimatrix-12");
    for bad in [
        "",
        "point_count=1\n",
        "basename=../x\n",
        "basename=/abs/unimatrix\n",
        "basename=../x\nbasename=unimatrix\n",
    ] {
        assert!(saved_basename(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn test_names_other_directory_finds_path_separators() {
    for name in ["/abs/x", "../x", "a/b", "a\\b", "unimatrix/"] {
        assert!(
            names_other_directory(&format!("next_data_id=x\n basename = {name}\n")),
            "{name}"
        );
    }
    assert!(names_other_directory("basename=../x\nbasename=unimatrix\n"));
    for text in [
        "",
        "basename\n",
        "basename=\n",
        "basename=unimatrix\n",
        "basename=unimatrix-12\n",
        "basename=\u{fffd}damaged\n",
        "next_data_id=1\n",
        "other=a/b\nbasename=unimatrix\n",
    ] {
        assert!(!names_other_directory(text), "{text:?}");
    }
}

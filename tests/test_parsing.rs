//! Integration tests for the thermo.inp parser (place at tests/test_parser.rs).
//!
//! Integration tests only see the public API, so everything is driven through
//! `input::write_thermo`, which calls the private `libgen::parse_text` and
//! therefore reaches every private helper. Fixtures are generated with
//! width-padded formatting so the fixed column offsets are always correct.
//!
//! Requires src/lib.rs to expose `pub mod parser;` and `pub mod thermo;`
//! (with `pub mod fluid;` inside it).

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};
use thermo_rs::parser::input::{read_thermo, write_thermo};
use thermo_rs::thermo::fluid::library;

// ---------------------------------------------------------------------------
// Fixture builders
// ---------------------------------------------------------------------------

const RANGE: [&str; 2] = ["200.0", "1000.0"];
const COEFF_A: [&str; 5] = ["1.0", "2.0", "3.0", "4.0", "5.0"];
const COEFF_B: [&str; 4] = ["6.0", "7.0", "8.0", "9.0"];

/// Right-align each value in a fixed-width column and concatenate.
fn fields(values: &[&str], width: usize) -> String {
    values.iter().map(|v| format!("{v:>width$}")).collect()
}

/// Species info line: interval count in cols 0..3, molecular weight in
/// cols 52..65, heat of formation in cols 65..80.
fn info_line(count: &str, mw: &str, hf: &str) -> String {
    format!("{count:<52}{mw:>13}{hf:>15}")
}

/// One temperature interval: range line plus two coefficient lines.
fn interval(range: &[&str], a: &[&str], b: &[&str]) -> Vec<String> {
    vec![fields(range, 11), fields(a, 16), fields(b, 16)]
}

fn good_interval() -> Vec<String> {
    interval(&RANGE, &COEFF_A, &COEFF_B)
}

/// A complete, valid species record. Zero intervals produces the extra
/// single line the parser expects after the info line.
fn species(name: &str, intervals: usize) -> Vec<String> {
    let mut lines = vec![
        format!("{name}  ref"),
        // Fortran 'D' exponents on purpose, to exercise the D -> E fix.
        info_line(&intervals.to_string(), "4.0026D+00", "1.5D+05"),
    ];
    if intervals == 0 {
        lines.push("    298.150".to_string());
    }
    for _ in 0..intervals {
        lines.extend(good_interval());
    }
    lines
}

fn join(lines: Vec<String>) -> String {
    lines.join("\n")
}

/// Extract the error without requiring `T: Debug`.
fn err_of<T>(r: Result<T, String>) -> String {
    match r {
        Ok(_) => panic!("expected an error, got Ok"),
        Err(e) => e,
    }
}

// ---------------------------------------------------------------------------
// File helpers
// ---------------------------------------------------------------------------

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Unique path per call: tests run in parallel and some loop.
fn scratch(tag: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir()
        .join(format!("thermo_rs_{}_{n}_{tag}", std::process::id()))
}

fn rm(p: &Path) {
    let _ = fs::remove_file(p);
}

/// Run the full text -> parse -> serialize pipeline on `text`.
fn convert(text: &str) -> Result<(), String> {
    let inp = scratch("in.inp");
    let lib = scratch("out.lib");
    fs::write(&inp, text).unwrap();
    let result = write_thermo(&inp, &lib);
    rm(&inp);
    rm(&lib);
    result
}

fn convert_ok(lines: Vec<String>) {
    if let Err(e) = convert(&join(lines)) {
        panic!("expected success, got error: {e}");
    }
}

// ---------------------------------------------------------------------------
// Parsing: success paths
// ---------------------------------------------------------------------------

#[test]
fn parses_single_species_with_two_intervals() {
    convert_ok(species("He", 2));
}

#[test]
fn parses_multiple_species_and_tracks_consumed_lines() {
    // Mixed interval counts (2, 0, 1) plus blank / whitespace-only separators.
    // A wrong `consumed` would misalign the next header and error out.
    let mut lines: Vec<String> = vec![String::new(), "   ".into()];
    lines.extend(species("He", 2));
    lines.push(String::new());
    lines.extend(species("Ar", 0));
    lines.push("  ".into());
    lines.extend(species("H2O", 1));
    lines.push(String::new());
    convert_ok(lines);
}

#[test]
fn comment_and_end_lines_are_ignored() {
    // If the filter failed, "END PRODUCTS" would be parsed as a species
    // header and the next line misread as its info line.
    let mut lines: Vec<String> = vec![
        "! top comment".into(),
        "   ! indented comment".into(),
        "END PRODUCTS".into(),
    ];
    lines.extend(species("He", 1));
    lines.push("END REACTANTS".into());
    convert_ok(lines);
}

#[test]
fn thermo_banner_and_temperature_line_are_dropped() {
    // Case-insensitive, whitespace-tolerant; the following line (global
    // temperature ranges) must be dropped with it.
    let mut lines: Vec<String> = vec![
        "  ThErMo  ".into(),
        "   200.000  1000.000  6000.000 20000.000   9/09/04".into(),
    ];
    lines.extend(species("He", 1));
    convert_ok(lines);
}

#[test]
fn header_without_reference_is_accepted() {
    let mut lines = species("He", 1);
    lines[0] = "He".to_string();
    convert_ok(lines);
}

#[test]
fn heat_of_formation_defaults_to_zero_when_absent_or_blank() {
    // Line ends at column 65: start >= end branch in parse_f64_field.
    let mut short = species("He", 1);
    short[1] = format!("{:<52}{:>13}", "1", "4.0D+00");
    convert_ok(short);

    // Full-width line with blank field: parse error swallowed by unwrap_or.
    let mut blank = species("He", 1);
    blank[1] = info_line("1", "4.0D+00", "");
    convert_ok(blank);
}

#[test]
fn interval_count_falls_back_to_first_token() {
    // Columns 0..3 read "1 x" (unparseable) but the first token "1" parses.
    let mut lines = species("He", 1);
    lines[1] = info_line("1 x", "4.0D+00", "0.0");
    convert_ok(lines);
}

#[test]
fn optional_coefficients_default_to_zero() {
    // (first coeff line values, second coeff line values)
    let variants: Vec<(Vec<&str>, Vec<&str>)> = vec![
        // first line ends at col 64: 5th coefficient absent
        (COEFF_A[..4].to_vec(), COEFF_B.to_vec()),
        // 5th coefficient present but unparseable
        (vec!["1.0", "2.0", "3.0", "4.0", "xyz"], COEFF_B.to_vec()),
        // second line ends at col 32: both constants absent
        (COEFF_A.to_vec(), COEFF_B[..2].to_vec()),
        // both constants present but unparseable
        (COEFF_A.to_vec(), vec!["6.0", "7.0", "xyz", "xyz"]),
    ];

    for (a, b) in &variants {
        let mut lines =
            vec!["He  ref".to_string(), info_line("1", "4.0D+00", "0.0")];
        lines.extend(interval(&RANGE, a, b));
        convert_ok(lines);
    }
}

// ---------------------------------------------------------------------------
// Parsing: error paths
// ---------------------------------------------------------------------------

#[test]
fn error_on_eof_after_header() {
    let e = err_of(convert("H  ref"));
    assert!(e.contains("unexpected EOF after header for 'H'"), "{e}");
}

#[test]
fn error_on_blank_info_line() {
    // "H ref\n\n" -> lines ["H ref", ""]; the empty info line takes the
    // `else { String::new() }` branch in parse_usize.
    let e = err_of(convert("H  ref\n\n"));
    assert!(
        e.contains("intervals for 'H': cannot parse usize from ''"),
        "{e}"
    );
}

#[test]
fn error_on_non_numeric_interval_count() {
    let lines = vec!["H  ref".to_string(), info_line("abc", "4.0D+00", "0.0")];
    let e = err_of(convert(&join(lines)));
    assert!(e.contains("cannot parse usize from 'abc'"), "{e}");
}

#[test]
fn error_when_info_line_is_too_short_for_molecular_weight() {
    let lines = vec!["H  ref".to_string(), "1".to_string()];
    let e = err_of(convert(&join(lines)));
    assert!(e.contains("molecular_weight for 'H'"), "{e}");
    assert!(e.contains("out of bounds"), "{e}");
}

#[test]
fn error_when_molecular_weight_is_blank() {
    let lines = vec!["H  ref".to_string(), info_line("1", "", "")];
    let e = err_of(convert(&join(lines)));
    assert!(e.contains("molecular_weight for 'H': ''"), "{e}");
}

#[test]
fn error_on_truncated_interval_data() {
    // Declares two intervals, supplies one.
    let mut two_declared_one_given =
        vec!["H  ref".to_string(), info_line("2", "4.0D+00", "0.0")];
    two_declared_one_given.extend(good_interval());
    let e = err_of(convert(&join(two_declared_one_given)));
    assert!(e.contains("truncated interval data for 'H'"), "{e}");

    // Declares one interval, supplies only two of its three lines.
    let mut partial =
        vec!["H  ref".to_string(), info_line("1", "4.0D+00", "0.0")];
    partial.extend(good_interval().into_iter().take(2));
    let e = err_of(convert(&join(partial)));
    assert!(e.contains("truncated interval data for 'H'"), "{e}");
}

#[test]
fn error_on_each_unparseable_required_field() {
    // 0-1: temperature range. 2-5: required coefficients, first line.
    // 6-7: required coefficients, second line. "xyz" avoids the letter d/D,
    // which parse_f64_field rewrites to 'E' and would mangle the message.
    for i in 0..8 {
        let (mut r, mut a, mut b) = (RANGE, COEFF_A, COEFF_B);
        match i {
            0 => r[0] = "xyz",
            1 => r[1] = "xyz",
            2..=5 => a[i - 2] = "xyz",
            _ => b[i - 6] = "xyz",
        }
        let mut lines =
            vec!["H  ref".to_string(), info_line("1", "4.0D+00", "0.0")];
        lines.extend(interval(&r, &a, &b));

        let e = err_of(convert(&join(lines)));
        assert!(e.contains("'xyz'"), "case {i}: {e}");
    }
}

// ---------------------------------------------------------------------------
// write_thermo / read_thermo
// ---------------------------------------------------------------------------

#[test]
fn write_thermo_reports_missing_input_file() {
    let e = err_of(write_thermo(
        &scratch("does_not_exist.inp"),
        &scratch("unused.lib"),
    ));
    assert!(e.contains("cannot read file"), "{e}");
}

#[test]
fn write_thermo_reports_unwritable_output() {
    let inp = scratch("unwritable.inp");
    // Parent directory does not exist, so fs::write fails.
    let lib = scratch("no_such_dir").join("out.lib");
    fs::write(&inp, join(species("He", 1))).unwrap();

    let e = err_of(write_thermo(&inp, &lib));
    assert!(e.contains("cannot write to"), "{e}");
    rm(&inp);
}

#[test]
fn write_thermo_creates_library_file() {
    let inp = scratch("write_only.inp");
    let lib = scratch("write_only.lib");

    let mut lines = species("He", 2);
    lines.extend(species("Ar", 1));
    fs::write(&inp, join(lines)).unwrap();

    write_thermo(&inp, &lib).unwrap();
    assert!(fs::metadata(&lib).unwrap().len() > 0);

    rm(&inp);
    rm(&lib);
}

#[test]
fn read_thermo_reports_missing_file() {
    let e = err_of(read_thermo(&scratch("missing.lib")));
    assert!(e.contains("cannot read"), "{e}");
}

#[test]
fn read_thermo_rejects_invalid_archive() {
    let lib = scratch("garbage.lib");
    fs::write(&lib, [0xFFu8; 5]).unwrap();

    let e = err_of(read_thermo(&lib));
    // Matches "rkyv" only so the test survives fixing the "acces" typo.
    assert!(e.contains("rkyv"), "{e}");
    rm(&lib);
}

/// This must remain the only test in this file that successfully calls
/// `read_thermo`: it populates the process-global library via `init_library`.
/// The error-path tests above all fail before reaching `init_library`.
#[test]
fn write_then_read_round_trip() {
    let inp = scratch("round_trip.inp");
    let lib = scratch("round_trip.lib");

    let mut lines = species("He", 2);
    lines.extend(species("Ar", 0));
    lines.extend(species("H2O", 1));
    fs::write(&inp, join(lines)).unwrap();

    write_thermo(&inp, &lib).unwrap();
    let loaded = read_thermo(&lib).unwrap();

    // read_thermo returns the global it just initialised.
    assert!(std::ptr::eq(loaded, library()));

    rm(&inp);
    rm(&lib);
}

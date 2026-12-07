// Validates the thermo.lib binary against the real plain-text CEA database
// (data/thermo.inp).
//
// Basic workflow:
// 1. The reference parser reads the refernce input (thermo.inp)
// 2. Call write_thermo to convert the input to the library and load it wit
//    read_thermo
// 3. Compare species between the reference and the binary
// 4. Check specific properties (H20) to make sure the reference isn't
//    hallucinating (I did use AI to write the reference parser so this was a good idea)

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    panic::{self, AssertUnwindSafe},
    path::{Path, PathBuf},
};
use thermo_rs::thermo::fluid::FluidLibrary;
use thermo_rs::{
    parser::input::{read_thermo, write_thermo},
    thermo::fluid::library,
};

const THERMO_INP: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/data/thermo.inp");

// ---------------------------------------------------------------------------
// Plain data model used for the comparison
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
struct RefInterval {
    lo: f64,
    hi: f64,
    coeffs: [f64; 7],
    consts: [f64; 2],
}

#[derive(Debug, Clone, PartialEq)]
struct RefSpecies {
    name: String,
    mw: f64,
    hf298: f64,
    intervals: Vec<RefInterval>,
}

fn snapshot(
    lib: &std::sync::RwLockReadGuard<'static, FluidLibrary>,
) -> Vec<RefSpecies> {
    let _ = lib;
    lib.fluids
        .values()
        .map(|f| RefSpecies {
            name: f.name().to_string(),
            mw: f.mw(),
            hf298: f.hf(),
            intervals: f
                .get_coeffs()
                .iter()
                .map(|c| RefInterval {
                    lo: c.range().min(),
                    hi: c.range().max(),
                    coeffs: *c.coefficients(),
                    consts: *c.integration_constants(),
                })
                .collect(),
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Independent reference parser (CEA thermo.inp fixed-column layout)
// ---------------------------------------------------------------------------
//
//   header      : name (first token) ... reference text
//   info line   : cols  0..3   number of T intervals
//                 cols 52..65  molecular weight
//                 cols 65..80  heat of formation at 298.15 K
//   per interval: range line  : cols 0..11 T_low, 11..22 T_high
//                 coeff line 1: five 16-wide fields a1..a5
//                 coeff line 2: a6 (0..16), a7 (16..32), 16 blank columns,
//                               b1 (48..64), b2 (64..80)
//   0 intervals : one extra line follows the info line
//   Fortran 'D' exponents are read as 'E'.

fn field(line: &str, start: usize, end: usize) -> Option<f64> {
    let end = end.min(line.len());
    if start >= end {
        return None;
    }
    line.get(start..end)?
        .trim()
        .replace(['D', 'd'], "E")
        .parse()
        .ok()
}

fn required(line: &str, a: usize, b: usize, what: &str, name: &str) -> f64 {
    field(line, a, b).unwrap_or_else(|| {
        panic!("reference parser: cannot read {what} for '{name}' in {line:?}")
    })
}

fn optional(line: &str, a: usize, b: usize) -> f64 {
    field(line, a, b).unwrap_or(0.0)
}

fn next_line<'a>(
    it: &mut impl Iterator<Item = &'a str>,
    what: &str,
    name: &str,
) -> &'a str {
    it.next().unwrap_or_else(|| {
        panic!("reference parser: unexpected EOF reading {what} for '{name}'")
    })
}

fn parse_reference(text: &str) -> Vec<RefSpecies> {
    let mut lines: Vec<&str> = text
        .lines()
        .filter(|l| {
            let t = l.trim_start();
            !t.is_empty() && !t.starts_with('!') && !t.starts_with("END")
        })
        .collect();

    // Drop the "thermo" banner and the global temperature-range line after it.
    if let Some(p) = lines
        .iter()
        .position(|l| l.trim().eq_ignore_ascii_case("thermo"))
    {
        lines.drain(p..(p + 2).min(lines.len()));
    }

    let mut out = Vec::new();
    let mut it = lines.into_iter();
    while let Some(header) = it.next() {
        let name = header
            .split_whitespace()
            .next()
            .expect("non-empty header")
            .to_string();
        let info = next_line(&mut it, "info line", &name);

        let n: usize = info
            .get(0..3)
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or_else(|| {
                panic!("reference parser: bad interval count for '{name}': {info:?}")
            });
        let mw = required(info, 52, 65, "molecular weight", &name);
        let hf298 = optional(info, 65, 80);

        let mut intervals = Vec::with_capacity(n);
        if n == 0 {
            next_line(&mut it, "zero-interval line", &name);
        } else {
            for _ in 0..n {
                let r = next_line(&mut it, "range line", &name);
                let c1 = next_line(&mut it, "coeff line 1", &name);
                let c2 = next_line(&mut it, "coeff line 2", &name);
                intervals.push(RefInterval {
                    lo: required(r, 0, 11, "T_low", &name),
                    hi: required(r, 11, 22, "T_high", &name),
                    coeffs: [
                        required(c1, 0, 16, "a1", &name),
                        required(c1, 16, 32, "a2", &name),
                        required(c1, 32, 48, "a3", &name),
                        required(c1, 48, 64, "a4", &name),
                        optional(c1, 64, 80),
                        required(c2, 0, 16, "a6", &name),
                        required(c2, 16, 32, "a7", &name),
                    ],
                    consts: [optional(c2, 48, 64), optional(c2, 64, 80)],
                });
            }
        }
        out.push(RefSpecies {
            name,
            mw,
            hf298,
            intervals,
        });
    }
    out
}

fn reference() -> Vec<RefSpecies> {
    let text = fs::read_to_string(THERMO_INP)
        .unwrap_or_else(|e| panic!("cannot read {THERMO_INP}: {e}"));
    parse_reference(&text)
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn find<'a>(species: &'a [RefSpecies], name: &str) -> &'a RefSpecies {
    species
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("species '{name}' not found"))
}

// Values for H2O read by hand from data/thermo.inp.
fn assert_h2o(s: &RefSpecies) {
    assert_eq!(s.intervals.len(), 2, "H2O interval count");
    assert_eq!(s.mw, 18.01528, "H2O molecular weight");
    assert_eq!(s.hf298, -241826.0, "H2O hf298");

    let i0 = &s.intervals[0];
    assert_eq!((i0.lo, i0.hi), (200.0, 1000.0), "H2O interval 0 range");
    assert_eq!(i0.coeffs[0], -3.947960830e4, "H2O a1");
    assert_eq!(i0.coeffs[6], -1.336933246e-12, "H2O a7");
    assert_eq!(
        i0.consts,
        [-3.303974310e4, 1.724205775e1],
        "H2O interval 0 constants b1, b2"
    );

    let i1 = &s.intervals[1];
    assert_eq!((i1.lo, i1.hi), (1000.0, 6000.0), "H2O interval 1 range");
    assert_eq!(
        i1.consts,
        [-1.384286509e4, -7.978148510],
        "H2O interval 1 constants b1, b2"
    );
}

// "Name [lo, hi]" for every interval whose range is empty or inverted.
fn inverted_ranges(species: &[RefSpecies]) -> Vec<String> {
    species
        .iter()
        .flat_map(|s| {
            s.intervals
                .iter()
                .filter(|i| i.lo >= i.hi)
                .map(move |i| format!("{} [{}, {}]", s.name, i.lo, i.hi))
        })
        .collect()
}

fn chk(p: &mut Vec<String>, what: String, text: f64, binary: f64) {
    if text != binary {
        p.push(format!("{what}: text={text:e} binary={binary:e}"));
    }
}

fn chk_tmp(
    p: &mut Vec<String>,
    what: String,
    text: (f64, f64),
    binary: (f64, f64),
) {
    if text.0 != binary.0 && (text.0 != binary.1 || text.1 != binary.0) {
        let text_lo = text.0;
        let text_hi = text.1;
        let bin_lo = binary.0;
        let bin_hi = binary.1;
        p.push(format!("{what}: text=({text_lo:e}, {text_hi:e}) binary=({bin_lo:e}, {bin_hi:e})"));
    }
}

// NOTE: I had to do a lot of nonsense here around the way duplicates are
// handled when we check compliance to the refernece input. Comparing the binary
// output bit for bit does not work and the ordering is all thrown off. There's
// probably a better way to do this in the future, but since I do not plan on
// supporting condensed phases in a while, I don't really care right now.
fn diff(expected: &[RefSpecies], actual: &[RefSpecies]) -> Vec<String> {
    let mut p = Vec::new();
    let mut expected_map: BTreeMap<&str, &RefSpecies> = BTreeMap::new();
    for species in expected {
        expected_map.entry(species.name.as_str()).or_insert(species);
    }

    let actual_map: BTreeMap<&str, &RefSpecies> =
        actual.iter().map(|s| (s.name.as_str(), s)).collect();
    let expected_names: BTreeSet<&str> =
        expected.iter().map(|s| s.name.as_str()).collect();
    let actual_names: BTreeSet<&str> =
        actual.iter().map(|s| s.name.as_str()).collect();
    if expected_names != actual_names {
        let missing: Vec<_> =
            expected_names.difference(&actual_names).collect();
        let extra: Vec<_> = actual_names.difference(&expected_names).collect();
        p.push(format!(
            "species mismatch: missing={missing:?}, extra = {extra:?}"
        ));
    }

    for (name, e) in &expected_map {
        let Some(a) = actual_map.get(name) else {
            continue;
        };

        let tag: String = name.to_string();
        chk(&mut p, format!("{tag} mw"), e.mw, a.mw);
        chk(&mut p, format!("{tag} hf298"), e.hf298, a.hf298);
        if e.intervals.len() != a.intervals.len() {
            p.push(format!(
                "{tag}: interval count text={} binary={}",
                e.intervals.len(),
                a.intervals.len()
            ));
            continue;
        }
        for (k, (ei, ai)) in e.intervals.iter().zip(&a.intervals).enumerate() {
            chk_tmp(
                &mut p,
                format!("{tag} interval {k} tmp"),
                (ei.lo, ei.hi),
                (ai.lo, ai.hi),
            );
            for j in 0..7 {
                chk(
                    &mut p,
                    format!("{tag} interval {k} coeffs[{j}]"),
                    ei.coeffs[j],
                    ai.coeffs[j],
                );
            }
        }
    }
    p
}

/// Convert the real text file to a .lib. If write_thermo panics (for example
/// an `unwrap` on an invalid temperature range), re-panic with the data
/// anomalies that are the likely cause.
fn convert_real_file() -> PathBuf {
    let lib = std::env::temp_dir()
        .join(format!("thermo_rs_{}_real.lib", std::process::id()));
    let outcome = panic::catch_unwind(AssertUnwindSafe(|| {
        write_thermo(Path::new(THERMO_INP), &lib)
    }));
    match outcome {
        Ok(Ok(())) => lib,
        Ok(Err(e)) => {
            panic!("write_thermo returned an error on {THERMO_INP}: {e}")
        }
        Err(_) => panic!(
            "write_thermo panicked on {THERMO_INP} (message above). \
             Intervals with T_low >= T_high in the text: {:?}",
            inverted_ranges(&reference())
        ),
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

/// Text-only: anchors the reference parser to hand-checked facts, so the main
/// comparison cannot pass by both sides being wrong in the same way.
#[test]
fn reference_parser_matches_hand_checked_values() {
    let species = reference();

    let first = species.first().expect("no species parsed");
    assert_eq!(first.name, "e-");
    assert_eq!(first.intervals.len(), 3);

    // Last record in the file is a zero-interval liquid reactant.
    let last = species.last().unwrap();
    assert_eq!(last.name, "n-Butanol");
    assert_eq!(last.hf298, -278510.0);
    assert!(last.intervals.is_empty());

    assert_h2o(find(&species, "H2O"));
}

/// The one and only test in this binary that may call `read_thermo`
/// successfully (process-global library).
#[test]
fn binary_matches_plain_text_for_every_species() {
    let expected = reference();
    let lib_path = convert_real_file();

    read_thermo(&lib_path).unwrap_or_else(|e| {
        panic!("read_thermo failed on converted file: {e}")
    });
    let lib = library();
    let actual = snapshot(&lib);
    let _ = fs::remove_file(&lib_path);

    // Independent check on the binary itself.
    assert_h2o(find(&actual, "H2O"));

    // Full comparison against the text.
    let problems = diff(&expected, &actual);
    assert!(
        problems.is_empty(),
        "{} mismatch(es) between thermo.lib and thermo.inp; first {}:\n{}",
        problems.len(),
        problems.len().min(65),
        problems
            .iter()
            .take(65)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

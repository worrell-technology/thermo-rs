use thermo_rs::thermo::fluid::{TempRange, ThermoCoeffs};

// TODO: Adjust this to generate a real fluid with properties that can be
// validated against inputs
pub fn make_test_coeffs() -> ThermoCoeffs {
    ThermoCoeffs::new(
        TempRange::new(200.0, 3000.0).unwrap(),
        [3.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        [0.0, 0.0],
    )
    .unwrap()
}

// I don't want to use this code yet but it's here as a reference for when I build new tests
/*
pub fn make_test_fluid() -> Fluid {
    Fluid::new(
        "TEST",
        "Test fluid",
        28.0,
        0.0,
        Some(vec![make_test_coeffs()]),
    )
}

// fuzzy, tolerance-based approximation function
pub fn assert_approx_eq(
    actual: f64,
    expected: f64,
    abs_tol: f64,
    rel_tol: f64,
) {
    let error = (actual - expected).abs();
    let tolerance = abs_tol + rel_tol * actual.abs().max(expected.abs());
    assert!(
        error <= tolerance,
        "Expected {expected}, got {actual}, error = {error}, tolerance = {tolerance}"
    );
}
*/

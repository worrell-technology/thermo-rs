mod common;

use common::*;

use thermo_rs::thermo::FluidProperties;

#[test]
fn test_cp_constant() {
    let coeffs = make_test_coeffs();
    let cp = coeffs.cp(1000.0).unwrap();
    let expected = 3.5 * thermo_rs::constants::R_U / (1000.0 * 1000.0);
    assert!((cp - expected).abs() < 1e-10);
}

#[test]
fn test_cv_relationship() {
    let coeffs = make_test_coeffs();
    let cp = coeffs.cp(1000.0).unwrap();
    let cv = coeffs.cv(1000.0).unwrap();
    assert!((cv - (cp - thermo_rs::constants::R_U)).abs() < 1e-10);
}

#[test]
fn test_temperature_range_boundaries() {
    let coeffs = make_test_coeffs();
    assert!(coeffs.cp(200.0).is_some());
    assert!(coeffs.cp(3000.0).is_some());
    assert!(coeffs.cp(199.9).is_none());
    assert!(coeffs.cp(3000.1).is_none());
}

#[test]
fn test_internal_energy_relationship() {
    let coeffs = make_test_coeffs();
    let t = 1000.0;
    let h = coeffs.h(t).unwrap();
    let u = coeffs.u(t).unwrap();
    let expected = h - thermo_rs::constants::R_U * t;
    assert!((u - expected).abs() < 1e-10);
}

#[test]
fn test_gibbs_relationship() {
    let coeffs = make_test_coeffs();
    let t = 1000.0;
    let h = coeffs.h(t).unwrap();
    let s = coeffs.s(t).unwrap();
    let g = coeffs.g(t).unwrap();
    let expected = h - t * s;
    assert!((g - expected).abs() < 1e-10);
}

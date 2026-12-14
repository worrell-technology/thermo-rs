use std::path::PathBuf;

// placeholder to bootstrap the embedded thermo database
#[allow(dead_code)]
static EMBEDDED_THERMO: &[u8] = &[];

// these modules are shared with the runtime functionality and I need to allow
// all the dead code to suppress warnings because I'm bad at package architecture
#[allow(dead_code)]
#[path = "src/constants.rs"]
mod constants;

#[allow(dead_code)]
#[path = "src/thermo.rs"]
mod thermo;

#[allow(dead_code)]
#[path = "src/parser.rs"]
mod parser;

fn main() {
    let input = std::env::var_os("THERMO_INP")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("data/thermo.inp"));

    let manifest_dir =
        PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());

    let input = if input.is_absolute() {
        input
    } else {
        manifest_dir.join(input)
    };

    println!("cargo:rerun-if-changed={}", input.display());
    println!("cargo:rerun-if-env-changed=THERMO_INP");

    if !input.is_file() {
        panic!("thermodynamic input file not found: {}", input.display());
    }

    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());

    let output = out_dir.join("thermo.lib");
    let temp = out_dir.join("thermo.lib.tmp");

    if let Err(e) = parser::input::write_thermo(&input, &temp) {
        let _ = std::fs::remove_file(&temp);
        panic!("failed to generate thermo database: {e}");
    }

    let generated =
        std::fs::read(&temp).expect("cannot read generated database");

    let unchanged = std::fs::read(&output)
        .map(|existing| existing == generated)
        .unwrap_or(false);

    if unchanged {
        std::fs::remove_file(&temp).expect("cannot remove temp database");
    } else {
        std::fs::copy(&temp, &output)
            .expect("cannot install generated thermodynamic database");
        std::fs::remove_file(&temp).expect("cannot remove temporary database");
    }

    println!("cargo:warning=thermodynamic database ready");
}

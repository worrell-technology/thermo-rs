# THERMO-RS
NASA CEA-Style Thermodynamics library for Rust-based propulsion calculations

# Author
Ben Worrell

>[!Note]
>This project is mainly for me learning Rust, eventually I want to get it to a point where it can be a bona-fide production tool, but that's definitely a ways out.

# Installation
Add `thermo-rs` to project:
```bash
cargo add thermo-rs
```
OR
```toml
[dependencies]
thermo-rs = "0.1.0"
```
OR to use the latest development version
```toml
[dependencies]
thermo-rs = { git = "https://github.com/worrell-technology/thermo-rs" }
```
The thermodynamic database is generated automatically during compilation

> [!Important]
> The crate is named `thermo-rs` in Cargo, but its import name is `thermo_rs`.
> ```rust
> use thermo_rs::*;
> ```

## Database Source
The default master thermodynamic input file is `data/thermo.inp`.

During compilation, `build.rs`:
1. Reads the master `.inp` file
2. Parses the species and their thermodynamic coefficients
3. Generates a serialzied binary database (`thermo.lib`)
4. Embeds the generated database into the compiled library

## Selecting an Alternative Input File
The master input file can be overidden using the `THERMO_INP` environment variable.
### Windows
```powershell
$env:THERMO_INP = "data/alternative.inp"
cargo build
```
### Linux/MacOS
```bash
THERMO_INP=data/alternative.inp cargo build
```

If `THERMO_INP` is not defined, `data/thermo.inp` is used. Cargo automatically reruns the build script when the input file changes. A missing or invalid input file causes compilation to fail.

# Basic Usage
A sample program showing the current supported functionality is shown below:
```rust
use thermodynamics::library;

fn main() {
    let db = library();

    let water = db.get("H2O").unwrap();

    println!("Molecular weight: {}", water.mw());
    println!("Heat of formation: {}", water.hf());

    println!("Cp: {:?}", water.cp(1000.0));
    println!("Cv: {:?}", water.cv(1000.0));
    println!("H: {:?}", water.h(1000.0));
    println!("U: {:?}", water.u(1000.0));
    println!("S: {:?}", water.s(1000.0));
    println!("G: {:?}", water.g(1000.0));
}
```

## Testing
Run the full test suite with:
```bash
cargo test
```

Build the library with:
```bash
cargo build
```

Build an optimized release version with:
```bash
cargo build --release
```

# API Reference
## Database Access
### `library()`
```rust
pub fn library() -> RwLockReadGuard<'static, FluidLibrary>
```
Returns read-only access to the global thermodynamic database. The database is initialized automatically on the first call using the embedded binary database.
### `FluidLibrary`
The main collection of thermodynamic species

| Method           | Description                                             |
| ---------------- | ------------------------------------------------------- |
| `get(name)`      | Returns a reference to the species, if present          |
| `contains(name)` | Checks whether a species exists                         |
| `len()`          | Returns the number of species                           |
| `is_empty()`     | Checks whether the database is empty                    |
| `iter()`         | Iterates over species names and their associated fluids |
| `names()`        | Iterates over species names                             |

Example:
```rust
let db = library();

if let Some(water) = db.get("H2O") {
    println!("Water MW: {}", water.mw());
}

for (name, fluid) in db.iter() {
    println!("{name}: {}", fluid.mw());
}
```

### `Fluid`
Represents an individual chemical species

| Method   | Description                                          |
| -------- | ---------------------------------------------------- |
| `name()` | Species name                                         |
| `mw()`   | Molecular weight \[g/mol\]                           |
| `cp(t)`  | Molar heat capacity at constant pressure \[J/mol*K\] |
| `cv(t)`  | Molar heat capacity at constant volume \[J/mol*K\]   |
| `h(t)`   | Molar specific enthalpy \[J/mol\]                    |
| `u(t)`   | Molar specific internal energy \[J/mol\]             |
| `s(t)`   | Molar specific entropy \[J/mol*K\]                   |
| `g(t)`   | Molar Gibbs free energy \[J/mol\]                    |

Property calculations return `Option<f64>`, A value of `None` indicates that the requested temperature is outside the species' valid temperature range.

## Database Updating
### `update_thermo(thermo_inp, thermo_lib)`
```rust
pub fn update_thermo(
    thermo_inp: impl AsRef<Path>,
    thermo_lib: impl AsRef<Path>,
) -> Result<(), String>
```
Parses a new thermodynamic input file, generates a serialized binary database, writes it to the specified location, and replaces the active glolbal database.

Example:
```rust
// NOTE: This code does not build unless you have a custom_thermo.inp you 
// want to implement
use thermo_rs::{library, update_thermo};

fn main() -> Result<(), String> {
    {
        let db = library();
        println!("species count: {}", db.len());
    }

    update_thermo(
        "custom_thermo.inp",
        "custom_thermo.lib",
    )?;

    let db = library();
    println!("updated species count: {}", db.len());

    Ok(())
}
```

The update affects the active database for the lifetime of the running process. It does not modify the database embedded in the compiled executable (for now).

# License
This projects is licensed under MIT

# References
1. McBride, B.J., Zehe, M. J., Gordon, S., "NASA Glenn Coefficients for Calculating Thermodynamic Properties of Individual Species", NASA TP-2002-211556, 2002. NTRS
2. McBride, B.J., Gordon, S., and Reno, M.A., "Thermodynamic Data for Fifty Reference Elements", NASA TP-3287/REV1, 2001. NTRS
3. Gordon, S., McBride, B.J., "Thermodynamic Data to 20 000 K for Monatomic Gases", NASA TP-1999-208523, 1999. NTRS
4. Svehla, R.A., "Transport Coefficients for the NASA Lewis Chemical Equilibrium Program", NASA TM-4647, 1995. NTRS
5. McBride, B.J., and Gordon, S., "Computer Program for Calculating and Fitting Thermodynamic Functions", NASA RP-1271, 1992. NTRS
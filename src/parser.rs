use std::{fs, path::Path};

pub mod input {
    use super::*;
    use crate::thermo::FluidLibrary;

    pub fn parse_input(
        thermo_inp: &Path,
        thermo_lib: &Path,
    ) -> Result<(), String> {
        /*
        Parse a thermo.inp file into a thermo.lib binary for quick downloading
        of properties
        */
        let contents: String =
            fs::read_to_string(thermo_inp).map_err(|e: Error| {
                format!("cannot read file '{}': {e}", thermo_inp.display())
            })?;
    }
}

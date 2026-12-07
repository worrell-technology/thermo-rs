use rkyv::rancor::Error as RkyvError;
use std::{fs, path::Path};

mod libgen {
    use crate::thermo::fluid::{Fluid, TempRange, ThermoCoeffs};

    pub fn parse_text(data: &str) -> Result<Vec<Fluid>, String> {
        // roll up all lines without comments or start/end data
        let mut lines: Vec<&str> = data
            .lines()
            .filter(|l| {
                let t: &str = l.trim_start();
                !t.starts_with('!') && !t.starts_with("END")
            })
            .collect();

        if let Some(pos) = lines
            .iter()
            .position(|l| l.trim().eq_ignore_ascii_case("thermo"))
        {
            let end = (pos + 2).min(lines.len());
            lines.drain(pos..end);
        }

        let mut species_list: Vec<Fluid> = Vec::new();
        let mut i = 0;

        while i < lines.len() {
            let header: &str = lines[i].trim();
            i += 1;

            if header.is_empty() {
                continue;
            }

            let (species, consumed) = parse_species(header, &lines[i..])?;
            species_list.push(species);
            i += consumed;
        }

        Ok(species_list)
    }

    fn parse_species(
        // for each individual species, parse the plain text data into a
        // fluid structure
        header: &str,
        lines: &[&str],
    ) -> Result<(Fluid, usize), String> {
        // parse header string into reference and non-constant data (mw, hf, etc.)
        let name: String =
            header.split_whitespace().next().unwrap_or("").to_string();
        let reference: String = header
            .get(name.len()..)
            .unwrap_or("")
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string();
        let info_line = lines.first().ok_or_else(|| {
            format!("unexpected EOF after header for '{name}'")
        })?;
        let num_intervals: usize = parse_usize(info_line, 0, 3)
            .map_err(|e| format!("intervals for '{name}': {e}"))?;
        let mol_weight: f64 = parse_f64_field(info_line, 52, 65)
            .map_err(|e| format!("molecular_weight for '{name}': {e}"))?;
        let hf298: f64 = parse_f64_field(info_line, 65, 80).unwrap_or(0.0);

        // parse through interval records to extract thermodynamic coefficients
        let interval_lines: &[&str] = if num_intervals == 0 {
            &lines[2..]
        } else {
            &lines[1..]
        };

        let intervals: Vec<ThermoCoeffs> = (0..num_intervals)
            .map(|idx| {
                let base = idx * 3;
                if base + 2 >= interval_lines.len() {
                    return Err(format!(
                        "truncated interval data for '{name}'"
                    ));
                }
                parse_interval(
                    interval_lines[base],
                    interval_lines[base + 1],
                    interval_lines[base + 2],
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        let consumed: usize = 1 + if num_intervals == 0 {
            1
        } else {
            num_intervals * 3
        };
        // TODO: need to figure out how to do condensed species based on flag
        // from input '(L)' or '(cr)' or something like that

        Ok((
            Fluid::new(&name, &reference, mol_weight, hf298, Some(intervals)),
            consumed,
        ))
    }

    fn parse_interval(
        range: &str,
        first_coeff_line: &str,
        second_coeff_line: &str,
    ) -> Result<ThermoCoeffs, String> {
        let temp_range = TempRange::new(
            parse_f64_field(range, 0, 11)?,
            parse_f64_field(range, 11, 22)?,
        )
        .unwrap();

        let coeffs = [
            parse_f64_field(first_coeff_line, 0, 16)?,
            parse_f64_field(first_coeff_line, 16, 32)?,
            parse_f64_field(first_coeff_line, 32, 48)?,
            parse_f64_field(first_coeff_line, 48, 64)?,
            parse_f64_field(first_coeff_line, 64, 80).unwrap_or(0.0),
            parse_f64_field(second_coeff_line, 0, 16)?,
            parse_f64_field(second_coeff_line, 16, 32)?,
        ];
        let consts = [
            parse_f64_field(second_coeff_line, 48, 64).unwrap_or(0.0),
            parse_f64_field(second_coeff_line, 64, 80).unwrap_or(0.0),
        ];
        Ok(ThermoCoeffs::new(temp_range, coeffs, consts).unwrap())
    }

    fn parse_f64_field(
        line: &str,
        start: usize,
        end: usize,
    ) -> Result<f64, String> {
        // due to fortran formatting, the CEA input uses D instead of E for
        // exponential doubles - when casting to Rust f64's we gotta correct that
        let end: usize = end.min(line.len());
        if start >= end {
            return Err(format!("column range {start}..{end} out of bounds"));
        }
        let s: String = line[start..end].trim().replace(['D', 'd'], "E");
        s.parse::<f64>().map_err(|e| format!("'{s}': {e}"))
    }

    fn parse_usize(
        line: &str,
        start: usize,
        end: usize,
    ) -> Result<usize, String> {
        // take line from string and parse it into a usize integer
        // used for parsing things like number of lines
        let end: usize = end.min(line.len());
        let s: String = if start < end && start < line.len() {
            line[start..end].trim().to_string()
        } else {
            String::new()
        };

        if let Ok(n) = s.parse::<usize>() {
            return Ok(n);
        }

        line.split_whitespace()
            .next()
            .and_then(|t| t.parse().ok())
            .ok_or_else(|| format!("cannot parse usize from '{s}'"))
    }
}

pub mod input {
    use super::*;
    use crate::thermo::fluid::{
        ArchivedFluidLibrary, FluidLibrary, LIBRARY, init_library,
    };
    use libgen::parse_text;

    pub fn read_thermo(thermo_lib: &Path) -> Result<(), String> {
        let bytes: Vec<u8> = fs::read(thermo_lib).map_err(|e| {
            format!("cannot read '{}': {e}", thermo_lib.display())
        })?;
        let archived = parse(&bytes)?;
        let db = rkyv::deserialize::<FluidLibrary, RkyvError>(archived)
            .map_err(|e| format!("rkyv deserialize error: {e}"))?;
        init_library(db)
    }

    // TODO: we might be able to wrap this so that when we write a new thermo
    // it clears and updates the fluid library automatically...
    pub fn write_thermo(
        thermo_inp: &Path,
        thermo_lib: &Path,
    ) -> Result<(), String> {
        /*
        Parse a thermo.inp file into a thermo.lib binary for quick downloading
        of properties
        */
        let contents: String = fs::read_to_string(thermo_inp).map_err(|e| {
            format!("cannot read file '{}': {e}", thermo_inp.display())
        })?;

        let db: FluidLibrary = FluidLibrary::new(parse_text(&contents)?)
            .map_err(|e| format!("cannot create libary: {e}"))?;

        let raw = rkyv::to_bytes::<RkyvError>(&db)
            .map_err(|e| format!("error in serialization: {e}"))?;

        fs::write(thermo_lib, &raw).map_err(|e| {
            format!("cannot write to '{}': {e}", thermo_lib.display())
        })
    }

    pub fn update_thermo(
        thermo_inp: &Path,
        thermo_lib: &Path,
    ) -> Result<(), String> {
        let contents = fs::read_to_string(thermo_inp).map_err(|e| {
            format!("cannotread '{}': {e}", thermo_inp.display())
        })?;
        let fluids = libgen::parse_text(&contents)?;
        let db: FluidLibrary = FluidLibrary::new(fluids)
            .map_err(|e| format!("cannot create library: {e}"))?;
        let raw = rkyv::to_bytes::<RkyvError>(&db)
            .map_err(|e| format!("serialization error: {e}"))?;
        fs::write(thermo_lib, &raw)
            .map_err(|e| format!("cannot write library: {e}"))?;
        let mut current = LIBRARY
            .get()
            .ok_or("libary not initialized")?
            .write()
            .map_err(|e| format!("library lock poisoned: {e}"))?;
        *current = db;
        Ok(())
    }

    fn parse(bytes: &[u8]) -> Result<&ArchivedFluidLibrary, String> {
        rkyv::access::<ArchivedFluidLibrary, RkyvError>(bytes)
            .map_err(|e| format!("rkyv access error: {e}"))
    }
}

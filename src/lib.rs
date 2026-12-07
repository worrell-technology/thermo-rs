pub mod constants;
pub mod parser;
pub mod thermo;

pub static EMBEDDED_THERMO: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/thermo.lib"));

pub fn initialize() -> Result<(), String> {
    use rkyv::rancor::Error as RkyvError;
    use thermo::fluid::{ArchivedFluidLibrary, FluidLibrary, init_library};

    let archived =
        rkyv::access::<ArchivedFluidLibrary, RkyvError>(EMBEDDED_THERMO)
            .map_err(|e| format!("invalid embedded database: {e}"))?;

    let db = rkyv::deserialize::<FluidLibrary, RkyvError>(archived)
        .map_err(|e| format!("cannot deserialize embedded database: {e}"))?;

    init_library(db)
}

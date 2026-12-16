pub mod constants;
pub mod mixtures;
pub mod parser;
pub mod thermo;

pub use mixtures::mixture::Mixture;
pub use parser::input::update_thermo;
pub use thermo::FluidProperties;
pub use thermo::fluid::library;
pub use thermo::fluid::{Fluid, FluidLibrary, TempRange, ThermoCoeffs};

pub(crate) static EMBEDDED_THERMO: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/thermo.lib"));

use crate::constants::R_U;

pub trait FluidProperties {
    fn cp(&self, t: f64) -> Option<f64>;
    fn cv(&self, t: f64) -> Option<f64>;
    fn h(&self, t: f64) -> Option<f64>;
    fn u(&self, t: f64) -> Option<f64>;
    fn s(&self, t: f64) -> Option<f64>;
    fn g(&self, t: f64) -> Option<f64>;
}

// module handling fluid properties and base operations - also defines master
// library for quick access after reading thermo.lib
pub mod fluid {
    use super::{FluidProperties, R_U};
    use rkyv::{Archive, Deserialize, Serialize};
    use std::sync::{OnceLock, RwLock, RwLockReadGuard};
    // need ordered map so we can serialize reliably
    use crate::EMBEDDED_THERMO;
    use indexmap::IndexMap;

    // OPEN ISSUES
    //  How to implement "new" thermo db
    //  Calculation of properties for a given species
    //  need to see if this structure makes sense (other modules)

    // set up the functions to be able to declare the FluidLibrary as a
    // singleton - this will prevent massive ownership bugs down the line and
    // you WILL thank me later
    static LIBRARY: OnceLock<RwLock<FluidLibrary>> = OnceLock::new();

    fn load_embedded_library() -> FluidLibrary {
        use rkyv::rancor::Error as RkyvError;
        let archived =
            rkyv::access::<ArchivedFluidLibrary, RkyvError>(EMBEDDED_THERMO)
                .expect("invalid embedded thermo database");
        rkyv::deserialize::<FluidLibrary, RkyvError>(archived)
            .expect("cannot deserialize thermo database")
    }

    pub fn library() -> RwLockReadGuard<'static, FluidLibrary> {
        LIBRARY
            .get_or_init(|| RwLock::new(load_embedded_library()))
            .read()
            .expect("library lock poisoned")
    }

    pub(crate) fn replace_library(db: FluidLibrary) -> Result<(), String> {
        match LIBRARY.get() {
            Some(lock) => {
                *lock
                    .write()
                    .map_err(|e| format!("library lock poisoned: {e}"))? = db;
                Ok(())
            }
            None => LIBRARY.set(RwLock::new(db)).or_else(|_| {
                Err("library initailized concurrently".to_string())
            }),
        }
    }

    /*
    Fluid Library: created upon read of thermo.lib and is
    stored initially at compile time. I think I need to restructure this a
    little bit to allow for the user to reload the thermo (through a "reload()"
    function as part of the API) but we will burn that bridge when we get to it
    */
    #[derive(Archive, Serialize, Deserialize, Debug, PartialEq, Clone)]
    #[rkyv(derive(Debug, PartialEq))]
    pub struct FluidLibrary {
        pub fluids: IndexMap<String, Fluid>,
    }

    impl FluidLibrary {
        pub fn new(
            fluids: Vec<Fluid>,
        ) -> Result<Self, Box<dyn std::error::Error>> {
            let mut map = IndexMap::new();

            for fluid in fluids {
                let name = fluid.name().to_string();
                // if map.contains_key(&name) {
                //     return Err(format!("duplicate species: {name}").into());
                // }
                if !map.contains_key(&name) {
                    map.insert(name, fluid);
                }
            }
            Ok(Self { fluids: map })
        }

        pub fn get(&self, name: &str) -> Option<&Fluid> {
            self.fluids.get(name)
        }

        pub fn contains(&self, name: &str) -> bool {
            self.fluids.contains_key(name)
        }

        pub fn len(&self) -> usize {
            self.fluids.len()
        }

        pub fn is_empty(&self) -> bool {
            self.fluids.is_empty()
        }

        pub fn iter(&self) -> impl Iterator<Item = (&String, &Fluid)> {
            self.fluids.iter()
        }

        pub fn names(
            &self,
        ) -> indexmap::map::Keys<'_, std::string::String, Fluid> {
            self.fluids.keys()
        }
    }

    /*
    Fluid: Struct that obviously handles fluid properties for a given name
    this is the backbone for the FluidLibrary, which is just a glorified hashmap
    */
    #[derive(Archive, Serialize, Deserialize, Debug, PartialEq, Clone)]
    #[rkyv(derive(Debug, PartialEq))]
    pub struct Fluid {
        name: String, // this is redundant - if you were smarter you'd save the bitties
        comments: String,
        molecular_weight: f64,
        heat_of_formation: f64, // taken at 298.15 K
        coeffs: Vec<ThermoCoeffs>,
    }

    impl Fluid {
        pub fn new(
            name: &str,
            comments: &str,
            molecular_weight: f64,
            heat_of_formation: f64,
            coeffs: Option<Vec<ThermoCoeffs>>,
        ) -> Self {
            Self {
                name: name.to_string(),
                comments: comments.to_string(),
                molecular_weight,
                heat_of_formation,
                coeffs: coeffs.unwrap_or_default(), // man, I love Rust for this kind of stuff
            }
        }

        pub fn add_coeffs(&mut self, coeffs: impl Into<Vec<ThermoCoeffs>>) {
            self.coeffs.extend(coeffs.into());
        }

        pub fn name(&self) -> &str {
            &self.name
        }

        pub fn mw(&self) -> f64 {
            self.molecular_weight
        }

        pub fn hf(&self) -> f64 {
            self.heat_of_formation
        }

        pub fn get_coeffs(&self) -> &Vec<ThermoCoeffs> {
            &self.coeffs
        }
    }

    // roll up fluid properties from the thermo coefficients
    impl FluidProperties for Fluid {
        fn cp(&self, t: f64) -> Option<f64> {
            self.coeffs.iter().find_map(|c: &ThermoCoeffs| c.cp(t))
        }

        fn cv(&self, t: f64) -> Option<f64> {
            self.coeffs.iter().find_map(|c: &ThermoCoeffs| c.cv(t))
        }

        fn h(&self, t: f64) -> Option<f64> {
            self.coeffs.iter().find_map(|c: &ThermoCoeffs| c.h(t))
        }

        fn u(&self, t: f64) -> Option<f64> {
            self.coeffs.iter().find_map(|c: &ThermoCoeffs| c.u(t))
        }

        fn s(&self, t: f64) -> Option<f64> {
            self.coeffs.iter().find_map(|c: &ThermoCoeffs| c.s(t))
        }

        fn g(&self, t: f64) -> Option<f64> {
            self.coeffs.iter().find_map(|c: &ThermoCoeffs| c.g(t))
        }
    }

    #[derive(Archive, Serialize, Deserialize, Debug, PartialEq, Clone)]
    #[rkyv(derive(Debug, PartialEq))]
    pub struct TempRange {
        min: f64,
        max: f64,
    }

    impl TempRange {
        pub fn new(
            min: f64,
            max: f64,
        ) -> Result<Self, Box<dyn std::error::Error>> {
            if !min.is_finite() || !max.is_finite() {
                return Err("temperature bounds must be finite".into());
            }
            if min <= 0.0 || max <= 0.0 {
                return Err("invalid temperature range".into());
            }
            if max < min {
                Ok(Self { min: max, max: min })
            } else {
                Ok(Self { min, max })
            }
        }

        pub fn min(&self) -> f64 {
            self.min
        }

        pub fn max(&self) -> f64 {
            self.max
        }
    }

    #[derive(Archive, Serialize, Deserialize, Debug, PartialEq, Clone)]
    #[rkyv(derive(Debug, PartialEq))]
    pub struct ThermoCoeffs {
        range: TempRange,
        a: [f64; 7],
        b: [f64; 2],
    }

    impl ThermoCoeffs {
        pub fn new(
            range: TempRange,
            a: [f64; 7],
            b: [f64; 2],
        ) -> Result<Self, Box<dyn std::error::Error>> {
            if range.min > range.max {
                return Err("invalid temperature range".into());
            }
            Ok(Self { range, a, b })
        }

        fn valid(&self, t: f64) -> bool {
            t >= self.range.min && t <= self.range.max
        }

        pub fn range(&self) -> &TempRange {
            &self.range
        }

        pub fn coefficients(&self) -> &[f64; 7] {
            &self.a
        }

        pub fn integration_constants(&self) -> &[f64; 2] {
            &self.b
        }
    }

    impl From<ThermoCoeffs> for Vec<ThermoCoeffs> {
        fn from(c: ThermoCoeffs) -> Self {
            vec![c]
        }
    }

    impl FluidProperties for ThermoCoeffs {
        fn cp(&self, t: f64) -> Option<f64> {
            if self.valid(t) {
                let mut c: f64 = self.a[6];
                c = c * t + self.a[5];
                c = c * t + self.a[4];
                c = c * t + self.a[3];
                c = c * t + self.a[2];
                c = c * t + self.a[1];
                c = c * t + self.a[0];
                Some(c * R_U / (t * t))
            } else {
                None
            }
        }

        fn cv(&self, t: f64) -> Option<f64> {
            self.cp(t).map(|x: f64| x - R_U)
        }

        fn h(&self, t: f64) -> Option<f64> {
            if self.valid(t) {
                let mut h: f64 = self.a[6] / 5.0f64;
                h = h * t + self.a[5] / 4.0f64;
                h = h * t + self.a[4] / 3.0f64;
                h = h * t + self.a[3] / 2.0f64;
                h = h * t + self.a[2];
                h = h * t + self.b[0];
                h = h * t + self.a[0];
                h = h * t + self.a[1] * t.ln();
                Some(h * R_U * t)
            } else {
                None
            }
        }

        fn u(&self, t: f64) -> Option<f64> {
            self.h(t).map(|x: f64| x - R_U * t)
        }

        fn s(&self, t: f64) -> Option<f64> {
            if self.valid(t) {
                let mut s: f64 = self.a[6] / 4.0f64;
                s = s * t + self.a[5] / 3.0f64;
                s = s * t + self.a[4] / 2.0f64;
                s = s * t + self.a[3];
                s = s * t + self.b[1];
                s = s * t + self.a[1];
                Some(s * t - self.a[0] / 2.0f64)
            } else {
                None
            }
        }

        fn g(&self, t: f64) -> Option<f64> {
            self.h(t).zip(self.s(t)).map(|(h, s)| h - t * s)
        }
    }
}

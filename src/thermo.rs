pub mod thermo {
    use std::sync::OnceLock;
    // need ordered map so we can serialize reliably
    use indexmap::IndexMap;

    // OPEN ISSUES
    //  How to implement "new" thermo db
    //  Calculation of properties for a given species
    //  need to see if this structure makes sense (other modules)

    // set up the functions to be able to declare the FluidLibrary as a
    // singleton - this will prevent massive ownership bugs down the line and
    // you WILL thank me later
    static LIBRARY: OnceLock<FluidLibrary> = OnceLock::new();

    pub fn init_library(lib: FluidLibrary) {
        LIBRARY.set(lib).expect("library already initialized");
    }

    pub fn library() -> &'static FluidLibrary {
        LIBRARY.get().expect("library not initialized")
    }

    /*
    Fluid Library: Singleton that is created upon read of thermo.lib and is
    stored initially at compile time. I think I need to restructure this a
    little bit to allow for the user to reload the thermo (through a "reload()")
    function as part of the API but we will burn that bridge when we get to it
    */
    #[derive(Debug, PartialEq, Clone)]
    pub struct FluidLibrary {
        pub fluids: IndexMap<String, Fluid>,
    }

    impl FluidLibrary {
        pub fn new(
            fluids: Vec<Fluid>,
        ) -> Result<Self, Box<dyn std::error::Error>> {
            Ok(Self {
                fluids: fluids
                    .into_iter()
                    .map(|f| (f.name().to_string(), f))
                    .collect()
            })
        }

        pub fn get(&self, name: &str) -> Option<&Fluid> {
            self.fluids.get(name)
        }

        pub fn iter(&self) -> impl Iterator<Item = (&String, &Fluid)> {
            self.fluids.iter()
        }
    }

    /*
    Fluid: Struct that obviously handles fluid properties for a given name
    this is the backbone for the FluidLibrary, which is just a glorified hashmap
    */
    #[derive(Debug, PartialEq, Clone)]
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
            coeffs: Option<Vec<ThermoCoeffs>>
        ) -> Self {
            Self {
                name: name.to_string(),
                comments: comments.to_string(),
                molecular_weight,
                heat_of_formation,
                coeffs: coeffs.unwrap_or_default() // man, I love Rust for this kind of stuff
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
    }

    pub struct TempRange {
        min: f64,
        max: f64,
    }

    impl TempRange {
        pub fn new(
            min: f64,
            max: f64,
        ) -> Result<Self, Box<dyn std::error::Error>> {
            if max < min {
                Ok(Self { min: max, max: min })
            } else {
                Ok(Self { min, max })
            }
        }
    }

    #[derive(Debug, PartialEq, Clone)]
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
            t >= self.range.min & t <= self.range.max
        }
    }

    impl From<ThermoCoeffs> for Vec<ThermoCoeffs> {
        fn from(c: ThermoCoeffs) -> Self {
            vec![c]
        }
    }
}

pub mod mixture {
    use crate::constants::R_U;
    use crate::thermo::FluidProperties;
    use crate::thermo::fluid::library;
    use std::collections::HashMap;

    #[derive(PartialEq)]
    pub enum Basis {
        Mass,
        Mole,
    }

    pub struct Mixture {
        fluids: HashMap<String, f64>,
        basis: Basis,
    }

    impl Mixture {
        pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
            Ok(Self {
                fluids: HashMap::new(),
                basis: Basis::Mole,
            })
        }

        pub fn with_data(
            data: HashMap<String, f64>,
            base: Basis,
        ) -> Result<Self, Box<dyn std::error::Error>> {
            Ok(Self {
                fluids: data,
                basis: base,
            })
        }

        pub fn get(&self, name: &str) -> Option<&f64> {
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

        pub fn iter(&self) -> impl Iterator<Item = (&String, &f64)> {
            self.fluids.iter()
        }

        pub fn names(&self) -> impl Iterator<Item = &String> {
            self.fluids.keys()
        }

        pub fn mw_mix(&self) -> Result<f64, Box<dyn std::error::Error>> {
            let lib = library();
            match self.basis {
                Basis::Mole => Ok(self
                    .iter()
                    .map(|(name, x)| {
                        let fluid = lib.get(name).ok_or_else(|| {
                            format!("fluid '{}' not in library", name)
                        })?;
                        Ok(x * fluid.mw())
                    })
                    .collect::<Result<Vec<f64>, String>>()?
                    .iter()
                    .sum()),
                Basis::Mass => {
                    let rec: f64 =
                        self.iter().try_fold(0.0, |sum, (name, y)| {
                            let fluid = lib.get(name).ok_or_else(|| {
                                format!("Fluid '{}' not found in library", name)
                            })?;
                            Ok::<f64, String>(sum + y / fluid.mw())
                        })?;
                    if rec <= 0.0 {
                        return Err("invalid mw_mix".into());
                    }
                    Ok(1.0 / rec)
                }
            }
        }

        pub fn update_basis(
            &mut self,
            new_basis: Basis,
        ) -> Result<(), Box<dyn std::error::Error>> {
            if new_basis == self.basis {
                return Ok(());
            }
            let lib = library();
            let mw_mix = self.mw_mix()?;
            match new_basis {
                Basis::Mole => {
                    self.fluids = self
                        .iter()
                        .map(|(key, value)| {
                            let fluid = lib.get(key).expect("fluid not found");
                            (key.clone(), value * mw_mix / fluid.mw())
                        })
                        .collect();
                    Ok(())
                }
                Basis::Mass => {
                    self.fluids = self
                        .iter()
                        .map(|(key, value)| {
                            let fluid = lib.get(key).expect("fluid not found");
                            (key.clone(), value * fluid.mw() / mw_mix)
                        })
                        .collect();
                    Ok(())
                }
            }
        }
    }

    impl FluidProperties for Mixture {
        fn cp(&self, t: f64) -> Option<f64> {
            let lib = library();
            let cp: f64 = self
                .fluids
                .iter()
                .map(|(key, value)| {
                    let fluid = lib.get(key).expect("fluid not found");
                    value * fluid.cp(t).expect("error calculating cp")
                })
                .sum();
            match self.basis {
                Basis::Mole => Some(cp),
                Basis::Mass => {
                    Some(cp / self.mw_mix().expect("error calculating mw mix"))
                }
            }
        }

        // todo, need basis match pattern this only works with mole base
        fn cv(&self, t: f64) -> Option<f64> {
            self.cp(t).map(|x: f64| x - R_U)
        }

        fn h(&self, t: f64) -> Option<f64> {
            let lib = library();
            let h: f64 = self
                .fluids
                .iter()
                .map(|(key, value)| {
                    let fluid = lib.get(key).expect("fluid not found");
                    value * fluid.h(t).expect("error calculating enthalpy")
                })
                .sum();
            match self.basis {
                Basis::Mole => Some(h),
                Basis::Mass => {
                    Some(h / self.mw_mix().expect("error calculating mw mix"))
                }
            }
        }

        // todo, need basis match pattern this only works with mole base
        fn u(&self, t: f64) -> Option<f64> {
            self.h(t).map(|x: f64| x - R_U * t)
        }

        fn s(&self, t: f64) -> Option<f64> {
            let lib = library();
            let s: f64 = self
                .fluids
                .iter()
                .map(|(key, value)| {
                    let fluid = lib.get(key).expect("fluid not found");
                    value * fluid.s(t).expect("error calculating entropy")
                })
                .sum();
            match self.basis {
                Basis::Mole => Some(s),
                Basis::Mass => {
                    Some(s / self.mw_mix().expect("error calculating mw mix"))
                }
            }
        }

        // todo, need basis match pattern this only works with mole base
        fn g(&self, t: f64) -> Option<f64> {
            self.h(t).zip(self.s(t)).map(|(h, s)| h - t * s)
        }
    }
}

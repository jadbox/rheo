//! Data-driven exact-rational unit and dimension algebra.
//!
//! Every physical unit maps to a `(Dimension, Exact scale)` against its
//! canonical base unit using exact `BigRational` arithmetic. Incompatible
//! dimensions (such as length vs. mass, or USD vs. EUR) refuse. Arbitrary
//! countable/resource names (`protein`, `cpu`, `shift`, `wood`) become
//! `Dimension::Named` without per-domain code.

use crate::exact::{Exact, format_exact, parse};
use num_bigint::BigInt;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Dimension {
    Length,
    Mass,
    Volume,
    Time,
    Area,
    Energy,
    BoardMeasure,
    Digital,
    Currency(&'static str),
    Named(String),
}

impl fmt::Display for Dimension {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Length => write!(formatter, "length"),
            Self::Mass => write!(formatter, "mass"),
            Self::Volume => write!(formatter, "volume"),
            Self::Time => write!(formatter, "time"),
            Self::Area => write!(formatter, "area"),
            Self::Energy => write!(formatter, "energy"),
            Self::BoardMeasure => write!(formatter, "board measure"),
            Self::Digital => write!(formatter, "digital"),
            Self::Currency(code) => write!(formatter, "currency({code})"),
            Self::Named(name) => write!(formatter, "{name}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    pub name: String,
    pub dimension: Dimension,
    /// Exact multiplier from this unit into the dimension's canonical base.
    pub scale: Exact,
}

impl Unit {
    pub fn canonical_base(dimension: &Dimension) -> &'static str {
        match dimension {
            Dimension::Length => "m",
            Dimension::Mass => "g",
            Dimension::Volume => "ml",
            Dimension::Time => "s",
            Dimension::Area => "sq_m",
            Dimension::Energy => "cal",
            Dimension::BoardMeasure => "bf",
            Dimension::Digital => "b",
            Dimension::Currency("USD") => "usd",
            Dimension::Currency("EUR") => "eur",
            Dimension::Currency("GBP") => "gbp",
            Dimension::Currency(_) => "currency",
            Dimension::Named(_) => "unit",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quantity {
    pub value: Exact,
    pub unit: Unit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversion {
    pub from_value: String,
    pub from_unit: String,
    pub to_value: String,
    pub to_unit: String,
}

impl fmt::Display for Conversion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} {} = {} {}",
            self.from_value, self.from_unit, self.to_value, self.to_unit
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnitError {
    IncompatibleDimensions {
        left_unit: String,
        left_dim: Dimension,
        right_unit: String,
        right_dim: Dimension,
    },
    InvalidQuantity(String),
}

impl fmt::Display for UnitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IncompatibleDimensions {
                left_unit,
                left_dim,
                right_unit,
                right_dim,
            } => write!(
                formatter,
                "incompatible dimensions: `{left_unit}` ({left_dim}) vs `{right_unit}` ({right_dim})"
            ),
            Self::InvalidQuantity(text) => write!(formatter, "invalid quantity `{text}`"),
        }
    }
}

impl std::error::Error for UnitError {}

fn ratio(num: i128, den: i128) -> Exact {
    Exact::new(BigInt::from(num), BigInt::from(den))
}

/// Look up a physical or currency unit by surface token. Returns `None` for
/// domain-specific named resources (`protein`, `chair`, `cpu`, `wood`).
pub fn lookup_physical(surface: &str) -> Option<Unit> {
    let key = surface
        .trim()
        .trim_end_matches('.')
        .to_lowercase()
        .replace('-', " ");
    let key = key.split_whitespace().collect::<Vec<_>>().join(" ");

    let (name, dimension, scale) = match key.as_str() {
        // Length (base: meter, exact international definitions).
        "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" => {
            ("mm", Dimension::Length, ratio(1, 1_000))
        }
        "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" => {
            ("cm", Dimension::Length, ratio(1, 100))
        }
        "m" | "meter" | "meters" | "metre" | "metres" => ("m", Dimension::Length, ratio(1, 1)),
        "km" | "kilometer" | "kilometers" | "kilometre" | "kilometres" => {
            ("km", Dimension::Length, ratio(1_000, 1))
        }
        "in" | "inch" | "inches" | "\"" => ("inches", Dimension::Length, ratio(127, 5_000)),
        "ft" | "foot" | "feet" | "'" => ("feet", Dimension::Length, ratio(381, 1_250)),
        "yd" | "yard" | "yards" => ("yards", Dimension::Length, ratio(1_143, 1_250)),
        "mi" | "mile" | "miles" => ("miles", Dimension::Length, ratio(201_168, 125)),

        // Mass (base: gram, exact international avoirdupois pound).
        "mg" | "milligram" | "milligrams" => ("mg", Dimension::Mass, ratio(1, 1_000)),
        "g" | "gram" | "grams" => ("g", Dimension::Mass, ratio(1, 1)),
        "kg" | "kilogram" | "kilograms" => ("kg", Dimension::Mass, ratio(1_000, 1)),
        "tonne" | "tonnes" | "metric ton" | "metric tons" => {
            ("tonnes", Dimension::Mass, ratio(1_000_000, 1))
        }
        "oz" | "ounce" | "ounces" => ("ounces", Dimension::Mass, ratio(45_359_237, 1_600_000)),
        "lb" | "lbs" | "pound" | "pounds" => {
            ("pounds", Dimension::Mass, ratio(45_359_237, 100_000))
        }
        "ton" | "tons" => ("tons", Dimension::Mass, ratio(45_359_237 * 20, 1)),

        // Volume (base: milliliter, exact US gallon = 231 in^3 = 3785.411784 ml).
        "ml" | "milliliter" | "milliliters" | "millilitre" | "millilitres" => {
            ("ml", Dimension::Volume, ratio(1, 1))
        }
        "l" | "liter" | "liters" | "litre" | "litres" => {
            ("liters", Dimension::Volume, ratio(1_000, 1))
        }
        "tsp" | "teaspoon" | "teaspoons" => {
            ("tsp", Dimension::Volume, ratio(3_785_411_784, 768_000_000))
        }
        "tbsp" | "tablespoon" | "tablespoons" => {
            ("tbsp", Dimension::Volume, ratio(3_785_411_784, 256_000_000))
        }
        "fl oz" | "fluid ounce" | "fluid ounces" => (
            "fl_oz",
            Dimension::Volume,
            ratio(3_785_411_784, 128_000_000),
        ),
        "cup" | "cups" => ("cups", Dimension::Volume, ratio(3_785_411_784, 16_000_000)),
        "pt" | "pint" | "pints" => ("pints", Dimension::Volume, ratio(3_785_411_784, 8_000_000)),
        "qt" | "quart" | "quarts" => ("quarts", Dimension::Volume, ratio(3_785_411_784, 4_000_000)),
        "gal" | "gallon" | "gallons" => (
            "gallons",
            Dimension::Volume,
            ratio(3_785_411_784, 1_000_000),
        ),

        // Time (base: second).
        "ms" | "millisecond" | "milliseconds" => ("ms", Dimension::Time, ratio(1, 1_000)),
        "s" | "sec" | "secs" | "second" | "seconds" => ("seconds", Dimension::Time, ratio(1, 1)),
        "min" | "mins" | "minute" | "minutes" => ("minutes", Dimension::Time, ratio(60, 1)),
        "h" | "hr" | "hrs" | "hour" | "hours" => ("hours", Dimension::Time, ratio(3_600, 1)),
        "day" | "days" => ("days", Dimension::Time, ratio(86_400, 1)),
        "week" | "weeks" | "wk" | "wks" => ("weeks", Dimension::Time, ratio(604_800, 1)),

        // Area (base: square meter).
        "sq cm" | "cm2" | "square centimeter" | "square centimeters" => {
            ("sq_cm", Dimension::Area, ratio(1, 10_000))
        }
        "sq m" | "m2" | "square meter" | "square meters" => ("sq_m", Dimension::Area, ratio(1, 1)),
        "sq km" | "km2" | "square kilometer" | "square kilometers" => {
            ("sq_km", Dimension::Area, ratio(1_000_000, 1))
        }
        "ha" | "hectare" | "hectares" => ("hectares", Dimension::Area, ratio(10_000, 1)),
        "sq in" | "in2" | "square inch" | "square inches" => {
            ("sq_in", Dimension::Area, ratio(127 * 127, 5_000 * 5_000))
        }
        "sq ft" | "ft2" | "square foot" | "square feet" => {
            ("sq_ft", Dimension::Area, ratio(381 * 381, 1_250 * 1_250))
        }
        "sq yd" | "yd2" | "square yard" | "square yards" => (
            "sq_yd",
            Dimension::Area,
            ratio(1_143 * 1_143, 1_250 * 1_250),
        ),
        "acre" | "acres" => (
            "acres",
            Dimension::Area,
            ratio(43_560 * 381 * 381, 1_250 * 1_250),
        ),

        // Energy (base: calorie; 1 kcal = 1000 cal; 1 cal = 4.184 J).
        "cal" | "calorie" | "calories" => ("calories", Dimension::Energy, ratio(1, 1)),
        "kcal" | "kilocalorie" | "kilocalories" => ("kcal", Dimension::Energy, ratio(1_000, 1)),
        "j" | "joule" | "joules" => ("joules", Dimension::Energy, ratio(1_000, 4_184)),
        "kj" | "kilojoule" | "kilojoules" => ("kj", Dimension::Energy, ratio(1_000_000, 4_184)),
        "wh" | "watt hour" | "watt hours" => ("wh", Dimension::Energy, ratio(3_600_000, 4_184)),
        "kwh" | "kilowatt hour" | "kilowatt hours" => {
            ("kwh", Dimension::Energy, ratio(3_600_000_000, 4_184))
        }

        // Board measure (base: board foot = 144 cubic inches).
        "bf" | "bd ft" | "b.m" | "board foot" | "board feet" => {
            ("board_feet", Dimension::BoardMeasure, ratio(1, 1))
        }
        "cu in" | "cubic inch" | "cubic inches" => {
            ("cu_in", Dimension::BoardMeasure, ratio(1, 144))
        }
        "cu ft" | "cubic foot" | "cubic feet" => ("cu_ft", Dimension::BoardMeasure, ratio(12, 1)),

        // Digital storage (base: byte, decimal SI).
        "b" | "byte" | "bytes" => ("bytes", Dimension::Digital, ratio(1, 1)),
        "kb" | "kilobyte" | "kilobytes" => ("kb", Dimension::Digital, ratio(1_000, 1)),
        "mb" | "megabyte" | "megabytes" => ("mb", Dimension::Digital, ratio(1_000_000, 1)),
        "gb" | "gigabyte" | "gigabytes" => ("gb", Dimension::Digital, ratio(1_000_000_000, 1)),
        "tb" | "terabyte" | "terabytes" => ("tb", Dimension::Digital, ratio(1_000_000_000_000, 1)),

        // Currencies (distinct dimensions: never cross-convert without a rate).
        "$" | "usd" | "dollar" | "dollars" => ("USD", Dimension::Currency("USD"), ratio(1, 1)),
        "cent" | "cents" => ("cents", Dimension::Currency("USD"), ratio(1, 100)),
        "€" | "eur" | "euro" | "euros" => ("EUR", Dimension::Currency("EUR"), ratio(1, 1)),
        "£" | "gbp" => ("GBP", Dimension::Currency("GBP"), ratio(1, 1)),

        _ => return None,
    };

    Some(Unit {
        name: name.to_string(),
        dimension,
        scale,
    })
}

/// Resolve any unit: physical/currency if known, otherwise a canonical singular
/// named dimension.
pub fn resolve(surface: &str) -> Unit {
    if let Some(unit) = lookup_physical(surface) {
        return unit;
    }
    let name = singularize(surface);
    Unit {
        dimension: Dimension::Named(name.clone()),
        name,
        scale: ratio(1, 1),
    }
}

/// Canonical singular form for resource names (`chairs` -> `chair`,
/// `berries` -> `berry`, `boxes` -> `box`, `calories` -> `calorie`).
pub fn singularize(surface: &str) -> String {
    let clean: String = surface
        .trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("_");
    if clean.len() <= 3 {
        return clean;
    }
    if let Some(stem) = clean.strip_suffix("ies")
        && stem.len() >= 2
    {
        return format!("{stem}y");
    }
    if let Some(stem) = clean.strip_suffix("ves")
        && stem.len() >= 2
    {
        return format!("{stem}f");
    }
    if clean.ends_with("shes")
        || clean.ends_with("ches")
        || clean.ends_with("xes")
        || clean.ends_with("zes")
        || clean.ends_with("sses")
    {
        return clean[..clean.len() - 2].to_string();
    }
    if clean.ends_with('s') && !clean.ends_with("ss") && !clean.ends_with("us") {
        return clean[..clean.len() - 1].to_string();
    }
    clean
}

/// Exact rational conversion between two units of the same dimension.
/// Refuses on any dimensional mismatch.
pub fn convert(
    value: &Exact,
    from: &Unit,
    to: &Unit,
) -> Result<(Exact, Option<Conversion>), UnitError> {
    if from.dimension != to.dimension {
        return Err(UnitError::IncompatibleDimensions {
            left_unit: from.name.clone(),
            left_dim: from.dimension.clone(),
            right_unit: to.name.clone(),
            right_dim: to.dimension.clone(),
        });
    }
    if from.scale == to.scale {
        return Ok((value.clone(), None));
    }
    let converted = value * &from.scale / &to.scale;
    let record = Conversion {
        from_value: format_exact(value),
        from_unit: from.name.clone(),
        to_value: format_exact(&converted),
        to_unit: to.name.clone(),
    };
    Ok((converted, Some(record)))
}

/// Parse a quantity like `"12 feet"`, `"$40"`, `"30 inches"`, `"500 g"`, or
/// `"3 protein"`.
pub fn parse_quantity(input: &str) -> Result<Quantity, UnitError> {
    let text = input.trim();
    if text.is_empty() {
        return Err(UnitError::InvalidQuantity(input.to_string()));
    }
    if let Some(rest) = text.strip_prefix('$') {
        let value = parse(rest).map_err(|_| UnitError::InvalidQuantity(input.to_string()))?;
        return Ok(Quantity {
            value,
            unit: lookup_physical("$").expect("USD"),
        });
    }
    if let Some(rest) = text.strip_prefix('€') {
        let value = parse(rest).map_err(|_| UnitError::InvalidQuantity(input.to_string()))?;
        return Ok(Quantity {
            value,
            unit: lookup_physical("€").expect("EUR"),
        });
    }
    if let Some(rest) = text.strip_prefix('£') {
        let value = parse(rest).map_err(|_| UnitError::InvalidQuantity(input.to_string()))?;
        return Ok(Quantity {
            value,
            unit: lookup_physical("£").expect("GBP"),
        });
    }
    let mut split = text.splitn(2, char::is_whitespace);
    let number_str = split
        .next()
        .ok_or_else(|| UnitError::InvalidQuantity(input.to_string()))?;
    let unit_str = split
        .next()
        .map(str::trim)
        .filter(|unit| !unit.is_empty())
        .ok_or_else(|| UnitError::InvalidQuantity(input.to_string()))?;
    let value = parse(number_str).map_err(|_| UnitError::InvalidQuantity(input.to_string()))?;
    Ok(Quantity {
        value,
        unit: resolve(unit_str),
    })
}

/// Add or subtract two quantities with exact conversion into the finer unit.
pub fn combine(
    left: &Quantity,
    right: &Quantity,
    add: bool,
) -> Result<(Quantity, Option<Conversion>), UnitError> {
    if left.unit.dimension != right.unit.dimension {
        return Err(UnitError::IncompatibleDimensions {
            left_unit: left.unit.name.clone(),
            left_dim: left.unit.dimension.clone(),
            right_unit: right.unit.name.clone(),
            right_dim: right.unit.dimension.clone(),
        });
    }
    // Convert the coarser unit into the finer unit so integers stay exact
    // (`2 feet + 6 inches = 30 inches`, `2 kg + 500 g = 2500 g`).
    if left.unit.scale > right.unit.scale {
        let (converted, note) = convert(&left.value, &left.unit, &right.unit)?;
        let value = if add {
            converted + &right.value
        } else {
            converted - &right.value
        };
        Ok((
            Quantity {
                value,
                unit: right.unit.clone(),
            },
            note,
        ))
    } else {
        let (converted, note) = convert(&right.value, &right.unit, &left.unit)?;
        let value = if add {
            &left.value + converted
        } else {
            &left.value - converted
        };
        Ok((
            Quantity {
                value,
                unit: left.unit.clone(),
            },
            note,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_length_mass_time_and_board_measure() {
        let feet = lookup_physical("feet").unwrap();
        let inches = lookup_physical("inches").unwrap();
        let (val, conv) = convert(&parse("12").unwrap(), &feet, &inches).unwrap();
        assert_eq!(format_exact(&val), "144");
        assert_eq!(conv.unwrap().to_string(), "12 feet = 144 inches");

        let kg = lookup_physical("kg").unwrap();
        let g = lookup_physical("g").unwrap();
        let (val, _) = convert(&parse("2.5").unwrap(), &kg, &g).unwrap();
        assert_eq!(format_exact(&val), "2500");

        let hours = lookup_physical("hours").unwrap();
        let minutes = lookup_physical("minutes").unwrap();
        let (val, _) = convert(&parse("1.5").unwrap(), &hours, &minutes).unwrap();
        assert_eq!(format_exact(&val), "90");

        let cu_in = lookup_physical("cubic inches").unwrap();
        let bf = lookup_physical("board feet").unwrap();
        let (val, _) = convert(&parse("288").unwrap(), &cu_in, &bf).unwrap();
        assert_eq!(format_exact(&val), "2");
    }

    #[test]
    fn incompatible_dimensions_refuse() {
        let feet = lookup_physical("feet").unwrap();
        let pounds = lookup_physical("pounds").unwrap();
        assert!(matches!(
            convert(&parse("10").unwrap(), &feet, &pounds),
            Err(UnitError::IncompatibleDimensions { .. })
        ));

        let usd = lookup_physical("$").unwrap();
        let eur = lookup_physical("€").unwrap();
        assert!(matches!(
            convert(&parse("10").unwrap(), &usd, &eur),
            Err(UnitError::IncompatibleDimensions { .. })
        ));
    }

    #[test]
    fn combines_into_finer_unit() {
        let a = parse_quantity("2 feet").unwrap();
        let b = parse_quantity("6 inches").unwrap();
        let (sum, note) = combine(&a, &b, true).unwrap();
        assert_eq!(format_exact(&sum.value), "30");
        assert_eq!(sum.unit.name, "inches");
        assert_eq!(note.unwrap().to_string(), "2 feet = 24 inches");
    }

    #[test]
    fn singularizes_arbitrary_named_resources() {
        assert_eq!(
            resolve("chairs").dimension,
            Dimension::Named("chair".into())
        );
        assert_eq!(
            resolve("shelves").dimension,
            Dimension::Named("shelf".into())
        );
        assert_eq!(
            resolve("berries").dimension,
            Dimension::Named("berry".into())
        );
        assert_eq!(resolve("boxes").dimension, Dimension::Named("box".into()));
    }

    #[test]
    fn canonical_bases_are_stable() {
        assert_eq!(Unit::canonical_base(&Dimension::Length), "m");
        assert_eq!(Unit::canonical_base(&Dimension::Mass), "g");
        assert_eq!(
            Unit::canonical_base(&Dimension::Currency("AUD")),
            "currency"
        );
        assert_eq!(
            Unit::canonical_base(&Dimension::Named("bolt".to_string())),
            "unit"
        );
    }
}

use std::fmt::Display;

use rust_decimal::Decimal;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrderValue {
    Integer(i128),
    Decimal(Decimal),
}

impl OrderValue {
    /// The number, to compare an integer with a decimal.
    pub fn to_decimal(&self) -> Decimal {
        match self {
            OrderValue::Integer(i) => {
                Decimal::try_from_i128_with_scale(*i, 0).unwrap_or(if *i < 0 { Decimal::MIN } else { Decimal::MAX })
            },
            OrderValue::Decimal(d) => *d,
        }
    }
}

impl Display for OrderValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OrderValue::Integer(i) => write!(f, "{i}"),
            OrderValue::Decimal(d) => write!(f, "{d}"),
        }
    }
}

//! Amounts of money in the engine's English texts.
use fes_data::money::SILVER_PER_GOLD;
use std::fmt;

/// An amount of silver as a reader sees it: "1,600 gold", "50 gold 30 silver", "0 silver".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Money(pub i64);

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let amount = self.0.unsigned_abs();
        let per_gold = SILVER_PER_GOLD.unsigned_abs();
        let (gold, silver) = (amount / per_gold, amount % per_gold);
        if self.0 < 0 {
            f.write_str("-")?;
        }
        match (gold, silver) {
            (0, _) => write!(f, "{silver} silver"),
            (_, 0) => write!(f, "{} gold", grouped(gold)),
            _ => write!(f, "{} gold {silver} silver", grouped(gold)),
        }
    }
}

/// Thousands parted by commas.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::Money;

    #[test]
    fn an_amount_is_read_in_gold_and_silver() {
        for (amount, text) in [
            (0, "0 silver"),
            (30, "30 silver"),
            (99, "99 silver"),
            (100, "1 gold"),
            (5_030, "50 gold 30 silver"),
            (99_999, "999 gold 99 silver"),
            (160_000, "1,600 gold"),
            (123_456_789_005, "1,234,567,890 gold 5 silver"),
            (-250, "-2 gold 50 silver"),
            (i64::MIN, "-92,233,720,368,547,758 gold 8 silver"),
        ] {
            assert_eq!(Money(amount).to_string(), text);
        }
    }
}

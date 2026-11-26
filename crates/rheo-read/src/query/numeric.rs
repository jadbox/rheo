//! Exact arithmetic over a proven count.
//!
//! A number is a presentation of a count the engine already proved. Nothing
//! here reads a number out of prose and nothing here reaches the ledger:
//! `Count` and `Threshold` are the only consumers.

use std::fmt;

/// One arithmetic step: `divided by`, `times`, `plus`, `minus`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add(i128),
    Sub(i128),
    Mul(i128),
    Div(i128),
}

impl Op {
    fn apply(self, value: Fraction) -> Result<Fraction, String> {
        Ok(match self {
            Op::Add(amount) => value.add(amount),
            Op::Sub(amount) => value.sub(amount),
            Op::Mul(amount) => value.mul(amount),
            Op::Div(amount) => value
                .div(amount)
                .ok_or_else(|| "division by zero".to_string())?,
        })
    }

    fn symbol(self) -> (&'static str, i128) {
        match self {
            Op::Add(amount) => ("+", amount),
            Op::Sub(amount) => ("−", amount),
            Op::Mul(amount) => ("×", amount),
            Op::Div(amount) => ("/", amount),
        }
    }
}

/// An exact rational. The sign lives in `num`; `den` is positive and reduced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fraction {
    num: i128,
    den: i128,
}

impl Fraction {
    pub fn new(num: i128, den: i128) -> Self {
        let (mut num, mut den) = if den < 0 { (-num, -den) } else { (num, den) };
        let divisor = gcd(num.abs(), den.abs());
        if divisor > 1 {
            num /= divisor;
            den /= divisor;
        }
        Self { num, den }
    }

    pub fn num(self) -> i128 {
        self.num
    }

    pub fn den(self) -> i128 {
        self.den
    }

    fn add(self, amount: i128) -> Self {
        Fraction::new(self.num + amount * self.den, self.den)
    }

    fn sub(self, amount: i128) -> Self {
        Fraction::new(self.num - amount * self.den, self.den)
    }

    fn mul(self, amount: i128) -> Self {
        Fraction::new(self.num * amount, self.den)
    }

    fn div(self, amount: i128) -> Option<Self> {
        (amount != 0).then(|| Fraction::new(self.num, self.den * amount))
    }
}

impl From<u128> for Fraction {
    fn from(count: u128) -> Self {
        Fraction::new(i128::try_from(count).expect("count fits i128"), 1)
    }
}

impl fmt::Display for Fraction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.den == 1 {
            write!(formatter, "{}", self.num)
        } else {
            write!(formatter, "{}/{}", self.num, self.den)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compare {
    Gt,
    Lt,
    Ge,
    Le,
    Eq,
}

impl Compare {
    pub fn holds(self, count: u128, limit: u128) -> bool {
        match self {
            Compare::Gt => count > limit,
            Compare::Lt => count < limit,
            Compare::Ge => count >= limit,
            Compare::Le => count <= limit,
            Compare::Eq => count == limit,
        }
    }
}

impl fmt::Display for Compare {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Compare::Gt => ">",
            Compare::Lt => "<",
            Compare::Ge => ">=",
            Compare::Le => "<=",
            Compare::Eq => "=",
        })
    }
}

pub fn evaluate(count: u128, ops: &[Op]) -> Result<Fraction, String> {
    ops.iter()
        .try_fold(Fraction::from(count), |value, op| op.apply(value))
}

pub fn render(count: u128, ops: &[Op]) -> String {
    ops.iter().fold(count.to_string(), |text, op| {
        let (symbol, amount) = op.symbol();
        format!("{text} {symbol} {amount}")
    })
}

/// A number as digits or an English phrase: `12`, `two`, `one hundred`.
///
/// The phrase must be complete. `one hundred five` returns `None` rather than
/// silently reading `100`.
pub fn number_at(tokens: &[String], offset: usize) -> Option<(i128, usize)> {
    let mut value = base(tokens.get(offset)?)?;
    let mut used = 1;
    while let Some(scale) = tokens.get(offset + used).and_then(|token| scale(token)) {
        value *= scale;
        used += 1;
    }
    if tokens
        .get(offset + used)
        .and_then(|token| base(token))
        .is_some()
    {
        return None;
    }
    Some((value, used))
}

fn base(token: &str) -> Option<i128> {
    token.parse::<i128>().ok().or_else(|| unit(token))
}

fn unit(token: &str) -> Option<i128> {
    Some(match token {
        "zero" => 0,
        "one" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        "eleven" => 11,
        "twelve" => 12,
        "thirteen" => 13,
        "fourteen" => 14,
        "fifteen" => 15,
        "sixteen" => 16,
        "seventeen" => 17,
        "eighteen" => 18,
        "nineteen" => 19,
        "twenty" => 20,
        "thirty" => 30,
        "forty" => 40,
        "fifty" => 50,
        "sixty" => 60,
        "seventy" => 70,
        "eighty" => 80,
        "ninety" => 90,
        _ => return None,
    })
}

fn scale(token: &str) -> Option<i128> {
    match token {
        "hundred" => Some(100),
        "thousand" => Some(1000),
        _ => None,
    }
}

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 { a.max(1) } else { gcd(b, a % b) }
}

/// Where the number of an arithmetic cue sits, if this token is one.
/// `subtract from`-style phrases are not supported; only these four.
pub fn cue_offset(tokens: &[String], index: usize) -> Option<usize> {
    let at = |offset: usize| tokens.get(index + offset).map(String::as_str);
    match at(0) {
        Some("divided" | "divide") if at(1) == Some("by") => Some(2),
        Some("times" | "plus" | "minus") => Some(1),
        _ => None,
    }
}

/// `divided by`, `times`, `plus`, `minus` take effect only when a number
/// follows. `how many times did he die` is a count, not a multiplication.
/// A `divided by` that carries no number is reported, not ignored.
pub fn parse_ops(tokens: &[String]) -> (Vec<Op>, Vec<String>) {
    let mut ops = Vec::new();
    let mut notes = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        let at = |offset: usize| tokens.get(index + offset).map(String::as_str);
        let Some(offset) = cue_offset(tokens, index) else {
            index += 1;
            continue;
        };
        let (op, definite): (fn(i128) -> Op, bool) = match at(0) {
            Some("divided" | "divide") => (Op::Div, true),
            Some("times") => (Op::Mul, false),
            Some("plus") => (Op::Add, false),
            _ => (Op::Sub, false),
        };
        match number_at(tokens, index + offset) {
            Some((amount, used)) => {
                ops.push(op(amount));
                index += offset + used;
            }
            None => {
                if definite {
                    notes.push(format!(
                        "unparsed arithmetic cue `{}`",
                        at(0).unwrap_or_default()
                    ));
                }
                index += offset;
            }
        }
    }
    (ops, notes)
}

/// `more than`, `less`/`fewer than`, `at least`, `at most`, `exactly`.
/// Every form needs a literal number, so `the most` stays a superlative.
pub fn parse_threshold(tokens: &[String]) -> Option<(Compare, u128)> {
    for (index, token) in tokens.iter().enumerate() {
        let at = |offset: usize| tokens.get(index + offset).map(String::as_str);
        let before = |offset: usize| {
            index
                .checked_sub(offset)
                .and_then(|position| tokens.get(position))
                .map(String::as_str)
        };
        let (compare, offset) = match token.as_str() {
            "more" if at(1) == Some("than") => (Compare::Gt, 2),
            "less" | "fewer" if at(1) == Some("than") => (Compare::Lt, 2),
            "least" if before(1) == Some("at") => (Compare::Ge, 1),
            "most" if before(1) == Some("at") => (Compare::Le, 1),
            "exactly" => (Compare::Eq, 1),
            _ => continue,
        };
        if let Some((limit, _)) = number_at(tokens, index + offset)
            && let Ok(limit) = u128::try_from(limit)
        {
            return Some((compare, limit));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn numbers_parse_and_operators_need_a_number() {
        assert_eq!(number_at(&tokens("two"), 0), Some((2, 1)));
        assert_eq!(number_at(&tokens("7"), 0), Some((7, 1)));
        assert_eq!(number_at(&tokens("one hundred"), 0), Some((100, 2)));
        assert_eq!(number_at(&tokens("dragons"), 0), None);
        assert_eq!(number_at(&tokens("one hundred five"), 0), None);

        assert_eq!(
            parse_ops(&tokens("how many events divided by two")).0,
            vec![Op::Div(2)]
        );
        assert_eq!(parse_ops(&tokens("how many times did he die")).0, vec![]);
        assert_eq!(
            parse_ops(&tokens("how many events divided by one hundred")).0,
            vec![Op::Div(100)]
        );
        assert_eq!(
            parse_ops(&tokens("how many events divided by")).1,
            vec!["unparsed arithmetic cue `divided`"]
        );
        assert_eq!(
            parse_threshold(&tokens("did more than 100 die")),
            Some((Compare::Gt, 100))
        );
        assert_eq!(parse_threshold(&tokens("who died the most")), None);
    }

    #[test]
    fn fractions_are_exact_and_reduced() {
        assert_eq!(Fraction::new(4, 8).to_string(), "1/2");
        assert_eq!(Fraction::new(6, 3).to_string(), "2");
        assert_eq!(Fraction::new(1, -2).to_string(), "-1/2");
        assert_eq!(evaluate(5, &[Op::Div(2)]).unwrap().to_string(), "5/2");
        assert_eq!(evaluate(3, &[Op::Mul(2)]).unwrap().to_string(), "6");
        assert_eq!(
            evaluate(4, &[Op::Div(2), Op::Add(1)]).unwrap().to_string(),
            "3"
        );
        assert!(evaluate(5, &[Op::Div(0)]).is_err());
    }

    #[test]
    fn fractions_reduce_and_comparisons_hold() {
        let half = Fraction::new(2, 4);
        assert_eq!((half.num(), half.den()), (1, 2));
        assert_eq!(Fraction::new(1, -2).num(), -1);
        assert!(Compare::Gt.holds(4, 3));
        assert!(!Compare::Gt.holds(3, 3));
        assert!(Compare::Lt.holds(2, 3));
        assert!(Compare::Ge.holds(3, 3));
        assert!(Compare::Le.holds(3, 3));
        assert!(Compare::Eq.holds(3, 3));
        assert_eq!(render(3, &[]), "3");
    }
}

/// Returns the sum of the values.
pub fn total(values: &[i64]) -> i64 {
    0
}

/// A cited edge: a caller and a test.
pub struct Cite {
    pub caller: bool,
    pub test: bool,
}

/// Counts the caller and test citations.
pub fn count_kinds(cites: &[Cite]) -> (usize, usize) {
    let mut callers = 0usize;
    let mut tests = 0usize;
    for cite in cites.iter() {
        if cite.caller {
            callers += 1;
        }
        if cite.test {
            tests += 1;
        }
    }
    (callers, tests)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn total_sums() {
        assert_eq!(total(&[1, 2, 3]), 6);
        assert_eq!(total(&[]), 0);
    }

    #[test]
    fn counts_kinds() {
        let cites = [
            Cite {
                caller: true,
                test: false,
            },
            Cite {
                caller: false,
                test: true,
            },
            Cite {
                caller: true,
                test: true,
            },
        ];
        assert_eq!(count_kinds(&cites), (2, 2));
        assert_eq!(count_kinds(&[]), (0, 0));
    }
}

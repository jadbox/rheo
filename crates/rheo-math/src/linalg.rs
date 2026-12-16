//! Exact rational linear algebra over `Exact`.
//!
//! Matrices are small (at most 8x8). Every operation is exact Gaussian
//! elimination or an exact algebraic formula; no tolerance is used and a
//! singular or inconsistent system is a named error, never an approximate
//! answer.

use crate::exact::{Exact, MathError, format_exact, parse as parse_exact};
use num_traits::Zero;
use std::collections::BTreeMap;
use std::fmt;

pub type Matrix = Vec<Vec<Exact>>;

/// The declared matrix bound: 8 rows and 8 columns.
pub const MAX_DIMENSION: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinalgError {
    Empty,
    NonRectangular,
    DimensionMismatch(String),
    NonSquare,
    TooLarge { rows: usize, cols: usize },
    Singular,
    Math(MathError),
}

impl fmt::Display for LinalgError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(formatter, "empty matrix"),
            Self::NonRectangular => write!(formatter, "matrix rows have different lengths"),
            Self::DimensionMismatch(detail) => write!(formatter, "{detail}"),
            Self::NonSquare => write!(formatter, "matrix must be square"),
            Self::TooLarge { rows, cols } => write!(
                formatter,
                "matrix {rows}x{cols} exceeds the {MAX_DIMENSION}x{MAX_DIMENSION} bound"
            ),
            Self::Singular => write!(formatter, "matrix is singular"),
            Self::Math(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for LinalgError {}

impl From<MathError> for LinalgError {
    fn from(error: MathError) -> Self {
        Self::Math(error)
    }
}

/// Parse a matrix in bracket form, e.g. `[[1, 2], [3, 4]]`.
pub fn parse_matrix(text: &str) -> Result<Matrix, LinalgError> {
    let text = text.trim();
    let Some(inner) = text
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    else {
        return Err(LinalgError::NonRectangular);
    };
    let rows_text = split_top_level(inner);
    if rows_text.is_empty() {
        return Err(LinalgError::Empty);
    }
    let mut matrix = Vec::with_capacity(rows_text.len());
    for row in rows_text {
        let row = row.trim();
        let Some(inner) = row
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        else {
            return Err(LinalgError::NonRectangular);
        };
        let cells = split_top_level(inner);
        let mut parsed = Vec::with_capacity(cells.len());
        for cell in cells {
            parsed.push(parse_exact(cell.trim())?);
        }
        if parsed.is_empty() {
            return Err(LinalgError::Empty);
        }
        matrix.push(parsed);
    }
    validate(&matrix)?;
    Ok(matrix)
}

fn split_top_level(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (index, ch) in text.char_indices() {
        match ch {
            '[' => depth += 1,
            ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                let part = text[start..index].trim();
                if !part.is_empty() {
                    parts.push(part);
                }
                start = index + 1;
            }
            _ => {}
        }
    }
    let tail = text[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

/// Render a matrix in the same bracket form `parse_matrix` accepts.
pub fn format_matrix(matrix: &Matrix) -> String {
    let rows: Vec<String> = matrix
        .iter()
        .map(|row| {
            let cells: Vec<String> = row.iter().map(format_exact).collect();
            format!("[{}]", cells.join(", "))
        })
        .collect();
    format!("[{}]", rows.join(", "))
}

fn validate(matrix: &Matrix) -> Result<(), LinalgError> {
    if matrix.is_empty() || matrix.first().is_some_and(Vec::is_empty) {
        return Err(LinalgError::Empty);
    }
    let cols = matrix[0].len();
    if matrix.iter().any(|row| row.len() != cols) {
        return Err(LinalgError::NonRectangular);
    }
    if matrix.len() > MAX_DIMENSION || cols > MAX_DIMENSION {
        return Err(LinalgError::TooLarge {
            rows: matrix.len(),
            cols,
        });
    }
    Ok(())
}

fn zero() -> Exact {
    Exact::zero()
}

fn one() -> Exact {
    Exact::from_integer(1.into())
}

fn is_zero(value: &Exact) -> bool {
    value.is_zero()
}

/// Reduced row echelon form and the pivot column of each nonzero row.
pub fn rref(matrix: &Matrix) -> Result<(Matrix, Vec<usize>), LinalgError> {
    validate(matrix)?;
    let rows = matrix.len();
    let cols = matrix[0].len();
    let mut a = matrix.clone();
    let mut pivots = Vec::new();
    let mut pivot_row = 0usize;
    for col in 0..cols {
        if pivot_row >= rows {
            break;
        }
        let Some(found) = (pivot_row..rows).find(|&row| !is_zero(&a[row][col])) else {
            continue;
        };
        if found != pivot_row {
            a.swap(found, pivot_row);
        }
        let pivot = a[pivot_row][col].clone();
        for value in &mut a[pivot_row][col..] {
            *value = value.clone() / pivot.clone();
        }
        for row in 0..rows {
            if row == pivot_row {
                continue;
            }
            let factor = a[row][col].clone();
            if is_zero(&factor) {
                continue;
            }
            for c in col..cols {
                a[row][c] = a[row][c].clone() - factor.clone() * a[pivot_row][c].clone();
            }
        }
        pivots.push(col);
        pivot_row += 1;
    }
    Ok((a, pivots))
}

/// Exact determinant of a square matrix.
pub fn determinant(matrix: &Matrix) -> Result<Exact, LinalgError> {
    validate(matrix)?;
    let n = matrix.len();
    if matrix[0].len() != n {
        return Err(LinalgError::NonSquare);
    }
    let mut a = matrix.clone();
    let mut sign = one();
    let mut det = one();
    for col in 0..n {
        let Some(found) = (col..n).find(|&row| !is_zero(&a[row][col])) else {
            return Ok(zero());
        };
        if found != col {
            a.swap(found, col);
            sign = -sign;
        }
        let pivot = a[col][col].clone();
        det *= pivot.clone();
        for row in (col + 1)..n {
            let factor = a[row][col].clone() / pivot.clone();
            if is_zero(&factor) {
                continue;
            }
            for c in col..n {
                a[row][c] = a[row][c].clone() - factor.clone() * a[col][c].clone();
            }
        }
    }
    Ok(sign * det)
}

/// Exact rank: the number of nonzero rows in reduced row echelon form.
pub fn rank(matrix: &Matrix) -> Result<usize, LinalgError> {
    Ok(rref(matrix)?.1.len())
}

/// Exact inverse by Gauss-Jordan elimination.
pub fn inverse(matrix: &Matrix) -> Result<Matrix, LinalgError> {
    validate(matrix)?;
    let n = matrix.len();
    if matrix[0].len() != n {
        return Err(LinalgError::NonSquare);
    }
    let mut a = matrix.clone();
    let mut inv = vec![vec![zero(); n]; n];
    for (row, values) in inv.iter_mut().enumerate() {
        values[row] = one();
    }
    for col in 0..n {
        let Some(found) = (col..n).find(|&row| !is_zero(&a[row][col])) else {
            return Err(LinalgError::Singular);
        };
        if found != col {
            a.swap(found, col);
            inv.swap(found, col);
        }
        let pivot = a[col][col].clone();
        for c in 0..n {
            a[col][c] = a[col][c].clone() / pivot.clone();
            inv[col][c] = inv[col][c].clone() / pivot.clone();
        }
        for row in 0..n {
            if row == col {
                continue;
            }
            let factor = a[row][col].clone();
            if is_zero(&factor) {
                continue;
            }
            for c in 0..n {
                a[row][c] = a[row][c].clone() - factor.clone() * a[col][c].clone();
                inv[row][c] = inv[row][c].clone() - factor.clone() * inv[col][c].clone();
            }
        }
    }
    Ok(inv)
}

/// Exact matrix product `a * b`.
pub fn multiply(a: &Matrix, b: &Matrix) -> Result<Matrix, LinalgError> {
    validate(a)?;
    validate(b)?;
    if a[0].len() != b.len() {
        return Err(LinalgError::DimensionMismatch(format!(
            "cannot multiply {}x{} by {}x{}",
            a.len(),
            a[0].len(),
            b.len(),
            b[0].len()
        )));
    }
    let rows = a.len();
    let inner = a[0].len();
    let cols = b[0].len();
    let mut out = vec![vec![zero(); cols]; rows];
    for (i, out_row) in out.iter_mut().enumerate() {
        for (j, value) in out_row.iter_mut().enumerate() {
            let mut sum = zero();
            for k in 0..inner {
                sum += a[i][k].clone() * b[k][j].clone();
            }
            *value = sum;
        }
    }
    Ok(out)
}

/// Exact transpose.
pub fn transpose(matrix: &Matrix) -> Result<Matrix, LinalgError> {
    validate(matrix)?;
    let rows = matrix.len();
    let cols = matrix[0].len();
    let mut out = vec![vec![zero(); rows]; cols];
    for (i, row) in matrix.iter().enumerate() {
        for (j, value) in row.iter().enumerate() {
            out[j][i] = value.clone();
        }
    }
    Ok(out)
}

/// The exact solution set of `a x = b`, with the variable names in column order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Solve {
    Unique(Vec<Exact>),
    Underdetermined {
        determined: BTreeMap<String, Exact>,
        free: Vec<String>,
    },
    Inconsistent,
}

/// Solve `a x = b` exactly. A singular square system is not an error here:
/// it is `Underdetermined` or `Inconsistent`; the caller names which.
pub fn solve(a: &Matrix, b: &[Exact], variables: &[String]) -> Result<Solve, LinalgError> {
    validate(a)?;
    let rows = a.len();
    let cols = a[0].len();
    if rows != b.len() {
        return Err(LinalgError::DimensionMismatch(format!(
            "system has {rows} rows but {} right-hand values",
            b.len()
        )));
    }
    if cols != variables.len() {
        return Err(LinalgError::DimensionMismatch(format!(
            "system has {cols} columns but {} variable names",
            variables.len()
        )));
    }
    let mut augmented: Matrix = Vec::with_capacity(rows);
    for (i, row) in a.iter().enumerate() {
        let mut extended = row.clone();
        extended.push(b[i].clone());
        augmented.push(extended);
    }
    let (reduced, pivots) = rref(&augmented)?;
    for row in &reduced {
        if row[..cols].iter().all(is_zero) && !is_zero(&row[cols]) {
            return Ok(Solve::Inconsistent);
        }
    }
    // A pivot in the augmented column cannot occur after the inconsistency
    // check above; it would be an all-zero coefficient row with nonzero b.
    let pivots: Vec<usize> = pivots.into_iter().filter(|&col| col < cols).collect();
    if pivots.len() == cols {
        let mut values = vec![zero(); cols];
        for (row, &col) in pivots.iter().enumerate() {
            values[col] = reduced[row][cols].clone();
        }
        return Ok(Solve::Unique(values));
    }
    let free: Vec<String> = (0..cols)
        .filter(|col| !pivots.contains(col))
        .map(|col| variables[col].clone())
        .collect();
    let mut determined = BTreeMap::new();
    for (row, &col) in pivots.iter().enumerate() {
        let involves_free = (0..cols).any(|c| !pivots.contains(&c) && !is_zero(&reduced[row][c]));
        if !involves_free {
            determined.insert(variables[col].clone(), reduced[row][cols].clone());
        }
    }
    Ok(Solve::Underdetermined { determined, free })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matrix(text: &str) -> Matrix {
        parse_matrix(text).expect("matrix")
    }

    #[test]
    fn parses_formats_and_refuses_non_rectangular() {
        let m = matrix("[[1, 2], [3, 4]]");
        assert_eq!(format_matrix(&m), "[[1, 2], [3, 4]]");
        assert_eq!(
            parse_matrix("[[1, 2], [3]]"),
            Err(LinalgError::NonRectangular)
        );
        assert_eq!(parse_matrix("[]"), Err(LinalgError::Empty));
        assert!(parse_matrix("[[1, 0], [0, 1]]").is_ok());
        let big = format!(
            "[{}]",
            (0..MAX_DIMENSION + 1)
                .map(|_| "[1]".to_string())
                .collect::<Vec<_>>()
                .join(", ")
        );
        assert!(matches!(
            parse_matrix(&big),
            Err(LinalgError::TooLarge { .. })
        ));
    }

    #[test]
    fn determinant_rank_and_inverse_are_exact() {
        let m = matrix("[[1, 2], [3, 4]]");
        assert_eq!(determinant(&m).unwrap(), Exact::from_integer((-2).into()));
        assert_eq!(rank(&m).unwrap(), 2);
        assert_eq!(rank(&matrix("[[1, 2], [2, 4]]")).unwrap(), 1);
        let inv = inverse(&matrix("[[2, 0], [0, 4]]")).unwrap();
        assert_eq!(format_matrix(&inv), "[[0.5, 0], [0, 0.25]]");
        assert_eq!(
            inverse(&matrix("[[1, 2], [2, 4]]")),
            Err(LinalgError::Singular)
        );
    }

    #[test]
    fn product_transpose_and_dimension_checks() {
        let a = matrix("[[1, 2], [3, 4]]");
        let b = matrix("[[5, 6], [7, 8]]");
        assert_eq!(
            format_matrix(&multiply(&a, &b).unwrap()),
            "[[19, 22], [43, 50]]"
        );
        assert_eq!(format_matrix(&transpose(&a).unwrap()), "[[1, 3], [2, 4]]");
        assert!(multiply(&a, &matrix("[[1, 2, 3]]")).is_err());
        assert_eq!(
            determinant(&matrix("[[1, 2, 3]]")),
            Err(LinalgError::NonSquare)
        );
    }

    #[test]
    fn solve_distinguishes_unique_underdetermined_and_inconsistent() {
        let vars = vec!["x".to_string(), "y".to_string()];
        let a = matrix("[[1, 1], [1, -1]]");
        let b = vec![Exact::from_integer(5.into()), Exact::from_integer(1.into())];
        assert_eq!(
            solve(&a, &b, &vars).unwrap(),
            Solve::Unique(vec![
                Exact::from_integer(3.into()),
                Exact::from_integer(2.into())
            ])
        );
        let under = solve(&matrix("[[1, 1]]"), &[Exact::from_integer(5.into())], &vars).unwrap();
        match under {
            Solve::Underdetermined { determined, free } => {
                assert_eq!(determined.len(), 0);
                assert_eq!(free, vec!["y".to_string()]);
            }
            other => panic!("expected underdetermined, got {other:?}"),
        }
        let bad = solve(
            &matrix("[[1, 1], [2, 2]]"),
            &[Exact::from_integer(1.into()), Exact::from_integer(3.into())],
            &vars,
        )
        .unwrap();
        assert_eq!(bad, Solve::Inconsistent);
    }

    #[test]
    fn solve_reports_determined_coordinate_with_free_variable() {
        let vars = vec!["x".to_string(), "y".to_string()];
        let solved = solve(&matrix("[[1, 0]]"), &[Exact::from_integer(4.into())], &vars).unwrap();
        match solved {
            Solve::Underdetermined { determined, free } => {
                assert_eq!(determined.get("x"), Some(&Exact::from_integer(4.into())));
                assert_eq!(free, vec!["y".to_string()]);
            }
            other => panic!("expected underdetermined, got {other:?}"),
        }
    }
}

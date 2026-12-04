use crate::{Control, Error, allocate};
use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

impl Complex {
    pub const ZERO: Self = Self::real(0.0);
    pub const ONE: Self = Self::real(1.0);

    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    pub const fn real(value: f64) -> Self {
        Self::new(value, 0.0)
    }

    pub fn magnitude(self) -> f64 {
        self.re.hypot(self.im)
    }

    pub fn phase_degrees(self) -> f64 {
        self.im.atan2(self.re).to_degrees()
    }

    pub(crate) fn norm(self) -> f64 {
        self.re.abs().max(self.im.abs())
    }

    pub(crate) fn finite(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }

    fn divide(self, other: Self) -> Self {
        if other.im == 0.0 {
            return Self::new(self.re / other.re, self.im / other.re);
        }
        let scale = other.norm();
        let re = other.re / scale;
        let im = other.im / scale;
        let denominator = re * re + im * im;
        let a = self.re / scale;
        let b = self.im / scale;
        Self::new(
            (a * re + b * im) / denominator,
            (b * re - a * im) / denominator,
        )
    }
}

impl Add for Complex {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::new(self.re + other.re, self.im + other.im)
    }
}

impl Sub for Complex {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self::new(self.re - other.re, self.im - other.im)
    }
}

impl Neg for Complex {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.re, -self.im)
    }
}

impl Mul for Complex {
    type Output = Self;
    fn mul(self, other: Self) -> Self {
        Self::new(
            self.re * other.re - self.im * other.im,
            self.re * other.im + self.im * other.re,
        )
    }
}

impl AddAssign for Complex {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

impl SubAssign for Complex {
    fn sub_assign(&mut self, other: Self) {
        *self = *self - other;
    }
}

pub(crate) struct Factor {
    n: usize,
    original: Vec<Complex>,
    lu: Vec<Complex>,
    rows: Vec<usize>,
    row_scale: Vec<f64>,
    col_scale: Vec<f64>,
}

impl Factor {
    pub(crate) fn new(original: Vec<Complex>, n: usize, control: &Control) -> Result<Self, Error> {
        if original.iter().any(|value| !value.finite()) {
            return Err(Error::Numerical("nonfinite matrix stamp"));
        }
        let mut lu = allocate(original.len())?;
        lu.extend_from_slice(&original);
        let mut row_scale = Vec::with_capacity(n);
        for (index, row) in lu.chunks_exact_mut(n).enumerate() {
            let scale = row.iter().map(|value| value.norm()).fold(0.0, f64::max);
            if scale == 0.0 {
                return Err(Error::Singular { pivot: index });
            }
            for value in row {
                *value = value.divide(Complex::real(scale));
            }
            row_scale.push(scale);
        }
        let mut col_scale = Vec::with_capacity(n);
        for column in 0..n {
            let scale = (0..n)
                .map(|row| lu[row * n + column].norm())
                .fold(0.0, f64::max);
            if scale == 0.0 {
                return Err(Error::Singular { pivot: column });
            }
            for row in 0..n {
                let offset = row * n + column;
                lu[offset] = lu[offset].divide(Complex::real(scale));
            }
            col_scale.push(scale);
        }
        let mut rows: Vec<_> = (0..n).collect();
        for column in 0..n {
            control.check()?;
            let pivot = (column..n)
                .max_by(|a, b| {
                    lu[a * n + column]
                        .norm()
                        .total_cmp(&lu[b * n + column].norm())
                })
                .unwrap_or(column);
            if lu[pivot * n + column].norm() <= 16.0 * n as f64 * f64::EPSILON {
                return Err(Error::Singular { pivot: column });
            }
            rows.swap(column, pivot);
            for j in 0..n {
                lu.swap(column * n + j, pivot * n + j);
            }
            let (top, below) = lu.split_at_mut((column + 1) * n);
            let pivot_row = &top[column * n..];
            let diagonal = pivot_row[column];
            for row in below.chunks_exact_mut(n) {
                let factor = row[column].divide(diagonal);
                row[column] = factor;
                if factor != Complex::ZERO {
                    for (entry, &pivot_value) in
                        row[column + 1..].iter_mut().zip(&pivot_row[column + 1..])
                    {
                        *entry -= factor * pivot_value;
                    }
                }
            }
        }
        if lu.iter().any(|value| !value.finite()) {
            return Err(Error::Numerical("nonfinite factorization"));
        }
        Ok(Self {
            n,
            original,
            lu,
            rows,
            row_scale,
            col_scale,
        })
    }

    pub(crate) fn solve(&self, rhs: &[Complex], output: &mut [Complex]) -> Result<(), Error> {
        if rhs.iter().any(|value| !value.finite()) {
            return Err(Error::Numerical("nonfinite excitation"));
        }
        let n = self.n;
        for index in 0..n {
            let mut value =
                rhs[self.rows[index]].divide(Complex::real(self.row_scale[self.rows[index]]));
            for (&coefficient, &previous) in self.lu[index * n..index * n + index]
                .iter()
                .zip(&output[..index])
            {
                value -= coefficient * previous;
            }
            output[index] = value;
        }
        for index in (0..n).rev() {
            let mut value = output[index];
            for (&coefficient, &previous) in self.lu[index * n + index + 1..(index + 1) * n]
                .iter()
                .zip(&output[index + 1..])
            {
                value -= coefficient * previous;
            }
            output[index] = value.divide(self.lu[index * n + index]);
        }
        for (value, &scale) in output.iter_mut().zip(&self.col_scale) {
            *value = value.divide(Complex::real(scale));
            if !value.finite() || !value.magnitude().is_finite() {
                return Err(Error::Numerical("nonfinite solution"));
            }
        }
        for (row, &expected) in self.original.chunks_exact(n).zip(rhs) {
            let mut residual = -expected;
            let mut denominator = expected.norm();
            for (&coefficient, &value) in row.iter().zip(output.iter()) {
                let term = coefficient * value;
                residual += term;
                denominator += term.norm();
            }
            if !residual.finite() || !denominator.is_finite() {
                return Err(Error::Numerical("nonfinite residual"));
            }
            if residual.norm() > denominator * 1e-10 + f64::MIN_POSITIVE {
                return Err(Error::Numerical("componentwise residual exceeds tolerance"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factor_reuses_row_pivot_for_multiple_excitations() {
        let real = Complex::real;
        let control = Control::default();
        let factor = Factor::new(
            vec![real(0.0), real(2.0), real(1.0), real(4.0)],
            2,
            &control,
        )
        .unwrap();
        let mut state = [Complex::ZERO; 2];
        factor.solve(&[real(8.0), real(19.0)], &mut state).unwrap();
        assert_eq!(state, [real(3.0), real(4.0)]);
        factor.solve(&[real(-4.0), real(-6.0)], &mut state).unwrap();
        assert_eq!(state, [real(2.0), real(-2.0)]);
    }

    #[test]
    fn finite_matrix_and_rhs_are_enforced() {
        let real = Complex::real;
        let control = Control::default();
        assert!(matches!(
            Factor::new(vec![real(f64::NAN)], 1, &control),
            Err(Error::Numerical(_))
        ));
        assert!(matches!(
            Factor::new(vec![Complex::ZERO], 1, &control),
            Err(Error::Singular { .. })
        ));
        let factor = Factor::new(vec![Complex::ONE], 1, &control).unwrap();
        assert!(matches!(
            factor.solve(&[real(f64::INFINITY)], &mut [Complex::ZERO]),
            Err(Error::Numerical(_))
        ));
    }

    #[test]
    fn checks_residual_against_unscaled_equations() {
        let real = Complex::real;
        let control = Control::default();
        let mut factor = Factor::new(vec![real(2.0)], 1, &control).unwrap();
        factor.original[0] = real(3.0);
        assert_eq!(
            factor.solve(&[real(1.0)], &mut [Complex::ZERO]),
            Err(Error::Numerical("componentwise residual exceeds tolerance"))
        );
    }
}

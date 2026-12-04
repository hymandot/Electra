mod analysis;
mod diagnostic;
mod model;
mod numeric;

pub use analysis::{Analysis, Control, ResultSet, Scale, Trace, simulate};
pub use diagnostic::{Diagnostic, DiagnosticCode, diagnose, diagnose_with_control};
pub use model::{Circuit, Component, Device, Error, Limits, Source, Step, read_number};
pub use numeric::Complex;
mod tolerance;
pub use tolerance::{
    Evidence, Interval, Measurement, Sensitivity, Statistics, ToleranceMethod, Verdict,
    Verification, Witness, verify,
};

pub(crate) fn allocate<T>(capacity: usize) -> Result<Vec<T>, Error> {
    let mut buffer = Vec::new();
    buffer
        .try_reserve_exact(capacity)
        .map_err(|_| Error::Limit("insufficient memory for requested analysis"))?;
    Ok(buffer)
}

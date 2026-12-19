/// Extension trait to collect the error of a [Result] and continue with an [Option].
pub trait ReportExt<T, E> {
    /// Push the error (if any) into `errors` and return the success value (if any).
    fn ok_or_report(self, errors: &mut Vec<E>) -> Option<T>;
}

impl<T, E> ReportExt<T, E> for Result<T, E> {
    fn ok_or_report(self, errors: &mut Vec<E>) -> Option<T> {
        self.map_err(|e| errors.push(e)).ok()
    }
}

/// Extension trait to collect a list of errors of a [Result] and continue with an [Option].
pub trait ExtendErrorsExt<T, E> {
    /// Extend `errors` with the errors (if any) and return the success value (if any).
    fn ok_or_extend(self, errors: &mut Vec<E>) -> Option<T>;
}

impl<T, E> ExtendErrorsExt<T, E> for Result<T, Vec<E>> {
    fn ok_or_extend(self, errors: &mut Vec<E>) -> Option<T> {
        self.map_err(|mut e| errors.append(&mut e)).ok()
    }
}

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

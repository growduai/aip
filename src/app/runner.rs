pub(super) use aip_runtime::{command, run};
impl From<aip_runtime::RunError> for crate::error::AipError {
    fn from(e: aip_runtime::RunError) -> Self {
        use aip_runtime::RunError::*;
        match e {
            Busy(s) => Self::Busy(s),
            Usage(s) => Self::Usage(s),
            PolicyDenied(s) => Self::PolicyDenied(s),
            Io(e) => Self::Io(e),
        }
    }
}

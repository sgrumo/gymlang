//! The data model of the specification.

pub(crate) mod file;
pub(crate) mod progress;
pub(crate) mod set;
pub(crate) mod timed;
pub(crate) mod total_load;
pub(crate) mod trend;

/// For `skip_serializing_if`, which passes the field by reference.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde requires this signature"
)]
const fn is_false(value: &bool) -> bool {
    !*value
}

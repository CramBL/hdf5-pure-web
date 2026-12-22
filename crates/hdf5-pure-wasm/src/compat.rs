//! API differences between the newest hdf5-pure release and its `main` branch.
//! The `next` feature selects `main`. Put code that must differ between them in the matching
//! module below, and delete it once a release catches up. Both are empty while they agree.

#[cfg(not(feature = "next"))]
mod imp {}

#[cfg(feature = "next")]
mod imp {}

#[allow(unused_imports)]
pub use imp::*;

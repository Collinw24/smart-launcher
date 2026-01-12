//! Search providers for different modules.
//!
//! Each provider implements SearchProvider to participate in launcher search.

mod core;
mod leasing;
mod parking;

pub use self::core::CoreSearchProvider;
pub use leasing::LeasingSearchProvider;
pub use parking::ParkingSearchProvider;

//! Searchable implementations for core entities.
//!
//! Provides `Searchable` trait implementations for common entity types.

mod units;
mod persons;
mod vehicles;
mod passes;
mod prospects;
mod leases;

pub use units::SearchableUnit;
pub use persons::SearchablePerson;
pub use vehicles::SearchableVehicle;
pub use passes::SearchablePass;
pub use prospects::SearchableProspect;
pub use leases::SearchableLease;

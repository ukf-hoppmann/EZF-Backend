/// Defines internal data structures and enumerations for the MolgenDB plugin.
///
/// This module exposes submodules for managing database schemes, patients, processes, and users.
/// It also defines two key enumerations used throughout the database layer:
///
/// - `KindOfFieldType`: Represents the various data types that can be stored in database fields.
/// - `KindOfOptionType`: Represents configuration options for field behavior and constraints.
///
/// Both enumerations implement `Display` and `FromStr` traits via the `impl_enum_display_from_str!` macro,
/// allowing for convenient string conversions.
pub(crate) mod Scheme;

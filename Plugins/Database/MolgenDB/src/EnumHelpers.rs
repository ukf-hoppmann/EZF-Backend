/// A macro that implements `Display` and `FromStr` traits for an enum.
///
/// # Overview
/// This macro automatically derives string conversion functionality for enums,
/// allowing seamless conversion between enum variants and their string representations.
///
/// # Implementations
/// - **Display**: Converts enum variants to their string names (variant identifiers)
/// - **FromStr**: Parses strings into enum variants with case-insensitive matching
///
/// # Syntax
/// ```ignore
/// impl_enum_display_from_str!(EnumName { Variant1, Variant2, Variant3 });
/// ```
///
/// # Arguments
/// - `$enum_name`: The name of the enum to implement traits for
/// - `$variant`: Comma-separated list of enum variant names (supports trailing comma)
///
/// # Example
/// ```ignore
/// enum Color { Red, Green, Blue }
/// impl_enum_display_from_str!(Color { Red, Green, Blue });
///
/// // Now you can use:
/// let color = Color::Red;
/// println!("{}", color); // Output: Red
///
/// let parsed: Color = "red".parse()?; // Case-insensitive
/// assert_eq!(parsed, Color::Red);
/// ```
///
/// # Details
/// - String matching is **case-insensitive** for `FromStr`
/// - Display output uses exact variant names
/// - Returns a `String` error message if parsing fails
#[macro_export]
macro_rules! impl_enum_display_from_str {
    ($enum_name:ident { $($variant:ident),+ $(,)? }) => {
        impl std::fmt::Display for $enum_name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                match self {
                    $(Self::$variant => f.write_str(stringify!($variant)),)+
                }
            }
        }

        impl std::str::FromStr for $enum_name {
            type Err = String;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                $(
                    if value.eq_ignore_ascii_case(stringify!($variant)) {
                        return Ok(Self::$variant);
                    }
                )+

                Err(format!(
                    "Invalid {} value: {}",
                    stringify!($enum_name),
                    value,
                ))
            }
        }
    };
}

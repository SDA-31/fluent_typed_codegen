mod catalog;
#[cfg(feature = "build")]
mod locales;

pub use catalog::CatalogConfig;
#[cfg(feature = "build")]
pub(crate) use catalog::string_field;
#[cfg(feature = "build")]
pub(crate) use locales::{Inheritance, LocaleSettings, identifier, locale_settings};

#[cfg(all(test, feature = "build"))]
#[path = "tests/configuration.rs"]
mod tests;

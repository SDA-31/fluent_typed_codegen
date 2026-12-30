mod source;

pub use source::{LocalizationManifest, PathOrigin};

#[cfg(test)]
#[path = "tests/manifest.rs"]
mod tests;

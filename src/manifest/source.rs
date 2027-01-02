//! Immutable source contracts, independent of any engine or loader.
use crate::{CatalogConfig, ConfigError, ConfigField, ManifestError, PathError, paths};
use std::{
	borrow::Cow,
	collections::HashMap,
	fs,
	path::{Path, PathBuf},
	sync::{Arc, LazyLock, OnceLock},
};

type EmbeddedModules = &'static [(&'static str, &'static str, &'static [u8])];
type EmbeddedIndex = HashMap<&'static str, HashMap<&'static str, &'static [u8]>>;

/// How an integration should interpret a manifest's original file path.
///
/// This metadata leaves the path and direct filesystem reads unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathOrigin {
	/// Relative to the consuming Cargo package. A loader can map this path to its asset root.
	Package,
	/// Supplied by the application in the loader's own address space.
	Explicit,
}

/// Describes where to read a catalog's Fluent files.
///
/// A manifest stores [`CatalogConfig`] and either a file location or embedded
/// bytes. Creating a manifest leaves the FTL unparsed. Call the generated
/// `from_manifest` constructor to load a language or an individual module.
///
/// # Choose a source
///
/// - **Embedded.** In a generated module named `texts`, call
///   `texts::embed_manifest!()` for all modules. With `runtime` enabled,
///   [`crate::translations!`] shows how to select just one module.
///   Inspect the result with [`Self::embedded_modules`].
/// - **On disk.** Use `texts::manifest()` for the layout selected at build time.
///   Supply complete FTL files for each requested module. To change the
///   location, use [`Self::from_config`] with your own configuration.
/// - **Runtime TOML.** Enable `manifest` to read an installed TOML file with
///   `from_file` or to parse TOML text with `parse`.
/// - **Framework adapters.** Use [`Self::from_package`] for a path relative to
///   the Cargo package. Inspect [`Self::path_origin`] before mapping the path.
/// - **Custom storage.** Use [`Self::config`] and [`Self::file_path`] to
///   locate resources, then pass their bytes to the generated module's `new`.
///
/// Use [`Self::read`] or [`Self::read_modules`] to inspect the bytes directly.
/// The manifest does not cache parsed translations.
#[derive(Clone, Debug)]
pub struct LocalizationManifest {
	source: Source,
}

#[derive(Clone, Debug)]
enum Source {
	File {
		path: PathBuf,
		origin: PathOrigin,
		config: CatalogConfig,
	},
	Embedded {
		config: CatalogConfig,
		modules: EmbeddedModules,
		index: Arc<OnceLock<EmbeddedIndex>>,
	},
	StaticEmbedded {
		config: &'static LazyLock<CatalogConfig>,
		modules: EmbeddedModules,
	},
}

impl LocalizationManifest {
	/// Read `localization.toml` and retain its path for later module reads.
	///
	/// Relative paths use the process's current directory. Pass the path
	/// where you installed the manifest. The build-time Cargo setting only
	/// locates the input to the generator.
	///
	/// # Example
	///
	/// From the application directory, use [`Self::read`] to read only the Spanish HUD.
	///
	/// ```no_run
	/// use fluent_typed_codegen::{LocalizationManifest, ManifestError};
	///
	/// fn main() -> Result<(), ManifestError> {
	///     let manifest = LocalizationManifest::from_file(
	///         "assets/localizations/localization.toml",
	///     )?;
	///     let hud = manifest.read("es", "presentation/hud.ftl")?;
	///     assert!(!hud.is_empty());
	///     Ok(())
	/// }
	/// ```
	///
	/// # Errors
	///
	/// Returns [`ManifestError`] if the TOML file cannot be read or parsed.
	/// Errors in individual FTL files surface when you load those files.
	#[cfg(feature = "manifest")]
	pub fn from_file(path: impl AsRef<Path>) -> Result<Self, ManifestError> {
		let path = path.as_ref();
		let source = fs::read_to_string(path).map_err(|source| ManifestError::Io {
			path: path.into(),
			source,
		})?;
		Self::parse(&source, path)
	}

	/// Parse already obtained TOML with an explicit origin, without filesystem I/O.
	///
	/// The origin identifies the TOML file. It is retained verbatim, so an engine
	/// integration can interpret its own virtual address and avoid filesystem reads.
	///
	/// # Errors
	/// Returns TOML or configuration diagnostics.
	#[cfg(feature = "manifest")]
	pub fn parse(source: &str, origin: impl Into<PathBuf>) -> Result<Self, ManifestError> {
		let config =
			CatalogConfig::parse(source).map_err(|source| ManifestError::Config { source })?;
		Ok(Self::from_config(config, origin))
	}

	/// Describe a source without reading files.
	///
	/// Pass the location of the TOML file as `origin`. Relative paths resolve
	/// from its parent directory. For a virtual address, use your own loader.
	pub fn from_config(config: CatalogConfig, origin: impl Into<PathBuf>) -> Self {
		Self::file(config, origin.into(), PathOrigin::Explicit)
	}

	/// Describe a manifest at a Cargo package-relative path, without reading files.
	///
	/// Use this in generated adapters to let the host map the translation directory
	/// to its asset root. Use [`Self::from_config`] for an application-supplied address.
	///
	/// # Errors
	/// The path must be a portable, package-relative path ending in `.toml`,
	/// as in Cargo metadata. A shared catalog may use `..`.
	///
	/// ```
	/// use fluent_typed_codegen::{CatalogConfig, LocalizationManifest, PathOrigin};
	///
	/// let config = CatalogConfig {
	///     translations_directory: ".".into(),
	///     source_language: "en".into(),
	///     default_language: "en".into(),
	/// };
	/// let manifest = LocalizationManifest::from_package(config, "assets/ui/localization.toml")?;
	/// assert_eq!(manifest.path_origin(), Some(PathOrigin::Package));
	/// # Ok::<(), fluent_typed_codegen::ConfigError>(())
	/// ```
	pub fn from_package(
		config: CatalogConfig,
		path: impl Into<PathBuf>,
	) -> Result<Self, ConfigError> {
		let path = path.into();
		paths::validate_catalog(&path)?;

		Ok(Self::file(config, path, PathOrigin::Package))
	}

	fn file(config: CatalogConfig, path: PathBuf, origin: PathOrigin) -> Self {
		Self {
			source: Source::File {
				path,
				origin,
				config,
			},
		}
	}

	/// Origin of [`Self::file_path`], or `None` for embedded translations.
	pub fn path_origin(&self) -> Option<PathOrigin> {
		match &self.source {
			Source::File { origin, .. } => Some(*origin),
			_ => None,
		}
	}

	/// Original manifest location, or `None` for embedded translations.
	/// See [`Self::path_origin`] to interpret the path.
	pub fn file_path(&self) -> Option<&Path> {
		match &self.source {
			Source::File { path, .. } => Some(path),
			_ => None,
		}
	}

	/// Explicitly embedded entries, for inspection or host-owned loading.
	pub fn embedded_modules(&self) -> Option<EmbeddedModules> {
		match &self.source {
			Source::Embedded { modules, .. } | Source::StaticEmbedded { modules, .. } => {
				Some(*modules)
			}
			_ => None,
		}
	}

	/// Configuration describing the source, independent of loaded modules.
	pub fn config(&self) -> &CatalogConfig {
		match &self.source {
			Source::File { config, .. } | Source::Embedded { config, .. } => config,
			Source::StaticEmbedded { config, .. } => config,
		}
	}

	/// Obtain one readable FTL module without parsing it or reading any siblings.
	///
	/// File data is owned; embedded data is borrowed. Locale and module are logical
	/// paths, not storage addresses. Engine integrations should use their own I/O.
	/// Generated embedded constants use sorted static entries directly, without
	/// allocating an index. Their configuration is initialized once on `config()`.
	/// Expression-based embedding indexes entry metadata on its first read; clones
	/// share that index. Neither path copies or parses the embedded FTL payloads.
	///
	/// # Errors
	/// Rejects invalid paths, missing embedded entries and I/O failures.
	pub fn read(&self, locale: &str, path: &str) -> Result<Cow<'_, [u8]>, ManifestError> {
		validate_request(locale, path)?;

		match &self.source {
			Source::File {
				path: origin,
				config,
				..
			} => {
				if origin.to_string_lossy().contains("://") {
					return Err(ManifestError::RequiresLoader {
						origin: origin.clone(),
					});
				}

				paths::validate_relative(
					&config.translations_directory,
					ConfigField::TranslationsDirectory,
				)
				.map_err(|source| ManifestError::Config { source })?;

				let path = origin
					.parent()
					.unwrap_or_else(|| Path::new(""))
					.join(&config.translations_directory)
					.join(locale)
					.join(path);
				fs::read(&path)
					.map(Cow::Owned)
					.map_err(|source| ManifestError::Io { path, source })
			}
			Source::Embedded { modules, index, .. } => index
				.get_or_init(|| {
					let mut index = EmbeddedIndex::new();

					for &(language, module, bytes) in *modules {
						index
							.entry(language)
							.or_default()
							.entry(module)
							.or_insert(bytes);
					}

					index
				})
				.get(locale)
				.and_then(|modules| modules.get(path))
				.map(|bytes| Cow::Borrowed(*bytes))
				.ok_or_else(|| ManifestError::MissingModule {
					locale: locale.into(),
					path: path.into(),
				}),
			Source::StaticEmbedded { modules, .. } => modules
				.binary_search_by(|&(language, module, _)| (language, module).cmp(&(locale, path)))
				.map(|index| Cow::Borrowed(modules[index].2))
				.map_err(|_| ManifestError::MissingModule {
					locale: locale.into(),
					path: path.into(),
				}),
		}
	}

	/// Read exactly the requested paths, preserving their order for inspection.
	///
	/// # Errors
	/// Returns the first requested module's source error.
	#[allow(clippy::type_complexity)]
	pub fn read_modules(
		&self,
		locale: &str,
		paths: &[&str],
	) -> Result<Vec<(String, Cow<'_, [u8]>)>, ManifestError> {
		paths
			.iter()
			.map(|path| self.read(locale, path).map(|bytes| ((*path).into(), bytes)))
			.collect()
	}

	/// Construct the explicitly expanded build recipe without parsing TOML or FTL.
	#[doc(hidden)]
	pub fn __embedded(recipe: (&'static str, &'static str, &'static str, EmbeddedModules)) -> Self {
		let (source_language, default_language, directory, modules) = recipe;
		let config = CatalogConfig {
			source_language: source_language.into(),
			default_language: default_language.into(),
			translations_directory: directory.into(),
		};
		Self {
			source: Source::Embedded {
				config,
				modules,
				index: Arc::new(OnceLock::new()),
			},
		}
	}

	/// Construct a generated constant from unique entries sorted by locale and path.
	/// Configuration metadata is shared across uses; no runtime lookup index is kept.
	#[doc(hidden)]
	pub const fn __embedded_static(
		modules: EmbeddedModules,
		config: &'static LazyLock<CatalogConfig>,
	) -> Self {
		Self {
			source: Source::StaticEmbedded { config, modules },
		}
	}
}

fn validate_request(locale: &str, path: &str) -> Result<(), ManifestError> {
	paths::validate_relative(Path::new(locale), ConfigField::Locale)
		.map_err(|source| ManifestError::Config { source })?;
	paths::validate_relative(Path::new(path), ConfigField::Module)
		.map_err(|source| ManifestError::Config { source })?;

	if locale == "." || locale.contains('/') {
		return Err(ManifestError::Config {
			source: ConfigError::InvalidPath {
				field: ConfigField::Locale,
				path: locale.into(),
				reason: PathError::ExpectedLocaleComponent,
			},
		});
	}

	if !path.ends_with(".ftl") {
		return Err(ManifestError::Config {
			source: ConfigError::InvalidPath {
				field: ConfigField::Module,
				path: path.into(),
				reason: PathError::ExpectedFtl,
			},
		});
	}

	Ok(())
}

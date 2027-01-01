impl Group {
	/// Validate and load a complete scope from logical path/FTL pairs.
	///
	/// Input order does not matter. No filesystem access is performed and no input
	/// buffers are retained. Supply one coherent revision of all modules in this
	/// subtree, with paths relative to the language root.
	///
	/// # Errors
	/// Rejects missing, duplicate or unknown paths and incompatible Fluent contracts.
	pub fn from_modules(
		locale: Locale,
		modules: &[(&str, &str)],
	) -> ::std::result::Result<Self, LoadError> {
		let sources = Self::__sources(modules, ::std::option::Option::Some(locale))?;
		Self::__external(locale, &sources, true)
	}

	/// Load a complete scope without checking the generated message contract.
	///
	/// This is a safe Rust method. UTF-8, Fluent parsing and the complete module
	/// inventory are still required. Missing messages or incompatible arguments can
	/// cause upstream accessors to panic or fail to format correctly later.
	///
	/// # Errors
	/// Rejects missing, duplicate or unknown paths and invalid Fluent syntax.
	pub fn from_modules_unchecked(
		locale: Locale,
		modules: &[(&str, &str)],
	) -> ::std::result::Result<Self, LoadError> {
		let sources = Self::__sources(modules, ::std::option::Option::Some(locale))?;
		Self::__external(locale, &sources, false)
	}

	/// Check the complete module inventory and contracts without retaining a catalog.
	///
	/// Parsing uses temporary allocations. Calling a constructor afterwards parses
	/// again; normal checked loading does not require this separate call.
	///
	/// # Errors
	/// Rejects missing, duplicate or unknown paths and incompatible Fluent contracts.
	pub fn validate_modules(modules: &[(&str, &str)]) -> ::std::result::Result<(), LoadError> {
		let sources = Self::__sources(modules, ::std::option::Option::None)?;
		Self::__validate(&sources)
	}

	/// Read and validate this subtree from an explicit manifest.
	///
	/// File manifests perform synchronous I/O here. Embedded manifests borrow their
	/// static bytes. The resulting catalog owns its parsed resources in both cases.
	///
	/// # Errors
	/// Returns source, UTF-8, inventory or message-contract diagnostics.
	pub fn from_manifest(
		locale: Locale,
		manifest: &LocalizationManifest,
	) -> ::std::result::Result<Self, LoadError> {
		let bytes = manifest.read_modules(locale.as_ref(), Self::__PATHS)?;

		for (path, bytes) in &bytes {
			::std::str::from_utf8(bytes).map_err(|error| LoadError::Module {
				locale: ::std::option::Option::Some(locale),
				path: path.clone(),
				source: __fluent_codegen::ModuleLoadError::Utf8(error),
			})?;
		}

		let mut sources = bytes.into_iter().collect();
		Self::__from_buffers(locale, &mut sources, true)
	}

	fn __sources<'a>(
		modules: &'a [(&'a str, &'a str)],
		locale: ::std::option::Option<Locale>,
	) -> ::std::result::Result<::std::collections::BTreeMap<&'a str, &'a str>, LoadError> {
		let mut sources = ::std::collections::BTreeMap::new();

		for &(path, source) in modules {
			if Self::__PATHS.binary_search(&path).is_err() {
				return ::std::result::Result::Err(LoadError::UnexpectedModule {
					locale,
					path: path.into(),
				});
			}

			if sources.insert(path, source).is_some() {
				return ::std::result::Result::Err(LoadError::DuplicateModule {
					locale,
					path: path.into(),
				});
			}
		}

		let missing: ::std::vec::Vec<_> = Self::__PATHS
			.iter()
			.copied()
			.filter(|path| !sources.contains_key(path))
			.map(::std::string::String::from)
			.collect();

		if !missing.is_empty() {
			return ::std::result::Result::Err(LoadError::MissingModules {
				locale,
				paths: missing,
			});
		}

		::std::result::Result::Ok(sources)
	}
}

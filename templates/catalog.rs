impl Translations {
	/// Load complete languages from locale/path/FTL triples.
	///
	/// Include every compiled language and any number of external languages.
	/// Each language must supply the entire module set exactly once.
	///
	/// # Errors
	/// Rejects missing languages and any invalid or incomplete language candidate.
	pub fn load_all(
		modules: &[(Locale, &str, &str)],
	) -> ::std::result::Result<::std::collections::HashMap<Locale, Self>, LoadError> {
		Self::__load_all(modules, true)
	}

	/// Load the same language set as [`load_all`](Self::load_all) without checking
	/// message contracts.
	///
	/// # Errors
	/// Still rejects missing languages, invalid inventories and invalid Fluent syntax.
	pub fn load_all_unchecked(
		modules: &[(Locale, &str, &str)],
	) -> ::std::result::Result<::std::collections::HashMap<Locale, Self>, LoadError> {
		Self::__load_all(modules, false)
	}

	fn __load_all(
		modules: &[(Locale, &str, &str)],
		checked: bool,
	) -> ::std::result::Result<::std::collections::HashMap<Locale, Self>, LoadError> {
		let mut languages = ::std::collections::HashMap::new();
		let mut external = ::std::vec::Vec::new();

		for &(locale, path, source) in modules {
			let pairs = languages.entry(locale).or_insert_with(|| {
				if matches!(locale, Locale::Custom(_)) {
					external.push(locale);
				}

				::std::vec::Vec::new()
			});
			pairs.push((path, source));
		}

		let missing: ::std::vec::Vec<_> = Locale::iter()
			.copied()
			.filter(|locale| !languages.contains_key(locale))
			.collect();

		if !missing.is_empty() {
			return ::std::result::Result::Err(LoadError::MissingLocales(missing));
		}

		let mut result = ::std::collections::HashMap::new();

		// Keep errors deterministic even when the input interleaves languages.
		for locale in Locale::iter().copied().chain(external) {
			let pairs = &languages[&locale];
			let catalog = if checked {
				Self::from_modules(locale, pairs)?
			} else {
				Self::from_modules_unchecked(locale, pairs)?
			};

			result.insert(locale, catalog);
		}

		::std::result::Result::Ok(result)
	}
}

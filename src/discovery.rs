//! Deterministic discovery and complete per-module contract checks.
use super::{references, settings::Settings};
use crate::generation::{
	entries::Document,
	outcome::{CatalogReport, Decision, Origin},
	selection::Lookup,
};
use crate::{BuildError, CatalogConfig, IoOperation, ModuleMismatch, build_io};
use fluent_typed::prelude::LanguageIdentifier;
use std::{
	collections::{BTreeMap, BTreeSet},
	path::{Path, PathBuf},
};

pub(super) struct SourceModule {
	pub language: String,
	pub path: String,
	pub absolute: PathBuf,
	pub text: String,
}

/// Checked inventory ordered by language, then relative FTL path.
/// All languages share the source language's module paths and reference schema.
pub(super) struct CatalogSources {
	pub annotations: crate::generation::delivery::Inputs,
	pub modules: Vec<SourceModule>,
	pub options: crate::CatalogBuildOptions,
	pub definitions: Vec<crate::Definition>,
	pub schemas: BTreeMap<String, crate::schema::Schema>,
	pub configuration: CatalogConfig,
	pub root: PathBuf,
	pub catalog: PathBuf,
	pub inputs: Vec<PathBuf>,
	pub report: CatalogReport,
	pub parents: BTreeMap<String, Option<String>>,
}

pub(super) fn discover(
	package: &Path,
	settings: &Settings,
	options: &crate::CatalogBuildOptions,
) -> Result<CatalogSources, BuildError> {
	settings.validate()?;
	let sources = inspect(&settings.manifest_path(package), None, None, options)?;
	sources.into_validated()
}

impl CatalogSources {
	fn into_validated(mut self) -> Result<Self, BuildError> {
		if self.report.causes.len() == 1
			&& self.report.errors.len() == 1
			&& self.report.unknown.is_empty()
		{
			return Err(self.report.causes.pop().unwrap());
		}

		if !self.report.is_valid() {
			return Err(BuildError::Validation {
				report: Box::new(self.report),
			});
		}

		for warning in &self.report.warnings {
			println!("cargo::warning={warning}");
		}

		Ok(self)
	}

	pub fn paths(&self) -> Vec<String> {
		self.modules
			.iter()
			.filter(|module| module.language == self.configuration.source_language)
			.map(|module| module.path.clone())
			.collect()
	}

	pub fn plan_paths(&mut self, output: &Path) -> Result<(), BuildError> {
		for module in &mut self.modules {
			let target = build_io::output_path(
				output,
				Path::new("prepared")
					.join(&module.language)
					.join(&module.path),
			)?;
			module.absolute = target;
		}
		Ok(())
	}
}

/// Resolve the inventory first. Narrow the read set only after validating the selected chain.
pub(super) fn inspect(
	config_path: &Path,
	selected: Option<&str>,
	module: Option<&str>,
	options: &crate::CatalogBuildOptions,
) -> Result<CatalogSources, BuildError> {
	let config_path = config_path.to_owned();
	let toml = read(&config_path)?;
	let mut configuration = CatalogConfig::parse(&toml).map_err(|source| BuildError::Config {
		path: Some(config_path.clone()),
		source,
	})?;

	options.apply(&mut configuration, &config_path)?;

	let (root, languages) =
		inventory(&config_path, &configuration).map_err(|error| {
			match &options.translations_directory {
				Some(directory) => BuildError::Catalog {
					path: config_path.clone(),
					message: format!("with_translations_directory({directory:?}): {error}"),
				},
				None => error,
			}
		})?;
	let catalog = build_io::canonicalize(&config_path)?;
	let fail = |message: String| BuildError::Catalog {
		path: catalog.clone(),
		message,
	};
	if module.is_some() && selected.is_none() {
		return Err(fail("a module requires a locale".into()));
	}
	let parents = crate::generation::parents::resolve(&toml, &languages, selected).map_err(fail)?;
	let original = &configuration.source_language;
	crate::locale::variants(parents.keys())?;

	for locale in [original, &configuration.default_language] {
		if !parents.contains_key(locale) || (locale == original && !languages.contains(locale)) {
			if locale != original && options.startup_language.is_some() {
				return Err(fail(format!(
					"with_startup_language({locale:?}): locale unavailable in {}",
					root.display()
				)));
			}

			return Err(BuildError::MissingLocale {
				locale: locale.clone(),
				root,
			});
		}
	}

	let reference_root = root.join(original);
	let mut paths = discover_modules(&reference_root, &reference_root)?;
	if paths.is_empty() {
		return Err(BuildError::EmptyCatalog {
			root: reference_root,
			locale: original.clone(),
		});
	}
	if let Some(request) = module {
		if !paths.iter().any(|path| path == request) {
			return Err(fail(format!("unknown module {request}")));
		}
		paths.retain(|path| path == request);
	}

	let mut needed = BTreeSet::from([original.as_str()]);
	if let Some(target) = selected {
		let mut current = Some(target);
		while let Some(language) = current {
			needed.insert(language);
			current = parents[language].as_deref();
		}
	} else {
		needed.extend(parents.keys().map(String::as_str));
	}
	let files = inventory_paths(
		&root, original, &languages, &needed, &paths, selected, module,
	)?;
	let report = CatalogReport {
		locales: parents.keys().cloned().collect(),
		parents: parents
			.iter()
			.filter(|(lang, _)| {
				needed.contains(lang.as_str())
					&& selected.is_none_or(|target| lang.as_str() != original || target == original)
			})
			.map(|(key, value)| (key.clone(), value.clone()))
			.collect(),
		..CatalogReport::default()
	};
	let mut result = CatalogSources {
		annotations: BTreeMap::new(),
		options: options.clone(),
		definitions: Vec::new(),
		schemas: BTreeMap::new(),
		modules: Vec::new(),
		configuration,
		root,
		catalog,
		parents,
		inputs: Vec::new(),
		report,
	};

	for path in &paths {
		result.prepare(path, &files, selected);
	}

	if let Some(target) = selected {
		result.report.rows.retain(|row| row.locale == target);
		result.report.unknown.retain(|(locale, _)| locale == target);
	}

	result
		.modules
		.sort_by(|a, b| (&a.language, &a.path).cmp(&(&b.language, &b.path)));
	Ok(result)
}

/// Locale directories supply available inputs. A declaration may add a language with no files.
fn inventory(
	config_path: &Path,
	configuration: &CatalogConfig,
) -> Result<(PathBuf, BTreeSet<String>), BuildError> {
	let mut root = config_path
		.parent()
		.expect("package-joined catalog has a parent")
		.to_owned();

	for component in configuration.translations_directory.components() {
		root.push(component);
		let metadata = build_io::symlink_metadata(&root)?;

		if metadata.file_type().is_symlink() {
			return Err(BuildError::Symlink { path: root.clone() });
		}
	}

	let mut languages = BTreeSet::new();

	for entry in build_io::read_dir(&root)? {
		let entry =
			entry.map_err(|source| BuildError::io(IoOperation::ReadDirectory, &root, source))?;
		let kind = entry
			.file_type()
			.map_err(|source| BuildError::io(IoOperation::Metadata, &entry.path(), source))?;

		if kind.is_symlink() {
			return Err(BuildError::Symlink { path: entry.path() });
		}

		if !kind.is_dir() || entry.file_name().as_encoded_bytes().starts_with(b".") {
			continue;
		}

		let name = entry
			.file_name()
			.into_string()
			.map_err(|_| BuildError::NonUtf8Path { path: entry.path() })?;
		let id =
			name.parse::<LanguageIdentifier>()
				.map_err(|source| BuildError::InvalidLocale {
					path: entry.path(),
					locale: name.clone(),
					source,
				})?;

		if id.to_string() != name {
			return Err(BuildError::NonCanonicalLocale {
				path: entry.path(),
				locale: name,
				canonical: id.to_string(),
			});
		}

		languages.insert(name);
	}

	Ok((build_io::canonicalize(&root)?, languages))
}

type Paths = BTreeMap<String, Vec<String>>;

fn inventory_paths(
	root: &Path,
	original: &str,
	languages: &BTreeSet<String>,
	needed: &BTreeSet<&str>,
	paths: &[String],
	selected: Option<&str>,
	module: Option<&str>,
) -> Result<Paths, BuildError> {
	let mut files = BTreeMap::new();
	for &language in needed {
		if language == original {
			files.insert(language.to_owned(), paths.to_vec());
			continue;
		}

		if !languages.contains(language) {
			continue;
		}
		let locale_root = root.join(language);
		let mut entries = discover_modules(&locale_root, &locale_root)?;
		if let Some(request) = module {
			entries.retain(|file| file == request);
		}
		let extra: Vec<_> = entries
			.iter()
			.filter(|file| paths.binary_search(file).is_err())
			.cloned()
			.collect();
		if !extra.is_empty() && selected.is_none_or(|target| target == language) {
			let mismatch = BuildError::ModuleMismatch(Box::new(ModuleMismatch {
				locale: language.to_owned(),
				source_language: original.into(),
				locale_root,
				reference_root: root.join(original),
				missing: paths
					.iter()
					.filter(|file| entries.binary_search(file).is_err())
					.cloned()
					.collect(),
				extra,
			}));
			return Err(mismatch);
		}
		files.insert(language.to_owned(), entries);
	}

	Ok(files)
}

impl CatalogSources {
	/// Resolve each module independently, so a bad file cannot hide unrelated errors.
	fn prepare(&mut self, path: &str, files: &Paths, selected: Option<&str>) {
		let original = &self.configuration.source_language;
		let parents = &self.parents;
		let root = &self.root;
		let report = &mut self.report;
		let mut docs = BTreeMap::new();
		let mut failed = BTreeSet::new();

		for (language, entries) in files {
			let language = language.as_str();

			if entries
				.binary_search_by(|name| name.as_str().cmp(path))
				.is_err()
			{
				continue;
			}
			let absolute = root.join(language).join(path);
			self.inputs.push(absolute.clone());
			let doc = read(&absolute)
				.and_then(|text| Document::parse(&absolute, language, &text, language == original));
			match doc {
				Ok(doc) => {
					report.warnings.extend(doc.warnings.iter().cloned());
					docs.insert(language.to_owned(), doc);
				}
				Err(error) => {
					report.error(language, error.to_string());
					failed.insert(language);
					report.causes.push(error);
				}
			}
		}

		let Some(reference) = docs.get(original) else {
			for target in parents.keys() {
				report.unknown.insert((target.clone(), path.to_owned()));
			}
			return;
		};
		if let Err(error) = references::validate(&reference.schema, &reference.path) {
			for target in parents.keys() {
				report.unknown.insert((target.clone(), path.to_owned()));
			}

			report.error(original, error.to_string());
			report.causes.push(error);
			return;
		}
		self.schemas.insert(
			path.trim_end_matches(".ftl").to_owned(),
			reference.schema.clone(),
		);
		for (locale, document) in &docs {
			self.definitions
				.extend(document.definitions.iter().map(|(key, entry)| {
					crate::Definition {
						locale: locale.clone(),
						module: path.into(),
						key: key.clone(),
						line: entry.line,
						path: document.path.clone(),
						rule_line: entry.rule_line,
						attributes: document
							.schema
							.range(key.clone()..)
							.take_while(|(id, _)| id.starts_with(key))
							.filter_map(|(id, _)| {
								id.strip_prefix(key)?.strip_prefix('.').map(str::to_owned)
							})
							.collect(),
					}
				}));
		}

		let lookup = Lookup {
			original,
			path,
			root,
			docs: &docs,
			parents,
		};
		for target in parents
			.keys()
			.filter(|lang| selected.is_none_or(|tag| tag == *lang) || *lang == original)
		{
			let mut cursor = Some(target.as_str());
			let mut blocked = false;

			while let Some(language) = cursor {
				if failed.contains(language) {
					blocked = true;
					break;
				}

				cursor = parents[language].as_deref();
			}

			if blocked {
				for key in reference.order.iter().filter(|key| !key.starts_with('-')) {
					report.rows.push(Decision {
						locale: target.clone(),
						module: path.to_owned(),
						key: key.clone(),
						origin: Origin::Unchecked,
						source: String::new(),
						place: String::new(),
						rule: None,
						chain: Vec::new(),
						copy: None,
					});
				}
				continue;
			}
			let first = report.rows.len();
			let text = lookup.select(target, report);

			for row in &report.rows[first..] {
				let Some(document) = docs.get(&row.source) else {
					continue;
				};
				let Some(entry) = document.definitions.get(&row.key) else {
					continue;
				};

				for mark in &entry.annotations {
					if mark.kind.is_none() {
						report.warnings.insert(format!(
							"{}:{}: @arg ${} has no type in parentheses",
							document.path.display(),
							mark.line,
							mark.name
						));
					}
				}

				if !entry.annotations.is_empty() {
					self.annotations
						.entry((path.to_owned(), row.source.clone(), row.key.clone()))
						.or_insert_with(|| (document.path.clone(), entry.annotations.clone()));
				}
			}

			self.modules.push(SourceModule {
				language: target.clone(),
				path: path.to_owned(),
				absolute: root.join(target).join(path),
				text,
			});
		}
	}
}

fn discover_modules(root: &Path, directory: &Path) -> Result<Vec<String>, BuildError> {
	let mut files = Vec::new();

	for entry in build_io::read_dir(directory)? {
		let entry = entry
			.map_err(|source| BuildError::io(IoOperation::ReadDirectory, directory, source))?;
		let path = entry.path();

		let kind = entry
			.file_type()
			.map_err(|source| BuildError::io(IoOperation::Metadata, &path, source))?;

		if kind.is_symlink() {
			return Err(BuildError::Symlink { path });
		}

		if kind.is_dir() && entry.file_name().as_encoded_bytes().starts_with(b".") {
			continue;
		}

		if kind.is_dir() {
			files.extend(discover_modules(root, &path)?);
		} else if path.extension().is_some_and(|extension| extension == "ftl") {
			let relative =
				path.strip_prefix(root)
					.map_err(|source| BuildError::PathOutsideRoot {
						path: path.clone(),
						root: root.into(),
						source,
					})?;
			files.push(BuildError::utf8(relative)?.replace('\\', "/"));
		}
	}

	files.sort();
	Ok(files)
}

fn read(path: &Path) -> Result<String, BuildError> {
	build_io::read_to_string(path)
}

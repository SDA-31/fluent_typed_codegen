//! The last successful build owns only its own prepared, staged and generated modules.
use crate::{BuildError, IoOperation, build_io, discovery::CatalogSources, upstream};
use std::{
	collections::{BTreeMap, BTreeSet, hash_map::DefaultHasher},
	fs,
	hash::{Hash, Hasher},
	io,
	path::{Path, PathBuf},
};

const STATE: &str = ".fluent-typed-codegen.json";
const VERSION: u8 = 1;

type Parents = BTreeMap<String, Option<String>>;
type Files = BTreeMap<String, u64>;
type Stored = (u8, PathBuf, Parents, Files);

/// Run after the last extension has succeeded. Checking and exporting do not call this.
pub(super) fn finish(output: &Path, sources: &CatalogSources) -> Result<(), BuildError> {
	let mut paths = BTreeSet::new();
	let inputs = upstream::input_root(sources);

	for module in &sources.modules {
		let locale = &module.language;
		let path = &module.path;
		let stem = path.strip_suffix(".ftl").expect("discovered FTL path");

		paths.insert(format!("prepared/{locale}/{path}"));
		paths.insert(format!("{inputs}/{stem}/{locale}/module.ftl"));
		paths.insert(format!("modules/{stem}/translations.ftl"));
		paths.insert(format!("modules/{stem}/translations.rs"));
	}

	for warning in update(output, &sources.catalog, &sources.parents, paths)? {
		println!("cargo::warning={warning}");
	}

	Ok(())
}

fn update(
	output: &Path,
	catalog: &Path,
	parents: &Parents,
	paths: BTreeSet<String>,
) -> Result<Vec<String>, BuildError> {
	let state = build_io::output_path(output, STATE)?;
	let mut files = Files::new();

	for relative in paths {
		let path = build_io::output_path(output, &relative)?;
		let bytes = build_io::read(&path)?;
		let fingerprint = fingerprint(&relative, &bytes);
		files.insert(relative, fingerprint);
	}

	let bytes = serde_json::to_vec(&(VERSION, catalog, parents, &files))
		.map_err(|error| BuildError::io(IoOperation::Write, &state, error.into()))?;
	let mut warnings = Vec::new();

	if let Some((previous, owned)) = previous(&state, catalog)? {
		for (locale, current) in parents {
			let Some(old) = previous.get(locale) else {
				continue;
			};

			if old != current {
				warnings.push(format!(
					"{locale}: direct parent changed from {} to {}",
					old.as_deref().unwrap_or("(none)"),
					current.as_deref().unwrap_or("(none)")
				));
			}
		}

		for (relative, expected) in owned {
			if !files.contains_key(&relative) {
				remove_obsolete(output, &relative, expected)?;
			}
		}
	}

	// Commit the inventory and parent map together, only after every other write.
	build_io::write(state, bytes)?;
	Ok(warnings)
}

fn previous(path: &Path, catalog: &Path) -> Result<Option<(Parents, Files)>, BuildError> {
	let Some(bytes) = build_io::read_output(path)? else {
		return Ok(None);
	};

	// A damaged, incompatible or unrelated cache grants no deletion rights.
	let Ok((VERSION, owner, parents, files)) = serde_json::from_slice::<Stored>(&bytes) else {
		return Ok(None);
	};

	if owner != catalog
		|| parents.iter().any(|(locale, parent)| {
			!valid_component(locale)
				|| parent
					.as_ref()
					.is_some_and(|tag| !parents.contains_key(tag))
		})
		|| files.keys().any(|path| !managed(path, &parents))
	{
		return Ok(None);
	}

	Ok(Some((parents, files)))
}

/// Only the three generator-owned layouts are eligible for removal. Restrict
/// each component to the portable characters admitted by the module tree.
fn managed(relative: &str, parents: &Parents) -> bool {
	let parts = relative.split('/').collect::<Vec<_>>();

	match parts.as_slice() {
		["prepared", locale, groups @ .., leaf] => {
			parents.contains_key(*locale)
				&& groups.iter().all(|part| valid_component(part))
				&& leaf.strip_suffix(".ftl").is_some_and(valid_component)
		}
		["modules", stem @ .., "translations.rs" | "translations.ftl"] => {
			!stem.is_empty() && stem.iter().all(|part| valid_component(part))
		}
		["inputs", hash, stem @ .., locale, "module.ftl"] => {
			hash.len() == 16
				&& hash.bytes().all(|byte| byte.is_ascii_hexdigit())
				&& !stem.is_empty()
				&& stem.iter().all(|part| valid_component(part))
				&& parents.contains_key(*locale)
		}
		_ => false,
	}
}

fn valid_component(name: &str) -> bool {
	!name.is_empty()
		&& name
			.bytes()
			.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// Detect a changed or replaced file at an old path before deleting anything.
/// Final writes always compare the full bytes, independent of this fingerprint.
fn fingerprint(path: &str, bytes: &[u8]) -> u64 {
	let mut hasher = DefaultHasher::new();
	(path, bytes).hash(&mut hasher);
	hasher.finish()
}

fn remove_obsolete(output: &Path, relative: &str, expected: u64) -> Result<(), BuildError> {
	let path = build_io::output_path(output, relative)?;
	let Some(bytes) = build_io::read_output(&path)? else {
		return Ok(());
	};

	if fingerprint(relative, &bytes) != expected {
		return Ok(());
	}

	fs::remove_file(&path).map_err(|error| BuildError::io(IoOperation::Write, &path, error))?;

	// Only empty parents can disappear. Never recurse into unrelated files.
	for parent in path.ancestors().skip(1).take_while(|dir| *dir != output) {
		match fs::remove_dir(parent) {
			Ok(()) => {}
			Err(error) if error.kind() == io::ErrorKind::DirectoryNotEmpty => break,
			Err(error) => return Err(BuildError::io(IoOperation::Write, parent, error)),
		}
	}

	Ok(())
}

#[cfg(test)]
#[path = "tests/history.rs"]
mod tests;

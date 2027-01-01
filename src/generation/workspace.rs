//! Resolve the packages chosen by Cargo and group their catalog paths before checking or writing.
use fluent_typed_codegen::Settings;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

#[derive(Default)]
pub(super) struct Selection {
	pub(super) catalogs: BTreeMap<PathBuf, BTreeSet<String>>,
	pub(super) skipped: BTreeSet<String>,
	pub(super) errors: Vec<String>,
}

pub(super) fn select(packages: &BTreeSet<String>, workspace: bool) -> Result<Selection, String> {
	let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
	let result = Command::new(cargo)
		.args(["metadata", "--no-deps", "--format-version", "1"])
		.output()
		.map_err(|error| format!("cannot run cargo metadata: {error}"))?;

	if !result.status.success() {
		return Err(format!(
			"cargo metadata failed: {}",
			String::from_utf8_lossy(&result.stderr)
		));
	}

	let metadata: Value = serde_json::from_slice(&result.stdout)
		.map_err(|error| format!("invalid cargo metadata: {error}"))?;

	// Cargo chooses the current package from within a member, and default-members at the root.
	let members = if workspace || !packages.is_empty() {
		"workspace_members"
	} else {
		"workspace_default_members"
	};
	let mut ids = array(&metadata, members)?
		.iter()
		.map(|value| {
			value
				.as_str()
				.ok_or_else(|| format!("invalid package ID in {members}"))
		})
		.collect::<Result<BTreeSet<_>, _>>()?;
	let mut missing = packages.clone();
	let mut selection = Selection::default();

	for package in array(&metadata, "packages")? {
		if !ids.remove(text(package, "id")?) {
			continue;
		}

		let name = text(package, "name")?;

		if !packages.is_empty() && !missing.remove(name) {
			continue;
		}

		match catalog(package) {
			Ok(Some(path)) => {
				selection
					.catalogs
					.entry(path)
					.or_default()
					.insert(name.to_owned());
			}
			Ok(None) if packages.is_empty() => {
				selection.skipped.insert(name.to_owned());
			}
			Ok(None) => selection
				.errors
				.push(format!("{name}: missing package.metadata.localization")),
			Err(error) => selection.errors.push(format!("{name}: {error}")),
		}
	}

	if !ids.is_empty() {
		return Err(format!("cargo metadata omitted selected packages: {ids:?}"));
	}

	for name in missing {
		selection
			.errors
			.push(format!("unknown workspace package: {name}"));
	}

	Ok(selection)
}

fn array<'a>(object: &'a Value, field: &str) -> Result<&'a [Value], String> {
	object
		.get(field)
		.and_then(Value::as_array)
		.map(Vec::as_slice)
		.ok_or_else(|| format!("invalid cargo metadata: expected array {field}"))
}

fn text<'a>(object: &'a Value, field: &str) -> Result<&'a str, String> {
	object
		.get(field)
		.and_then(Value::as_str)
		.ok_or_else(|| format!("invalid cargo metadata: expected string {field}"))
}

fn catalog(package: &Value) -> Result<Option<PathBuf>, String> {
	match package.get("metadata") {
		Some(Value::Null) => return Ok(None),
		Some(Value::Object(fields)) if !fields.contains_key("localization") => return Ok(None),
		Some(Value::Object(_)) => {}
		_ => return Err("invalid cargo metadata: expected package metadata".to_owned()),
	}

	// Reuse build.rs path validation, including support for shared catalogs reached via '..'.
	let manifest = Path::new(text(package, "manifest_path")?);
	let root = manifest
		.parent()
		.ok_or_else(|| format!("invalid manifest: {}", manifest.display()))?;
	let source =
		fs::read_to_string(manifest).map_err(|error| format!("{}: {error}", manifest.display()))?;
	let settings = Settings::from_manifest(&source)
		.map_err(|error| format!("{}: {error}", manifest.display()))?;
	let path = root.join(settings.manifest);

	path.canonicalize()
		.map(Some)
		.map_err(|error| format!("{}: {error}", path.display()))
}

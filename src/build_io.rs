//! File operations retaining their operation, path and original I/O error.
use crate::{BuildError, IoOperation};
use std::{
	fs,
	io::{self, Write},
	path::{Component, Path, PathBuf},
};

pub(super) fn read_to_string(path: &Path) -> Result<String, BuildError> {
	fs::read_to_string(path).map_err(|source| BuildError::io(IoOperation::Read, path, source))
}

pub(super) fn read(path: &Path) -> Result<Vec<u8>, BuildError> {
	fs::read(path).map_err(|source| BuildError::io(IoOperation::Read, path, source))
}

/// Validate each component before creating directories or touching an owned output.
/// The caller supplies the canonical output root.
pub(super) fn output_path(
	output: &Path,
	relative: impl AsRef<Path>,
) -> Result<PathBuf, BuildError> {
	let relative = relative.as_ref();
	let mut path = output.to_owned();

	if relative.as_os_str().is_empty()
		|| relative
			.components()
			.any(|part| !matches!(part, Component::Normal(_)))
	{
		return Err(BuildError::io(
			IoOperation::Metadata,
			relative,
			io::Error::new(
				io::ErrorKind::InvalidInput,
				"expected a path under the output directory",
			),
		));
	}

	for part in relative {
		path.push(part);
		check_output(&path)?;
	}

	Ok(path)
}

fn check_output(path: &Path) -> Result<Option<fs::Metadata>, BuildError> {
	match fs::symlink_metadata(path) {
		Ok(metadata) if metadata.is_symlink() => Err(BuildError::Symlink { path: path.into() }),
		Ok(metadata) => Ok(Some(metadata)),
		Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
		Err(error) => Err(BuildError::io(IoOperation::Metadata, path, error)),
	}
}

pub(super) fn read_output(path: &Path) -> Result<Option<Vec<u8>>, BuildError> {
	let Some(metadata) = check_output(path)? else {
		return Ok(None);
	};

	if !metadata.is_file() {
		return Err(BuildError::io(
			IoOperation::Read,
			path,
			io::Error::new(
				io::ErrorKind::InvalidInput,
				"expected a regular output file",
			),
		));
	}

	read(path).map(Some)
}

#[cfg(test)]
type BeforeReplace = Box<dyn FnMut(&Path) -> io::Result<()>>;

#[cfg(test)]
thread_local! {
	pub(crate) static BEFORE_REPLACE: std::cell::RefCell<Option<BeforeReplace>> =
		const { std::cell::RefCell::new(None) };
}

/// Keep unchanged files intact. Persist a complete replacement in one rename,
/// including the history of the most recent successful generation.
pub(super) fn write(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> Result<(), BuildError> {
	let path = path.as_ref();
	persist(path, contents.as_ref(), || check_output(path).map(|_| ())).map(|_| ())
}

pub(super) fn persist(
	path: &Path,
	contents: &[u8],
	check: impl FnOnce() -> Result<(), BuildError>,
) -> Result<bool, BuildError> {
	if read_output(path)?.as_deref() == Some(contents) {
		return Ok(false);
	}

	let parent = path.parent().unwrap_or_else(|| Path::new("."));
	let failure = |source| BuildError::io(IoOperation::Write, path, source);
	let mut file = tempfile::NamedTempFile::new_in(parent).map_err(failure)?;
	file.write_all(contents).map_err(failure)?;
	#[cfg(test)]
	BEFORE_REPLACE
		.with_borrow_mut(|hook| match hook {
			Some(check) => check(path),
			None => Ok(()),
		})
		.map_err(failure)?;

	check()?;
	file.persist(path).map_err(|error| failure(error.error))?;

	Ok(true)
}

pub(super) fn create_dir_all(path: &Path) -> Result<(), BuildError> {
	fs::create_dir_all(path)
		.map_err(|source| BuildError::io(IoOperation::CreateDirectory, path, source))
}

pub(super) fn canonicalize(path: &Path) -> Result<PathBuf, BuildError> {
	path.canonicalize()
		.map_err(|source| BuildError::io(IoOperation::Canonicalize, path, source))
}

pub(super) fn read_dir(path: &Path) -> Result<fs::ReadDir, BuildError> {
	fs::read_dir(path).map_err(|source| BuildError::io(IoOperation::ReadDirectory, path, source))
}

pub(super) fn symlink_metadata(path: &Path) -> Result<fs::Metadata, BuildError> {
	fs::symlink_metadata(path).map_err(|source| BuildError::io(IoOperation::Metadata, path, source))
}

/// Validate every component, including a file where a directory should be.
pub(crate) fn destination(root: &Path, name: &str) -> Result<PathBuf, BuildError> {
	let path = output_path(root, name)?;
	if check_output(&path)?.is_some_and(|meta| !meta.is_file()) {
		return Err(BuildError::io(
			IoOperation::Metadata,
			&path,
			io::Error::new(
				io::ErrorKind::InvalidInput,
				"expected a regular output file",
			),
		));
	}
	Ok(path)
}

/// Probe the actual build directory. The host OS alone cannot identify the volume's rules.
pub(crate) fn case_insensitive(root: &Path) -> Result<bool, BuildError> {
	let file = tempfile::Builder::new()
		.prefix(".ftc-case-")
		.tempfile_in(root)
		.map_err(|e| BuildError::io(IoOperation::Write, root, e))?;
	let variant = root.join(file.path().file_name().unwrap().to_string_lossy().replacen(
		".ftc-case-",
		".FTC-CASE-",
		1,
	));
	Ok(check_output(&variant)?.is_some())
}

pub(crate) fn replace(root: &Path, name: &str, bytes: &[u8]) -> Result<bool, BuildError> {
	let path = destination(root, name)?;
	create_dir_all(path.parent().unwrap())?;
	persist(&path, bytes, || destination(root, name).map(|_| ()))
}

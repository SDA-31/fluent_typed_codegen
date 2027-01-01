//! Prototype entry point shared by Cargo and direct catalog checks.
#[path = "../generation/workspace.rs"]
mod workspace;

use fluent_typed_codegen::{cli_check, export};
use std::collections::BTreeSet;
use std::env;
use std::fmt::Display;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use workspace::Selection;

const HELP: &str = "Usage: cargo fluent-codegen [check|tree|origins|copies|summary] [OPTIONS]
       cargo fluent-codegen export --destination DIR [INPUT]
       cargo-fluent-codegen check --catalog FILE [OPTIONS]

Choose the current package or workspace default members, or use one input option:
  -p, --package NAME   Select a workspace package (repeatable)
      --workspace      Select all workspace members
      --catalog FILE   Use this catalog TOML without running Cargo

Check only:
      --allow-untyped-arguments  Accept arguments without a known type

Limit a check or report:
      --locale TAG     Check this locale and its dependencies
      --module PATH    Check one relative FTL path in the selected locale
      --key KEY        Filter tree, origins or copies by FTL key

Export writes one complete catalog to a new or empty directory.
Use --version to identify the generator performing the check.";

/// A reader such as `head` can finish early. Stop sending it lines, but still run
/// the requested check or export and return its actual exit status.
struct ReportOutput {
	stdout: Option<io::StdoutLock<'static>>,
}

impl ReportOutput {
	fn line(&mut self, line: impl Display) -> Result<(), String> {
		let Some(stdout) = &mut self.stdout else {
			return Ok(());
		};

		match writeln!(stdout, "{line}") {
			Ok(()) => Ok(()),
			Err(error) if error.kind() == io::ErrorKind::BrokenPipe => {
				self.stdout = None;
				Ok(())
			}
			Err(error) => Err(format!("cannot write to stdout: {error}")),
		}
	}
}

fn diagnostic(message: impl Display) {
	// Reporting a failure must not itself panic if stderr has closed.
	let _ = writeln!(io::stderr().lock(), "{message}");
}

#[derive(Default)]
struct Request {
	view: String,
	allow_untyped: bool,
	packages: BTreeSet<String>,
	workspace: bool,
	catalog: Option<String>,
	locale: Option<String>,
	module: Option<String>,
	key: Option<String>,
	destination: Option<String>,
}

impl Request {
	fn parse(arguments: impl Iterator<Item = String>) -> Result<Self, String> {
		let mut args = arguments.peekable();
		args.next_if(|arg| arg == "fluent-codegen");
		let view = args
			.next_if(|arg| !arg.starts_with('-'))
			.unwrap_or_else(|| "check".to_owned());

		if !matches!(
			view.as_str(),
			"check" | "tree" | "origins" | "copies" | "summary" | "export"
		) {
			return Err(format!("unknown operation {view:?}"));
		}

		let mut request = Self {
			view,
			..Self::default()
		};

		while let Some(flag) = args.next() {
			let field = match flag.as_str() {
				"--allow-untyped-arguments" => {
					if request.view != "check" || request.allow_untyped {
						return Err(format!("{flag} is accepted once for check only"));
					}

					request.allow_untyped = true;
					continue;
				}
				"--workspace" => {
					request.workspace = true;
					continue;
				}
				"--package" | "-p" => {
					request.packages.insert(argument(&mut args, &flag)?);
					continue;
				}
				"--catalog" => &mut request.catalog,
				"--locale" => &mut request.locale,
				"--module" => &mut request.module,
				"--key" => &mut request.key,
				"--destination" => &mut request.destination,
				_ => return Err(format!("unknown option {flag:?}")),
			};

			if field.replace(argument(&mut args, &flag)?).is_some() {
				return Err(format!("duplicate option {flag}"));
			}
		}

		if (request.workspace && !request.packages.is_empty())
			|| (request.catalog.is_some() && (request.workspace || !request.packages.is_empty()))
		{
			return Err("choose only one of --catalog, --package or --workspace".to_owned());
		}

		if request.module.is_some() && request.locale.is_none() {
			return Err("--module requires --locale".to_owned());
		}

		if request.key.is_some() && !matches!(request.view.as_str(), "tree" | "origins" | "copies")
		{
			return Err("--key requires tree, origins or copies".to_owned());
		}

		if request.view == "export" {
			if request.destination.is_none() || request.locale.is_some() {
				return Err("export requires --destination and a full catalog".to_owned());
			}
		} else if request.destination.is_some() {
			return Err("--destination requires export".to_owned());
		}

		Ok(request)
	}

	fn selection(&self) -> Result<Selection, String> {
		let Some(path) = &self.catalog else {
			return workspace::select(&self.packages, self.workspace);
		};
		let path = PathBuf::from(path)
			.canonicalize()
			.map_err(|error| format!("{path}: {error}"))?;
		let mut selection = Selection::default();
		selection.catalogs.insert(path, BTreeSet::new());

		Ok(selection)
	}

	fn run(self, output: &mut ReportOutput) -> Result<ExitCode, String> {
		let selection = self.selection()?;

		for name in &selection.skipped {
			output.line(format_args!("Skipped {name} (no localization settings)"))?;
		}

		for error in &selection.errors {
			diagnostic(format_args!("error: {error}"));
		}

		if selection.catalogs.is_empty() {
			return Err("no localization catalogs selected".to_owned());
		}

		let mut valid = selection.errors.is_empty();

		if self.destination.is_some() && (!valid || selection.catalogs.len() != 1) {
			let choices: Vec<_> = selection
				.catalogs
				.iter()
				.map(|(path, owners)| {
					let names = owners
						.iter()
						.map(String::as_str)
						.collect::<Vec<_>>()
						.join(", ");
					format!("{} ({names})", path.display())
				})
				.collect();

			return Err(format!(
				"export requires exactly one valid catalog, selected {}",
				choices.join(", ")
			));
		}

		for (path, owners) in selection.catalogs {
			output.line(format_args!("Catalog {}", path.display()))?;

			if !owners.is_empty() {
				let names = owners.into_iter().collect::<Vec<_>>().join(", ");
				output.line(format_args!("Packages: {names}"))?;
			}

			output.line(format_args!(
				"Scope: {} / {}",
				self.locale.as_deref().unwrap_or("all locales"),
				self.module.as_deref().unwrap_or("all modules")
			))?;

			let result = match &self.destination {
				Some(destination) => export(&path, destination.as_ref()),
				None => cli_check(
					&path,
					self.locale.as_deref(),
					self.module.as_deref(),
					self.allow_untyped,
					self.view == "check",
				),
			};

			match result {
				Ok(report) => {
					valid &= report.is_valid();
					let view = if self.destination.is_some() {
						"check"
					} else {
						&self.view
					};
					output.line(report.render(view, self.key.as_deref()))?;
				}
				Err(error) => {
					valid = false;
					diagnostic(format_args!("error: {}: {error}", path.display()));
				}
			}
		}

		Ok(if valid {
			ExitCode::SUCCESS
		} else {
			ExitCode::FAILURE
		})
	}
}

fn argument(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
	args.next()
		.filter(|value| !value.is_empty() && !value.starts_with("--") && value != "-p")
		.ok_or_else(|| format!("{flag} requires a value"))
}

fn main() -> ExitCode {
	match run() {
		Ok(status) => status,
		Err(error) => {
			diagnostic(format_args!("error: {error}"));
			ExitCode::FAILURE
		}
	}
}

fn run() -> Result<ExitCode, String> {
	let args = env::args_os()
		.skip(1)
		.map(|arg| arg.into_string().map_err(|_| "expected UTF-8 arguments"))
		.collect::<Result<Vec<_>, _>>()?;

	let mut output = ReportOutput {
		stdout: Some(io::stdout().lock()),
	};

	if args.first().is_some_and(|arg| arg == "--internal-worker") {
		return Request::parse(args.into_iter().skip(1))?.run(&mut output);
	}

	output.line(concat!("fluent_typed_codegen ", env!("CARGO_PKG_VERSION")))?;

	if args
		.iter()
		.any(|arg| matches!(arg.as_str(), "--help" | "-h"))
	{
		output.line(HELP)?;
		return Ok(ExitCode::SUCCESS);
	}

	if args
		.iter()
		.any(|arg| matches!(arg.as_str(), "--version" | "-V"))
	{
		return Ok(ExitCode::SUCCESS);
	}

	// fluent-typed prints build-script directives unconditionally. Isolate them in one
	// child per invocation without redirecting the library caller's process-wide stdout.
	let executable = env::current_exe().map_err(|error| error.to_string())?;
	let result = Command::new(executable)
		.arg("--internal-worker")
		.args(args)
		.stderr(Stdio::inherit())
		.output()
		.map_err(|error| format!("cannot start catalog check: {error}"))?;

	for line in String::from_utf8_lossy(&result.stdout).lines() {
		if let Some(warning) = line.strip_prefix("cargo::warning=") {
			diagnostic(format_args!("warning: {warning}"));
		} else if !line.starts_with("cargo::rerun-if-changed=") {
			output.line(line)?;
		}
	}

	Ok(if result.status.success() {
		ExitCode::SUCCESS
	} else {
		ExitCode::FAILURE
	})
}

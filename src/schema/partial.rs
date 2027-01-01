//! Classify a complete, structurally valid file and recheck its surviving accessors.
use super::{references, validation};
use crate::{Exclusion, MessageInfo, ModuleLoadError, PartialReport, SchemaError};
use fluent_typed::{ContractViolation, L10nError, MessageContract};
use std::{
	collections::{BTreeMap, BTreeSet},
	ops::Range,
};

pub(super) struct Issue {
	pub(super) key: String,
	pub(super) range: Option<Range<usize>>,
	pub(super) cause: ModuleLoadError,
}

type Users = BTreeMap<String, BTreeSet<String>>;

#[derive(Default)]
struct Exclusions {
	issues: Vec<Exclusion>,
	by_message: BTreeMap<String, Vec<usize>>,
}

impl Exclusions {
	fn record(&mut self, issue: Issue, users: &Users, accessor: Option<&str>) {
		let origin = references::affected_key(&issue.key);
		let mut pending = vec![accessor.map_or(origin, references::affected_key)];
		let mut reached = BTreeSet::new();
		let mut dependents = Vec::new();

		while let Some(key) = pending.pop() {
			if !reached.insert(key) {
				continue;
			}

			if let Some(callers) = users.get(key) {
				pending.extend(callers.iter().map(String::as_str));
			}

			if key.starts_with('-') {
				continue;
			}

			self.by_message
				.entry(key.into())
				.or_default()
				.push(self.issues.len());

			if key != origin {
				dependents.push(key.into());
			}
		}

		self.issues.push(Exclusion {
			key: issue.key,
			range: issue.range,
			dependents,
			cause: issue.cause,
		});
	}
}

pub(super) fn accept(
	path: &'static str,
	source: &str,
	expected: &[(&str, &[&str])],
	messages: &'static [MessageInfo],
	contracts: &[MessageContract],
	mut issues: Vec<Issue>,
) -> Result<PartialReport, ModuleLoadError> {
	let mut positions = BTreeMap::new();
	let candidate = validation::index(
		source,
		|_, _, _| {},
		|key, range| {
			positions.insert(key.to_owned(), range);
		},
	)
	.map_err(ModuleLoadError::Schema)?;

	// This checks every exact edge, including unused terms and unselected branches.
	match validation::check_candidate(source, &candidate, expected, messages) {
		Ok(()) => {}
		Err(SchemaError::Mismatches(changes)) => {
			for change in changes {
				let range = change
					.unexpected
					.first()
					.map(|item| item.range.clone())
					.or_else(|| positions.get(&change.key).cloned());
				issues.push(Issue {
					key: change.key.clone(),
					range,
					cause: ModuleLoadError::Schema(SchemaError::Mismatches(vec![change])),
				});
			}
		}
		Err(error) => return Err(ModuleLoadError::Schema(error)),
	}

	let violations = match fluent_typed::validate_ftl(source.as_bytes(), contracts) {
		Ok(()) if issues.is_empty() => return Ok(PartialReport::__complete(path)),
		Ok(()) => Vec::new(),
		Err(L10nError::Validation { violations }) => violations,
		Err(error) => return Err(ModuleLoadError::Upstream(Box::new(error))),
	};

	let users = references::reverse(&candidate);
	let mut excluded = Exclusions::default();

	for issue in issues {
		excluded.record(issue, &users, None);
	}

	for violation in violations {
		let Some((key, accessor)) = affected(&violation) else {
			return Err(upstream(violation));
		};

		let issue = Issue {
			range: positions.get(&key).cloned(),
			key,
			cause: upstream(violation),
		};
		excluded.record(issue, &users, accessor.as_deref());
	}

	let remaining: Vec<_> = contracts
		.iter()
		.copied()
		.filter(|contract| !excluded.by_message.contains_key(contract.message))
		.collect();
	let report = PartialReport::new(path, excluded.issues, excluded.by_message);

	if remaining.is_empty() && !contracts.is_empty() {
		return Err(ModuleLoadError::NoUsableMessages(report));
	}

	// Never rewrite the source: positions, term resolution and Fluent's own
	// contract checks must describe the bytes used by the actual bundle.
	fluent_typed::validate_ftl(source.as_bytes(), &remaining)
		.map_err(|error| ModuleLoadError::Upstream(Box::new(error)))?;
	Ok(report)
}

fn upstream(violation: ContractViolation) -> ModuleLoadError {
	ModuleLoadError::Upstream(Box::new(L10nError::Validation {
		violations: vec![violation],
	}))
}

// Some defects depend on the arguments supplied by one particular accessor.
// Keep the real source of the defect but propagate only from that accessor.
fn affected(violation: &ContractViolation) -> Option<(String, Option<String>)> {
	use ContractViolation as V;

	let name = match violation {
		V::MissingMessage { message }
		| V::MissingValue { message }
		| V::ElementMismatch { message, .. }
		| V::TooComplex { message } => message.clone(),
		V::MissingAttribute { message, attribute } => format!("{message}.{attribute}"),
		V::UnknownVariable {
			message, attribute, ..
		}
		| V::BoolSelectorMismatch {
			message, attribute, ..
		}
		| V::BoolReferenceOutsideSelector {
			message, attribute, ..
		} => attribute
			.as_ref()
			.map_or_else(|| message.clone(), |attr| format!("{message}.{attr}")),
		V::TermVariableAfterNestedTerm { term, message, .. } => {
			return Some((term.clone(), Some(message.clone())));
		}
		V::UnknownVariableInReference {
			reference, message, ..
		} => {
			return Some((reference.clone(), Some(message.clone())));
		}
		V::UnknownFunction {
			referenced_from, ..
		} => referenced_from.clone(),
		// Graph integrity failures and unfamiliar variants have no safe local recovery.
		_ => return None,
	};

	Some((name, None))
}

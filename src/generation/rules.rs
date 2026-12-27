//! Translation policy belongs to the attached source-language comment.
#[derive(Clone, Debug, Default)]
pub(crate) struct Rule {
	policy: Policy,
	/// One-based line in the original file, before any stripping.
	origin: Option<usize>,
	/// Includes superseded directives, in source order.
	processed: Vec<usize>,
}

#[derive(Clone, Debug, Default)]
enum Policy {
	#[default]
	Translate,
	Original,
	Include(Vec<String>),
	Exclude(Vec<String>),
}

impl Rule {
	pub(crate) fn excluded(&self, locale: &str) -> bool {
		match &self.policy {
			Policy::Translate => false,
			Policy::Original => true,
			Policy::Include(ranges) => !ranges.iter().any(|range| matches_range(range, locale)),
			Policy::Exclude(ranges) => ranges.iter().any(|range| matches_range(range, locale)),
		}
	}

	pub(crate) fn line(&self) -> Option<usize> {
		self.origin
	}

	/// Preserve the original spelling and line endings of all remaining comments.
	pub(crate) fn strip(&self, comment: &str) -> String {
		if self.processed.is_empty() {
			return comment.to_owned();
		}

		let mut result = String::new();
		let mut removed = self.processed.iter().copied().peekable();

		for (index, line) in comment.split_inclusive('\n').enumerate() {
			if removed.next_if_eq(&(index + 1)).is_none() {
				result.push_str(line);
			}
		}

		if !comment.ends_with('\n') && result.ends_with('\n') {
			result.pop();

			if result.ends_with('\r') {
				result.pop();
			}
		}

		result
	}
}

/// Read a block of consecutive FTL comment lines, including the original '#'.
#[cfg(test)]
fn parse(comment: &str, attached: bool) -> Result<(Rule, Vec<String>), String> {
	parse_at(comment, attached, 1)
}

pub(crate) fn parse_at(
	comment: &str,
	attached: bool,
	first: usize,
) -> Result<(Rule, Vec<String>), String> {
	let mut rule = Rule::default();
	let mut warnings = Vec::new();
	let mut translate = None;
	let mut filter_type = None;
	let mut filter_list = None;
	let mut exclude = false;
	let mut ranges = Vec::new();

	for (index, raw) in comment.lines().enumerate() {
		let Some(text) = raw.strip_prefix('#') else {
			continue;
		};

		let (name, value) = text.split_once('=').unwrap_or((text, ""));
		let name = name.trim();

		if !matches!(
			name,
			"@translate" | "@localeFilterType" | "@localeFilterList"
		) {
			continue;
		}

		let line = first + index;

		if !attached {
			return Err(format!(
				"line {line}: attach {name} to a message or term. Remove any intervening blank line."
			));
		}

		let value = value.trim();
		let previous = match name {
			"@translate" => {
				rule.policy = match value {
					"yes" => Policy::Translate,
					"no" => Policy::Original,
					_ => {
						return Err(format!(
							"line {line}: expected @translate=yes or no, found {value:?}"
						));
					}
				};

				translate.replace(line)
			}
			"@localeFilterType" => {
				exclude = match value {
					"include" => false,
					"exclude" => true,
					_ => {
						return Err(format!(
							"line {line}: expected @localeFilterType=include or exclude, found {value:?}"
						));
					}
				};

				filter_type.replace(line)
			}
			_ => {
				ranges = parse_ranges(value)
					.map_err(|reason| format!("line {line}: {name} {reason}"))?;
				filter_list.replace(line)
			}
		};

		if let Some(previous) = previous {
			warnings.push(format!(
				"line {line}: repeated {name} overrides line {previous}"
			));
		}

		rule.processed.push(index + 1);
	}

	if let Some(line) = filter_list {
		// Include and Exclude describe where to translate. A filter on
		// @translate=no selects where to keep the original instead.
		if matches!(rule.policy, Policy::Original) {
			exclude = !exclude;
		}

		rule.policy = if exclude {
			Policy::Exclude(ranges)
		} else {
			Policy::Include(ranges)
		};
		rule.origin = Some(line);
	} else if let Some(line) = filter_type {
		return Err(format!(
			"line {line}: @localeFilterType requires @localeFilterList"
		));
	} else {
		rule.origin = translate;
	}

	Ok((rule, warnings))
}

fn parse_ranges(value: &str) -> Result<Vec<String>, String> {
	let list = match value
		.strip_prefix('|')
		.and_then(|rest| rest.strip_suffix('|'))
	{
		Some(list) => list,
		None if value.contains(',') => {
			return Err("requires |...| around a comma-separated list".into());
		}
		None => value,
	};

	list.split(',')
		.map(str::trim)
		.map(|range| {
			if !valid_range(range) {
				return Err(format!("contains invalid language range {range:?}"));
			}

			Ok(range.to_owned())
		})
		.collect()
}

/// RFC 4647 §2.2 accepts ranges that are not registered language tags.
fn valid_range(range: &str) -> bool {
	range.split('-').enumerate().all(|(index, subtag)| {
		if subtag == "*" {
			return true;
		}

		(1..=8).contains(&subtag.len())
			&& subtag
				.bytes()
				.all(|byte| byte.is_ascii_alphabetic() || (index > 0 && byte.is_ascii_digit()))
	})
}

/// RFC 4647 §3.3.2. The first subtag is anchored. Later comparisons may
/// skip subtags, but cannot skip an extension or private-use singleton.
fn matches_range(range: &str, locale: &str) -> bool {
	let mut tag = locale.split('-');

	for (index, wanted) in range.split('-').enumerate() {
		if index > 0 && wanted == "*" {
			continue;
		}

		loop {
			let Some(actual) = tag.next() else {
				return false;
			};

			if wanted == "*" || wanted.eq_ignore_ascii_case(actual) {
				break;
			}

			if index == 0 || actual.len() == 1 {
				return false;
			}
		}
	}

	true
}

#[cfg(test)]
#[path = "tests/rules.rs"]
mod tests;

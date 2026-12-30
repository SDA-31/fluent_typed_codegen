//! Preserve upstream hotfixes through discovery, generation and typed error wrapping.
use super::Fixture;
use crate::{BuildError, generate};

#[test]
fn hidden_directories_do_not_enter_locale_or_module_discovery() {
	let fixture = Fixture::new();
	let settings = fixture.catalogs();

	for path in [
		"data/strings/languages/.history/not-a-locale.ftl",
		"data/strings/languages/de/.history/broken.ftl",
		"data/strings/languages/fr/ui/.backup/broken.ftl",
	] {
		fixture.write(path, "invalid = {\n");
	}

	generate(&fixture.0, &fixture.0.join("generated"), &settings).unwrap();
}

#[test]
fn upstream_rust_name_collisions_remain_typed_build_errors() {
	for source in [
		"foo-bar = First\nfoo_bar = Second\n",
		"a-b = First\na =\n    .b = Second\n",
		"# $myVar (String) - First.\n# $my_var (String) - Second.\nvalue = { $myVar } { $my_var }\n",
		"# $icon (Element) - Slot.\nstring = { $icon }\n",
	] {
		let fixture = Fixture::new();
		let settings = fixture.catalogs();

		for language in ["de", "fr", "pt-BR"] {
			fixture.write(
				&format!("data/strings/languages/{language}/ui/main.ftl"),
				source,
			);
		}

		let error = generate(&fixture.0, &fixture.0.join("generated"), &settings).unwrap_err();
		let BuildError::Upstream { module, source } = error else {
			panic!("{error}");
		};

		assert_eq!(module, "ui/main.ftl");
		assert!(
			matches!(
				source.as_ref(),
				fluent_typed::BuildError::NameCollision { .. }
			),
			"{source}"
		);
		assert!(source.to_string().contains("module.ftl:"), "{source}");
	}
}

#[test]
fn non_language_folder_is_rejected_during_generation() {
	let fixture = Fixture::new();
	let settings = fixture.catalogs();
	fixture.write(
		"data/strings/languages/shared/ui/main.ftl",
		"greeting = Shared { $name }\n",
	);
	let error = generate(&fixture.0, &fixture.0.join("generated"), &settings).unwrap_err();
	assert!(matches!(error, BuildError::InvalidLocale { locale, .. } if locale == "shared"));
}

#[cfg(unix)]
#[test]
fn hidden_symlinks_still_fail_before_directory_filtering() {
	for relative in [
		"data/strings/languages/.history",
		"data/strings/languages/de/ui/.history",
	] {
		let fixture = Fixture::new();
		let settings = fixture.catalogs();
		std::os::unix::fs::symlink(
			fixture.0.join("data/strings/languages/de"),
			fixture.0.join(relative),
		)
		.unwrap();
		let error = generate(&fixture.0, &fixture.0.join("generated"), &settings).unwrap_err();
		assert!(matches!(error, BuildError::Symlink { .. }));
	}
}

#[path = "elements.rs"]
mod elements;

pub(super) const SAMPLE: &str = "\
# $enabled (Bool) - State
# $player-name (String) - Player
title = { $enabled ->
    [true] Hello { $player-name }
   *[false] Offline
    }
    .tooltip = { $player-name }
group =
    .count = { $count ->
        [one] One
       *[other] Many
    }
# $icon (Element) - Icon
# -policy (Element) - Link
notice = { $icon } See { -policy }.
-policy = Rules
";

fn sample() -> syn::File {
	let fixture = Fixture::new();
	let rust = crate::upstream::source_contract(
		"ui/main.ftl",
		"en",
		SAMPLE,
		&fixture.0,
		&Default::default(),
	)
	.unwrap();

	syn::parse_file(&rust).unwrap()
}

fn copies<T: Clone>(items: &mut Vec<T>, find: impl Fn(&T) -> bool, count: usize) {
	let index = items.iter().position(find).unwrap();
	let item = items[index].clone();
	items.splice(index..=index, std::iter::repeat_n(item, count));
}

fn alter(file: &mut syn::File, contracts: usize, methods: usize) {
	use syn::{Expr, ImplItem, Item, Member, Type, parse_quote};

	let array = file
		.items
		.iter_mut()
		.find_map(|item| {
			let Item::Static(item) = item else {
				return None;
			};
			if item.ident != "MESSAGE_CONTRACTS" {
				return None;
			}

			let Expr::Reference(reference) = item.expr.as_mut() else {
				panic!()
			};
			let Expr::Array(array) = reference.expr.as_mut() else {
				panic!()
			};

			Some(array)
		})
		.unwrap();

	let mut entries: Vec<_> = std::mem::take(&mut array.elems).into_iter().collect();

	copies(
		&mut entries,
		|expr| {
			let Expr::Struct(entry) = expr else { panic!() };
			let has = |name: &str, value: Expr| {
				entry.fields.iter().any(|f| {
					matches!(&f.member, Member::Named(id) if id == name) && f.expr == value
				})
			};

			has("message", parse_quote!("title")) && has("attribute", parse_quote!(Some("tooltip")))
		},
		contracts,
	);

	array.elems = entries.into_iter().collect();

	let items = file
		.items
		.iter_mut()
		.find_map(|item| match item {
			Item::Impl(item)
				if item.trait_.is_none()
					&& matches!(&*item.self_ty, Type::Path(t) if t.path.is_ident("L10nLanguage"))
					&& item.items.iter().any(
						|item| matches!(item, ImplItem::Fn(f) if f.sig.ident == "msg_title_tooltip"),
					) =>
			{
				Some(&mut item.items)
			}
			_ => None,
		})
		.unwrap();

	copies(
		items,
		|item| {
			matches!(item, ImplItem::Fn(f)
        if f.sig.ident == "msg_title_tooltip")
		},
		methods,
	);
}

#[test]
fn contract_and_accessor_can_be_lost_independently() {
	let original = sample();

	for (contracts, methods) in [(0, 0), (0, 1), (1, 0), (2, 1), (1, 2)] {
		let mut file = original.clone();
		alter(&mut file, contracts, methods);
		let output = prettyplease::unparse(&file);
		assert_eq!(
			output.matches("attribute: Some(\"tooltip\")").count(),
			contracts
		);
		assert_eq!(output.matches("fn msg_title_tooltip").count(), methods);
		assert!(output.contains("fn msg_group_count"));
		assert!(output.contains("fn msg_notice"));
	}
}

#[test]
fn options_match_the_dependency_in_both_generation_paths() {
	use crate::{CatalogBuildOptions, upstream};
	use fluent_typed::{BuildOptions, FtlOutputOptions, LintLevel, try_build_from_locales_folder};
	use std::fs;

	let fixture = Fixture::new();
	let manifest = fixture.catalogs();
	for language in ["de", "fr", "pt-BR"] {
		fixture.write(
			&format!("data/strings/languages/{language}/ui/main.ftl"),
			SAMPLE,
		);
	}

	for prefix in ["msg_", "tr_"] {
		for isolated in [true, false] {
			for strict in [true, false] {
				let mut options = CatalogBuildOptions::default().with_prefix(prefix);

				if !strict {
					options = options.allow_untyped_arguments();
				}

				if !isolated {
					options = options.without_bidi_isolation();
				}

				let sources = crate::discovery::discover(&fixture.0, &manifest, &options).unwrap();
				let out = fixture.0.join("generated");
				fs::create_dir_all(&out).unwrap();
				let expected = fixture.0.join("reference.rs");
				let ftl = fixture.0.join("reference.ftl");

				let reference = |path: &std::path::Path| {
					let direct = BuildOptions::default()
						.with_default_language("de")
						.with_langneg()
						.with_prefix(prefix)
						.without_format()
						.with_lint_level(if strict {
							LintLevel::Strict
						} else {
							LintLevel::Deny
						});
					let direct = if isolated {
						direct
					} else {
						direct.without_bidi_isolation()
					};
					try_build_from_locales_folder(
						direct
							.with_locales_folder(path.to_str().unwrap())
							.with_output_file_path(expected.to_str().unwrap())
							.with_ftl_output(FtlOutputOptions::single_file(ftl.to_str().unwrap())),
					)
					.unwrap();
					upstream::remove_embedded(&expected).unwrap()
				};

				let rust =
					upstream::source_contract("ui/main.ftl", "de", SAMPLE, &out, &options).unwrap();
				assert_eq!(rust, reference(&out.join("contract-inputs/de/ui/main.ftl")));
				assert!(
					rust.contains(&format!("fn {prefix}title("))
						|| rust.contains(&format!("fn {prefix}title<"))
				);
				super::super::pipeline::generate_inner(&fixture.0, &out, &manifest, &options, None)
					.unwrap();
				let root = fs::read_to_string(out.join("translations.rs")).unwrap();
				assert!(root.contains("fn dsc_title("));
				assert!(root.contains(&format!("self.owner().{prefix}title(")));
				let actual =
					fs::read_to_string(out.join("modules/ui/main/translations.rs")).unwrap();
				assert_eq!(
					actual,
					reference(&out.join(upstream::input_root(&sources)).join("ui/main"))
				);
			}
		}
	}
}

#[test]
fn only_unknown_argument_types_are_relaxed_in_build_scripts() {
	let fixture = Fixture::new();
	let settings = fixture.catalogs();
	for (source, strict, relaxed) in [
		("hello = Hi { $name }", false, true),
		(
			"# $name (Strnig) - Typo.\nhello = Hi { $name }",
			false,
			false,
		),
		("# $who (String) - Who.\nhello = Hi { $name }", false, false),
		(
			"# $name (String) - Player.\nhello = Hi { $name }",
			true,
			true,
		),
		(
			"count = { $n ->\n    [one] Single\n   *[other] Many\n    }",
			true,
			true,
		),
	] {
		for locale in ["de", "fr", "pt-BR"] {
			fixture.write(
				&format!("data/strings/languages/{locale}/ui/main.ftl"),
				&format!("{source}\n"),
			);
		}
		let options = crate::CatalogBuildOptions::default();
		for (options, success) in [
			(options.clone(), strict),
			(options.allow_untyped_arguments(), relaxed),
		] {
			let result = super::super::pipeline::generate_inner(
				&fixture.0,
				&fixture.0.join("generated"),
				&settings,
				&options,
				None,
			);
			assert_eq!(result.is_ok(), success, "{source} {options:?} {result:?}");
		}
	}
}

#[test]
fn declarations_contracts_and_public_methods_must_agree() {
	let file = sample();
	let schema = crate::schema::schema(SAMPLE).unwrap();
	let validate = |input: &syn::File| crate::message_types::methods("ui/main.ftl", &schema, input);
	assert_eq!(validate(&file).unwrap().len(), 4);
	for (contracts, methods) in [(0, 0), (0, 1), (1, 0), (2, 1), (1, 2)] {
		let mut copy = file.clone();
		alter(&mut copy, contracts, methods);
		let error = validate(&copy).err().unwrap().to_string();
		assert!(
			error.contains("ui/main.ftl") && error.contains("title.tooltip"),
			"{error}"
		);
	}

	let rust = prettyplease::unparse(&file);
	for (before, after) in [
		("AsRef<str>", "Into<u64>"),
		("enabled: bool", "enabled: i64"),
		(".msg_segments(", ".unknown("),
		("pub icon: ElementGap", "pub icon: String"),
		("pub policy: String", "policy: String"),
		("pub s2: String,", "pub s2: String, pub extra: String,"),
		("self.0.attr(", "self.0.msg("),
		("player_name.as_ref()", "enabled.as_ref()"),
	] {
		let altered = rust.replace(before, after);
		assert_ne!(altered, rust, "{before}");
		assert!(
			validate(&syn::parse_file(&altered).unwrap()).is_err(),
			"{after}"
		);
	}

	let mut indirect = schema;
	indirect.insert("title.tooltip".into(), ["title".to_owned()].into());
	assert!(crate::message_types::methods("ui/main.ftl", &indirect, &file).is_ok());
}

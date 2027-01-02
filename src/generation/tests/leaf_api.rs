use super::Fixture;
use crate::generate;
use std::fs;
use syn::{Item, UseTree, Visibility};

#[test]
fn leaves_expose_only_descriptor_modules_and_keep_private_helpers() {
	let fixture = Fixture::new();
	let settings = fixture.catalogs();
	let output = fixture.0.join("target/generated");

	for language in ["de", "fr", "pt-BR"] {
		for leaf in [
			"world",
			"type",
			"catalog-metadata",
			"validation",
			"fluent-runtime",
			"fluent-bridge",
		] {
			fixture.write(
				&format!("data/strings/languages/{language}/{leaf}.ftl"),
				"title = Example\n",
			);
		}
	}

	generate(&fixture.0, &output, &settings).unwrap();
	let source = fs::read_to_string(output.join("translations.rs")).unwrap();
	let tree = syn::parse_file(&source).unwrap();
	let public_modules: Vec<_> = tree.items.iter().filter_map(public_module_name).collect();

	assert!(public_modules.contains(&"ui".into()));
	assert!(public_modules.contains(&"world".into()));
	assert!(
		tree.items
			.iter()
			.any(|item| matches!(item, Item::Struct(ty) if ty.ident == "World"))
	);
	assert!(source.contains("mod __leaf_catalog_metadata"));
	assert!(source.contains("mod __leaf_validation"));
	assert!(source.contains("mod __leaf_type"));
	assert!(source.contains("mod __leaf_fluent_runtime"));
	assert!(source.contains("mod __leaf_fluent_bridge"));
	assert!(source.contains("pub mod main"));
	assert!(source.contains("pub mod world"));
}

#[test]
fn structured_outputs_have_leaf_prefixed_public_type_names() {
	let fixture = Fixture::new();
	let settings = fixture.catalogs();
	let output = fixture.0.join("target/generated");

	for language in ["de", "fr", "pt-BR"] {
		for leaf in ["first", "second"] {
			fixture.write(
				&format!("data/strings/languages/{language}/ui/{leaf}.ftl"),
				"# $icon (Element) - Inline icon.\nprompt = Press { $icon }\n",
			);
		}
	}

	generate(&fixture.0, &output, &settings).unwrap();
	let source = fs::read_to_string(output.join("translations.rs")).unwrap();
	let tree = syn::parse_file(&source).unwrap();
	let ui = tree
		.items
		.iter()
		.find_map(|item| match item {
			Item::Mod(module) if module.ident == "ui" => module.content.as_ref(),
			_ => None,
		})
		.unwrap();
	let aliases: Vec<_> =
		ui.1.iter()
			.filter_map(|item| {
				let Item::Use(import) = item else {
					return None;
				};
				let UseTree::Path(path) = &import.tree else {
					return None;
				};
				let UseTree::Rename(rename) = path.tree.as_ref() else {
					return None;
				};

				matches!(import.vis, Visibility::Public(_)).then(|| rename.rename.to_string())
			})
			.collect();

	assert_eq!(aliases, ["FirstPrompt", "SecondPrompt"]);
	assert_eq!(
		ui.1.iter()
			.filter_map(public_module_name)
			.collect::<Vec<_>>(),
		["first", "main", "second"]
	);
}

#[test]
fn payload_alias_collisions_report_both_source_paths() {
	for sibling in ["first-prompt-name", "first-prompt"] {
		let fixture = Fixture::new();
		let settings = fixture.catalogs();
		let output = fixture.0.join("target/generated");

		for language in ["de", "fr", "pt-BR"] {
			fixture.write(
				&format!("data/strings/languages/{language}/ui/first.ftl"),
				"# $icon (Element) - Inline icon.\nprompt-name = Press { $icon }\n",
			);
			fixture.write(
				&format!("data/strings/languages/{language}/ui/{sibling}.ftl"),
				"# $icon (Element) - Inline icon.\nname = Press { $icon }\n",
			);
		}

		let error = generate(&fixture.0, &output, &settings)
			.unwrap_err()
			.to_string();

		assert!(error.contains("FirstPromptName"), "{error}");
		assert!(error.contains("ui/first.ftl"), "{error}");
		assert!(error.contains(&format!("ui/{sibling}")), "{error}");
		assert!(error.contains("collides"), "{error}");
		assert!(!output.join("translations.rs").exists());
	}
}

#[test]
fn same_payload_alias_is_allowed_in_independent_groups() {
	let fixture = Fixture::new();
	let settings = fixture.catalogs();
	let output = fixture.0.join("target/generated");

	for language in ["de", "fr", "pt-BR"] {
		for group in ["left", "right"] {
			fixture.write(
				&format!("data/strings/languages/{language}/{group}/hud.ftl"),
				"# $icon (Element) - Inline icon.\nprompt = Press { $icon }\n",
			);
		}
	}

	generate(&fixture.0, &output, &settings).unwrap();
	let source = fs::read_to_string(output.join("translations.rs")).unwrap();

	assert_eq!(source.matches("Prompt as HudPrompt").count(), 2);
}

fn public_module_name(item: &Item) -> Option<String> {
	let Item::Mod(module) = item else {
		return None;
	};

	matches!(module.vis, Visibility::Public(_)).then(|| module.ident.to_string())
}

#[test]
fn descriptor_calls_enforce_lifetimes_access_and_types() {
	let fixture = Fixture::new();
	let settings = fixture.catalogs();
	let output = fixture.0.join("generated");
	let attrs = [
		"clone",
		"clone-from",
		"into",
		"try-into",
		"to-owned",
		"clone-into",
		"info",
		"owner",
		"format",
		"try-format",
		"type",
		"gen",
		"self",
	];
	let mut ftl = "# $name (String) - Player.\ngreeting = Hello { $name }\naction =\n".to_owned();
	for field in attrs {
		ftl.push_str(&format!("    .{field} = Details\n"));
	}
	for language in ["de", "fr", "pt-BR"] {
		fixture.write(
			&format!("data/strings/languages/{language}/ui/main.ftl"),
			&ftl,
		);
	}
	generate(&fixture.0, &output, &settings).unwrap();
	let path = env!("CARGO_MANIFEST_DIR").replace('\\', "/");
	fixture.write(
		"Cargo.toml",
		&format!(
			r#"[package]
name = "descriptor-probe"
version = "0.1.0"
edition = "2024"
[workspace]
[dependencies]
l10n = {{package="fluent_typed_codegen",path={path:?},default-features=false,features=["runtime"]}}
"#
		),
	);
	let probe = |code: &str| {
		fixture.write(
			"src/lib.rs",
			&format!(
				r#"
pub mod texts {{
    use l10n as __fluent_codegen;
    use l10n::fluent_typed;
    include!("../generated/translations.rs");
}}
pub fn check(hud:&texts::ui::Main) {{
    let mut d = hud.dsc_action();
    let limited = hud.__as_partial();
    let group = texts::Ui::__from_partial_parts(hud.locale(), limited.clone()).unwrap();
    {code}
}}"#
			),
		);
		super::loading::run_cargo(&fixture, &["check", "--quiet", "--offline"])
	};
	let valid = probe(
		r#"
let _: Result<String, l10n::FormatError> = limited.dsc_action().clone.try_format();
let _: &texts::Partial<texts::ui::Main> = limited.dsc_action().clone.owner();
let _: Result<String, l10n::FormatError> = group.main().dsc_greeting().try_format("Ada");
let copy = d.clone();
d.clone_from(&copy);
let _: texts::ui::main::Action<'_> = d.into();
let _: texts::ui::main::Action<'_> = d.try_into().unwrap();
d.to_owned().clone_into(&mut d);
let hint = hud.dsc_action().clone;
let _: Result<String, l10n::fluent_typed::L10nError> = d._try_format.try_format();
let _ = (hint.format(), d.clone_from.format(), d.into.format(), d.try_into.format(),
    d.to_owned.format(), d.clone_into.format(), d._info.format(), d._owner.format(),
    d._format.format(), d.r#type.format(), d.r#gen.format(), d._self.format());
"#,
	);
	assert!(
		valid.status.success(),
		"{}",
		String::from_utf8_lossy(&valid.stderr)
	);
	for (code, reason) in [
		("limited.msg_greeting(42);", "E0599"),
		("limited.dsc_greeting().format(42);", "E0599"),
		("limited.dsc_action().clone.format();", "E0599"),
		("limited.dsc_greeting().owner().msg_greeting(42);", "E0599"),
		(
			"limited.dsc_action().clone.owner().msg_greeting(42);",
			"E0599",
		),
		("group.main().msg_greeting(42);", "E0599"),
		("limited.dsc_action().try_format();", "E0599"),
		("let _ = &*limited;", "E0614"),
		("let _ = limited.module;", "E0616"),
		("limited.dsc_action().info = d.info;", "E0594"),
		("limited.dsc_greeting().try_format(42);", "E0277"),
		("d.format();", "E0599"),
		("d.try_format();", "E0599"),
		("hud.try_msg_greeting(\"Ada\");", "E0599"),
		("d.clone = hud.dsc_action().clone;", "E0594"),
		("d.info = hud.dsc_greeting().info;", "E0594"),
		("hud.dsc_greeting().format(42);", "E0277"),
		("hud.dsc_greeting().try_format(42);", "E0277"),
		(
			"let hint = { let tmp = hud.clone(); tmp.dsc_action().clone }; hint.format();",
			"E0597",
		),
	] {
		let result = probe(code);
		let err = String::from_utf8_lossy(&result.stderr);
		assert!(
			!result.status.success() && err.contains(reason),
			"{code}: {err}"
		);
	}
}

#[test]
fn descriptor_format_matches_upstream_under_all_build_options() {
	use crate::{CatalogBuildOptions, generation::pipeline::generate_inner};

	let fixture = Fixture::new();
	let settings = fixture.catalogs();
	let out = fixture.0.join("generated");
	let path = env!("CARGO_MANIFEST_DIR").replace('\\', "/");
	fixture.write(
		"Cargo.toml",
		&format!(
			r#"[package]
name = "descriptor-parity"
version = "0.1.0"
edition = "2024"
[workspace]
[dependencies]
l10n = {{package="fluent_typed_codegen",path={path:?},default-features=false,features=["runtime"]}}
"#
		),
	);

	for relaxed in [false, true] {
		let mut source = super::upstream::SAMPLE.to_owned();
		source.push_str("# $icon (Element)\n# $name (String)\nwelcome = { $name } { $icon }\n");
		if relaxed {
			source.push_str("unknown = { $value }\n");
			source.push_str("# $name (String)\nmixed = { $name } { $value }\n");
		}
		for lang in ["de", "fr", "pt-BR"] {
			fixture.write(
				&format!("data/strings/languages/{lang}/ui/main.ftl"),
				&source,
			);
		}
		for (direct, desc) in [("msg_", "dsc_"), ("tr_", "inspect_")] {
			for isolate in [true, false] {
				let mut options = CatalogBuildOptions::default()
					.with_prefix(direct)
					.with_descriptor_prefix(desc);
				if !isolate {
					options = options.without_bidi_isolation();
				}
				if relaxed {
					options = options.allow_untyped_arguments();
				}
				generate_inner(&fixture.0, &out, &settings, &options, None).unwrap();
				let unknown = if relaxed {
					r#"
let d=h.dsc_unknown();
{
    let word=String::from("Ada");
    assert_eq!(d.format(word.as_str()),h.msg_unknown(word.as_str()));
    assert_eq!(d.try_format(word.as_str()).unwrap(),h.msg_unknown(word.as_str()));
}
assert_eq!(d.format(32),h.msg_unknown(32));
assert_eq!(d.try_format(32).unwrap(),h.msg_unknown(32));
assert_eq!(limited.dsc_unknown().try_format(32).unwrap(),h.msg_unknown(32));

let mixed = h.dsc_mixed();
let expected = h.msg_mixed(String::from("Ada"), "ready");
assert_eq!(mixed.format("Ada", "ready"), expected);
assert_eq!(mixed.try_format(String::from("Ada"), "ready").unwrap(), expected);
"#
				} else {
					""
				};
				let app = r#"
pub mod texts {
    use l10n as __fluent_codegen;
    use l10n::fluent_typed;
    include!("../generated/translations.rs");
}
fn main() {
    for &locale in texts::Locale::iter() {
        let h=texts::ui::Main::from_manifest(locale,&texts::embed_manifest!()).unwrap();
        let limited=h.__as_partial();
        let d=h.dsc_title();
        let title=limited.dsc_title();
        assert_eq!(title.try_format(true,"Ada").unwrap(),h.msg_title(true,"Ada"));
        assert_eq!(title.tooltip.try_format("Ada").unwrap(),h.msg_title_tooltip("Ada"));
        assert_eq!(limited.dsc_group().count.try_format(0.5).unwrap(),h.msg_group_count(0.5));
        assert_eq!(limited.dsc_notice().try_format().unwrap(),h.msg_notice());
        assert_eq!(limited.dsc_welcome().try_format("Ada").unwrap(),h.msg_welcome("Ada"));

        struct MustNotConvert;

        impl From<MustNotConvert> for l10n::fluent_typed::prelude::FluentNumber {
            fn from(_: MustNotConvert) -> Self {
                panic!("an excluded number reached Fluent")
            }
        }

        let missing = texts::ui::Main::new_partial(locale, "title = Partial\nnotice = { $icon } See { -policy }.\n-policy = Rules\n").unwrap();
        assert!(matches!(missing.dsc_group().count.try_format(MustNotConvert), Err(l10n::FormatError::Excluded(_))));
        let source = @SOURCE@.replace("[true]", "[yes]");
        let old = texts::ui::Main::new_partial(locale, source).unwrap();
        let error = old.dsc_title().tooltip.try_format("Ada").unwrap_err();
        assert!(matches!(error.l10n_error(), Some(l10n::fluent_typed::L10nError::Validation { .. })));
        assert_eq!(old.dsc_group().count.try_format(2).unwrap(),h.msg_group_count(2));

        assert_eq!(d.format(true,"Ada"),h.msg_title(true,"Ada"));
        assert_eq!(d.format(false,String::from("Ada")),h.msg_title(false,"Ada"));
        assert_eq!(d.try_format(true,String::from("Ada")).unwrap(),h.msg_title(true,"Ada"));
        assert_eq!(d.try_format(false,"Ada").unwrap(),h.msg_title(false,"Ada"));
        assert_eq!(d.tooltip.try_format("Ada").unwrap(),h.msg_title_tooltip("Ada"));
        let c=h.dsc_group().count;
        assert_eq!(c.format(2),h.msg_group_count(2));
        assert_eq!(c.format(0.5),h.msg_group_count(0.5));
        assert_eq!(c.try_format(2).unwrap(),h.msg_group_count(2));
        assert_eq!(c.try_format(0.5).unwrap(),h.msg_group_count(0.5));
        assert_eq!(h.dsc_notice().try_format().unwrap(),h.msg_notice());
        assert_eq!(h.dsc_welcome().try_format("Ada").unwrap(),h.msg_welcome("Ada"));
        let markers=h.dsc_notice().info.elements;
        assert!(!markers[0].is_term && markers[1].is_term);
        @UNKNOWN@
    }
}"#
				.replace("@UNKNOWN@", unknown)
                .replace("@SOURCE@", &format!("{source:?}"))
				.replace("dsc_", desc)
				.replace("msg_", direct);
				fixture.write("src/main.rs", &app);
				let run = super::loading::run_cargo(&fixture, &["run", "--offline", "--quiet"]);
				assert!(
					run.status.success(),
					"{options:?}: {}",
					String::from_utf8_lossy(&run.stderr)
				);
			}
		}
	}
}

#[test]
fn build_rejects_deep_nesting_before_preparing_catalogs() {
	let fixture = Fixture::new();
	let settings = fixture.catalogs();
	let output = fixture.0.join("target/generated");
	let source = format!("title = {}1{}\n", "{ ".repeat(5000), " }".repeat(5000));
	fixture.write("data/strings/languages/de/ui/main.ftl", &source);

	let error = generate(&fixture.0, &output, &settings).unwrap_err();
	assert!(error.to_string().contains("nested"), "{error}");
	assert!(!output.join("translations.rs").exists());
}

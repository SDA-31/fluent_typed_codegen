# Generate a shared screen title API

Run `cargo run --locked --manifest-path examples/extension/Cargo.toml` from
the repository root. The English and Spanish screens each show two menu
titles followed by Ada's profile.

1. [Inventory](locales/en/inventory.ftl) and [Map](locales/en/map.ftl) have
   a plain `title` with a `.tooltip`. [Profile](locales/en/profile.ftl)
   needs a player's name.
2. [The build script](build.rs) checks the generated call signatures.
   For each title that returns a string and takes no arguments, it generates
   a `HasTitle` implementation and adds the screen to `Translations::titles()`.
3. [The library](src/lib.rs) includes `adapter.rs` so the application can call
   those methods. The standard `translations!` macro includes the plain
   catalog in `translations.rs`.
4. [The application](src/main.rs) prints the menu titles and supplies
   the name to `profile().msg_title("Ada")` separately.

To try the extension's own validation, remove `.tooltip` from both map
files and rebuild. The extension identifies `map.ftl` and explains which
attribute it needs. Restore the attributes and rebuild to continue.

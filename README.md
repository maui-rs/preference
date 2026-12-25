# Preference

English · [简体中文](https://github.com/maui-rs/preference/blob/main/README-ZH.md)

Store small settings in [MAUI](https://maui.rs). Read and write booleans, signed 64-bit integers, floating-point values, strings and lists of strings.

## Getting started

Run this command in your MAUI project directory.

```sh
maui add preference
```

## Usage

Use `cx.service` in a MAUI view to obtain the plugin service. The snippet uses the application context `cx`.

```rust
use preference::Preference;

let prefs = cx.service::<Preference>().expect("preference");
let count = prefs.read::<i64>("count").await?.unwrap_or(0);
prefs.set("count", count + 1).await?;
let cache = prefs.cached().await?;
let keys = cache.keys();
```

Use `cached()` for an independent snapshot or `shared_cache()` to share changes across clones of the same store. `cached_with(values)` loads visible entries into an existing `CacheValues` map. Call `reload()` after writes made outside the cache.

## Platforms and configuration

This plugin supports Android, iOS, macOS, tvOS, watchOS, Windows, Linux, FreeBSD, HarmonyOS, Web and WeChat Mini Programs.

Open a store with `Options` to choose its name, key prefix and allowed keys. `edit` groups multiple changes. `copy_from` records a completion key so a migration can be retried. Call `reload` on a cache after changes from another process. Use `Preference::memory()` in tests.

Android uses DataStore by default and also supports SharedPreferences. Apple uses UserDefaults, including named suites. HarmonyOS uses ArkData Preferences. Desktop stores are backed by files. Web uses local storage and WeChat uses its storage API.

Keep passwords and access tokens in secure platform storage.

## Inspect preferences

Enable the optional `devtools` feature and add `cx.new(|_| preference::Inspector::new(&prefs))` to a developer view. The inspector lists stores opened through this service. Select a store to inspect types, add values, edit entries or delete keys. Call `reload` on existing caches after edits. The inspector is disabled by default.

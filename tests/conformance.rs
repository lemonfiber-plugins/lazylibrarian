//! Every conformance recording, held to the one judge the core reads recordings with, the
//! contracts the adapter says it speaks, the release it says its recordings were taken
//! from, and the image and version its manifest names.

use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn manifest() -> toml::Table {
    std::fs::read_to_string(root().join("plugin.toml"))
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or_default()
}

fn services() -> Vec<toml::Table> {
    manifest()
        .get("service")
        .and_then(toml::Value::as_array)
        .map(|services| {
            services
                .iter()
                .filter_map(|one| one.as_table().cloned())
                .collect()
        })
        .unwrap_or_default()
}

fn text(table: &toml::Table, field: &str) -> String {
    table
        .get(field)
        .and_then(toml::Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn adapter() -> toml::Table {
    services()
        .into_iter()
        .find(|one| one.contains_key("speaks"))
        .unwrap_or_default()
}

fn fronted() -> toml::Table {
    let fronted = text(&adapter(), "fronts");
    services()
        .into_iter()
        .find(|one| text(one, "id") == fronted)
        .unwrap_or_default()
}

#[test]
fn every_case_the_manifest_declares_passes_the_judge_the_core_reads_recordings_with() {
    assert_eq!(
        lemonfiber_plugin::conformance::unpassed(&root()),
        Vec::<String>::new()
    );
}

#[test]
fn the_manifest_names_the_image_and_version_this_crate_publishes() {
    assert_eq!(
        text(&adapter(), "image"),
        format!(
            "ghcr.io/{}",
            env!("CARGO_PKG_REPOSITORY").trim_start_matches("https://github.com/")
        )
    );
    let version = manifest()
        .get("plugin")
        .and_then(toml::Value::as_table)
        .map(|plugin| text(plugin, "version"))
        .unwrap_or_default();
    assert_eq!(version, env!("CARGO_PKG_VERSION"));
}

#[test]
fn the_adapter_names_the_release_its_upstream_is_built_on_and_the_digest_its_recordings_were_taken_from(
) {
    let upstream = fronted();
    let release = upstream
        .get("built_on")
        .and_then(toml::Value::as_table)
        .map_or_else(
            || text(&upstream, "tag"),
            |built_on| text(built_on, "release"),
        );
    assert_eq!(
        lazylibrarian_adapter::adapter::about()
            .releases
            .iter()
            .map(|one| (one.version.clone(), one.digest.clone()))
            .collect::<Vec<_>>(),
        [(release, text(&upstream, "digest"))]
    );
}

#[test]
fn the_adapter_says_it_speaks_each_contract_exactly_as_the_manifest_names_it() {
    assert_eq!(
        lemonfiber_plugin::conformance::unsaid(
            &root(),
            "lazylibrarian-adapter",
            &lazylibrarian_adapter::adapter::about().speaks
        ),
        Vec::<String>::new()
    );
}

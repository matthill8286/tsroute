#![allow(dead_code)]
//! Versioned exports and `#[deprecated]` passthrough.

use std::path::{Path, PathBuf};

use axum::{extract::Path as AxPath, Json};
use serde::Serialize;
use ts_rs::TS;

#[derive(Serialize, TS)]
pub struct TodoV1 {
    pub id: u64,
    pub title: String,
}

#[derive(Serialize, TS)]
pub struct TodoV2 {
    pub id: u64,
    pub title: String,
    pub done: bool,
}

pub mod v1 {
    use super::*;

    /// Get one todo.
    #[deprecated(since = "2.0.0", note = "Use the v2 `getTodo` instead.")]
    #[tsroute::get("/v1/todos/{id}")]
    pub async fn get_todo(AxPath(id): AxPath<u64>) -> Json<TodoV1> {
        Json(TodoV1 {
            id,
            title: String::new(),
        })
    }

    #[deprecated]
    #[tsroute::delete("/v1/todos/{id}")]
    pub async fn delete_todo(AxPath(_id): AxPath<u64>) {}
}

pub mod v2 {
    use super::*;

    /// Get one todo.
    #[tsroute::get("/v2/todos/{id}")]
    pub async fn get_todo(AxPath(id): AxPath<u64>) -> Json<TodoV2> {
        Json(TodoV2 {
            id,
            title: String::new(),
            done: false,
        })
    }
}

/// Not in any version, so a versioned export leaves it out.
#[tsroute::get("/internal/health")]
async fn health() -> &'static str {
    "ok"
}

fn render(e: tsroute::Exporter) -> Vec<(PathBuf, String)> {
    e.render().unwrap()
}

fn file<'a>(out: &'a [(PathBuf, String)], path: &str) -> &'a str {
    out.iter()
        .find(|(p, _)| p == Path::new(path))
        .map(|(_, c)| c.as_str())
        .unwrap_or_else(|| panic!("{path} not rendered"))
}

#[test]
fn routes_macro_accepts_deprecated_handlers() {
    let _router: axum::Router = tsroute::routes![v1::get_todo, v1::delete_todo, v2::get_todo];
}

#[test]
fn one_output_set_per_version() {
    let out = render(
        tsroute::Exporter::new()
            .client("web/api/client.ts")
            .react_query("web/api/hooks.ts")
            .zod("web/api/schemas.ts")
            .version("v1", "versioning::v1")
            .version("v2", "versioning::v2"),
    );
    let paths: Vec<_> = out.iter().map(|(p, _)| p.to_str().unwrap()).collect();
    assert_eq!(
        paths,
        [
            "web/api/v1/client.ts",
            "web/api/v1/hooks.ts",
            "web/api/v1/schemas.ts",
            "web/api/v2/client.ts",
            "web/api/v2/hooks.ts",
            "web/api/v2/schemas.ts",
        ]
    );

    let v1 = file(&out, "web/api/v1/client.ts");
    let v2 = file(&out, "web/api/v2/client.ts");
    // The same handler name is allowed once per version.
    assert!(v1.contains("getTodo: (") && v1.contains("/v1/todos/"));
    assert!(v2.contains("getTodo: (") && v2.contains("/v2/todos/"));
    assert!(v1.contains("TodoV1") && !v1.contains("TodoV2"));
    assert!(v2.contains("TodoV2") && !v2.contains("TodoV1"));
    // Routes outside every version module are left out.
    assert!(!v1.contains("health") && !v2.contains("health"));
    // Hooks import their own version's client.
    assert!(file(&out, "web/api/v1/hooks.ts").contains("from \"./client\""));
}

#[test]
fn import_overrides_fill_in_the_version() {
    let out = render(
        tsroute::Exporter::new()
            .client("web/api/client.ts")
            .react_query("web/hooks/api.ts")
            .react_query_import("@/api/{version}/client")
            .version("v1", "versioning::v1")
            .version("v2", "versioning::v2"),
    );
    assert!(file(&out, "web/hooks/v1/api.ts").contains("from \"@/api/v1/client\""));
    assert!(file(&out, "web/hooks/v2/api.ts").contains("from \"@/api/v2/client\""));
}

#[test]
fn duplicate_version_names_are_rejected() {
    let err = tsroute::Exporter::new()
        .client("web/api/client.ts")
        .version("v1", "versioning::v1")
        .version("v1", "versioning::v2")
        .render()
        .unwrap_err();
    assert!(err.to_string().contains("`v1` is configured twice"));
}

#[test]
fn same_names_conflict_without_versions() {
    let err = tsroute::Exporter::new()
        .client("web/api/client.ts")
        .render()
        .unwrap_err();
    assert!(err.to_string().contains("`getTodo`"));
}

#[test]
fn deprecated_handlers_get_jsdoc() {
    let out = render(
        tsroute::Exporter::new()
            .client("web/api/client.ts")
            .react_query("web/api/hooks.ts")
            .version("v1", "versioning::v1"),
    );
    for path in ["web/api/v1/client.ts", "web/api/v1/hooks.ts"] {
        let ts = file(&out, path);
        let with_note = "   * @deprecated Use the v2 `getTodo` instead.\n";
        assert!(ts.contains(with_note), "{path}:\n{ts}");
        // No note: a bare tag with no trailing space.
        assert!(ts.contains("   * @deprecated\n"), "{path}:\n{ts}");
    }

    let v2 = render(
        tsroute::Exporter::new()
            .client("web/api/client.ts")
            .version("v2", "versioning::v2"),
    );
    assert!(!file(&v2, "web/api/v2/client.ts").contains("@deprecated"));
}

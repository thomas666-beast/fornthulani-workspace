//! Templates for `generate model | migration | request | resource`.

use super::render;
use crate::names::{Field, FieldType};

fn quoted_list(items: impl Iterator<Item = String>) -> String {
    items
        .map(|i| format!("\"{i}\""))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn model(pascal: &str, table: &str, fields: &[Field], owned: bool) -> String {
    let mut field_lines = String::new();
    if owned {
        // set from the token in the controller, never from the request body
        field_lines.push_str("    /// Owner (`users.id`). Not fillable: set from the signed-in user.\n    pub user_id: i64,\n");
    }
    for f in fields {
        let ty = if f.nullable {
            format!("Option<{}>", f.rust_type())
        } else {
            f.rust_type().to_string()
        };
        field_lines.push_str(&format!("    pub {}: {ty},\n", f.name));
    }
    let fillable = quoted_list(fields.iter().map(|f| f.name.clone()));
    let bools = quoted_list(
        fields
            .iter()
            .filter(|f| f.ty == FieldType::Bool)
            .map(|f| f.name.clone()),
    );
    let casts: Vec<String> = fields
        .iter()
        .filter_map(|f| f.cast().map(|c| format!("(\"{}\", {c})", f.name)))
        .collect();
    let (import, casts_block) = if casts.is_empty() {
        (
            "use fornthulani_plugin_orm::Model;".to_string(),
            String::new(),
        )
    } else {
        (
            "use fornthulani_plugin_orm::{Cast, Model};".to_string(),
            format!(
                "\n    /// How columns are converted when read and written.\n    const CASTS: &'static [(&'static str, Cast)] = &[{}];\n",
                casts.join(", ")
            ),
        )
    };
    render(
        r##"__IMPORT__
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct __PASCAL__ {
    pub id: Option<i64>,
__FIELDS__    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

impl Model for __PASCAL__ {
    const TABLE: &'static str = "__TABLE__";

    /// Mass-assignment allow-list: only these keys can be set through
    /// `create()` / `update()`. Add a column here deliberately.
    const FILLABLE: &'static [&'static str] = &[__FILLABLE__];

    /// Columns removed from `public_json()` (e.g. "password").
    const HIDDEN: &'static [&'static str] = &[];

    /// `bool` columns (SQLite stores 0/1).
    const BOOLS: &'static [&'static str] = &[__BOOLS__];
__CASTS__
    fn id(&self) -> Option<i64> {
        self.id
    }
}
"##,
        &[
            ("PASCAL", pascal),
            ("TABLE", table),
            ("FIELDS", field_lines.as_str()),
            ("FILLABLE", fillable.as_str()),
            ("BOOLS", bools.as_str()),
            ("IMPORT", import.as_str()),
            ("CASTS", casts_block.as_str()),
        ],
    )
}

pub fn migration(table: &str, fields: &[Field], owned: bool) -> String {
    let mut cols = String::new();
    if owned {
        cols.push_str(
            "        t.foreign_id(\"user_id\").constrained(\"users\").cascade_on_delete();\n",
        );
        cols.push_str("        t.index(&[\"user_id\"]);\n");
    }
    for f in fields {
        cols.push_str(&format!("        {};\n", f.column()));
        if f.ty == FieldType::Foreign {
            cols.push_str(&format!("        t.index(&[\"{}\"]);\n", f.name));
        }
    }
    render(
        r##"use fornthulani_plugin_orm::{Executor, OrmResult, Schema};

pub fn up(db: &dyn Executor) -> OrmResult<()> {
    Schema::create(db, "__TABLE__", |t| {
        t.id();
__COLUMNS__        t.timestamps();
    })
}

pub fn down(db: &dyn Executor) -> OrmResult<()> {
    Schema::drop_if_exists(db, "__TABLE__")
}
"##,
        &[("TABLE", table), ("COLUMNS", cols.as_str())],
    )
}

pub fn blank_migration() -> String {
    r##"use fornthulani_plugin_orm::{Executor, OrmResult};

pub fn up(_db: &dyn Executor) -> OrmResult<()> {
    // Schema::create(db, "table", |t| { ... })
    Ok(())
}

pub fn down(_db: &dyn Executor) -> OrmResult<()> {
    Ok(())
}
"##
    .to_string()
}

pub fn request(pascal: &str, table: &str, fields: &[Field]) -> String {
    let mut store_fields = String::new();
    let mut store_rules = String::new();
    let mut update_fields = String::new();
    let mut update_rules = String::new();

    for f in fields {
        // On create, bool columns have a default, so they are optional.
        let optional_on_store = f.nullable || f.ty == FieldType::Bool;
        let rust = f.rust_type();

        if optional_on_store {
            store_fields.push_str(&format!(
                "    #[serde(skip_serializing_if = \"Option::is_none\")]\n    pub {}: Option<{rust}>,\n",
                f.name
            ));
            store_rules.push_str(&format!(
                "            .field(\"{}\", \"nullable|{}\")\n",
                f.name,
                f.type_rule()
            ));
        } else {
            store_fields.push_str(&format!("    pub {}: {rust},\n", f.name));
            store_rules.push_str(&format!(
                "            .field(\"{}\", \"required|{}\")\n",
                f.name,
                f.type_rule()
            ));
        }

        update_fields.push_str(&format!(
            "    #[serde(skip_serializing_if = \"Option::is_none\")]\n    pub {}: Option<{rust}>,\n",
            f.name
        ));
        let presence = if f.nullable {
            "sometimes|nullable"
        } else {
            "sometimes|required"
        };
        update_rules.push_str(&format!(
            "            .field(\"{}\", \"{presence}|{}\")\n",
            f.name,
            f.type_rule()
        ));
    }

    let nullable = quoted_list(fields.iter().filter(|f| f.nullable).map(|f| f.name.clone()));
    render(
        r##"use fornthulani_plugin_validate::{FormRequest, Rules};
use serde::{Deserialize, Serialize};

/// Input for `POST /__TABLE__`.
#[derive(Debug, Serialize, Deserialize)]
pub struct Store__PASCAL__ {
__STORE_FIELDS__}

impl FormRequest for Store__PASCAL__ {
    fn rules() -> Rules {
        Rules::new()
__STORE_RULES__    }

    // Return false to answer 403 before validating:
    // fn authorize(req: &fornthulani::Request) -> bool { req.bearer_token().is_some() }
}

/// Input for `PUT|PATCH /__TABLE__/:id`. Only the fields that were sent
/// are validated and written.
#[derive(Debug, Serialize, Deserialize)]
pub struct Update__PASCAL__ {
__UPDATE_FIELDS__}

impl Update__PASCAL__ {
    /// Fields a client may clear by sending `null`.
    pub const NULLABLE: &'static [&'static str] = &[__NULLABLE__];
}

impl FormRequest for Update__PASCAL__ {
    fn rules() -> Rules {
        Rules::new()
__UPDATE_RULES__    }
}
"##,
        &[
            ("PASCAL", pascal),
            ("TABLE", table),
            ("STORE_FIELDS", store_fields.as_str()),
            ("STORE_RULES", store_rules.as_str()),
            ("UPDATE_FIELDS", update_fields.as_str()),
            ("UPDATE_RULES", update_rules.as_str()),
            ("NULLABLE", nullable.as_str()),
        ],
    )
}

/// Flat names: `controller("post", "Post", "posts", .., "post", "posts")`.
/// In a folder (`g resource admin/Post`): `req_mod = "admin::post"`,
/// `url = "admin/posts"`.
#[allow(clippy::too_many_arguments)]
pub fn controller(
    snake: &str,
    pascal: &str,
    table: &str,
    fields: &[Field],
    owned: bool,
    req_mod: &str,
    url: &str,
) -> String {
    let store = if owned {
        r##"    let user = policies::authorize_class::<__PASCAL__>(req, Ability::Create)?;
    let input: Store__PASCAL__ = req.validated()?;
    // The owner comes from the token, never from the request body.
    let mut attrs = serde_json::to_value(&input).map_err(|e| ThulaniError::Internal(e.to_string()))?;
    attrs["user_id"] = serde_json::json!(user.id);
    let item = __PASCAL__::force_create(&attrs)?;"##
    } else {
        r##"    policies::authorize_class::<__PASCAL__>(req, Ability::Create)?;
    let input: Store__PASCAL__ = req.validated()?;
    let item = __PASCAL__::create(&input)?;"##
    };
    let mut sortable = vec!["id".to_string(), "created_at".to_string()];
    sortable.extend(
        fields
            .iter()
            .filter(|f| f.sortable())
            .map(|f| f.name.clone()),
    );
    let sortable = quoted_list(sortable.into_iter());
    render(
        r##"use fornthulani::{Params, Request, Response, Status, ThulaniError};
use fornthulani_plugin_orm::Model;
use fornthulani_plugin_policy::Ability;
use fornthulani_plugin_validate::ValidateExt;

use crate::models::__SNAKE__::__PASCAL__;
use crate::policies;
use crate::requests::__REQ_MOD__::{Store__PASCAL__, Update__PASCAL__};

// Who may do what is decided in `src/policies/__SNAKE___policy.rs`.
// Reads are public. To make them private, add `.with(auth::required())`
// to the routes and `policies::authorize(req, Ability::View, &item)?;` here.

/// GET /__URL__?page=1&per_page=15&sort=-created_at
pub fn index(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
    let page = req.query_param("page").and_then(|p| p.parse().ok()).unwrap_or(1);
    let per_page = req.query_param("per_page").and_then(|p| p.parse().ok()).unwrap_or(15);

    // `sort` is client input: it must be in this allow-list.
    let results = __PASCAL__::query()
        .sort_by(req.query_param("sort").as_deref(), &[__SORTABLE__], ("id", "desc"))
        .paginate(page, per_page)?;
    Ok(results.json_response())
}

/// GET /__URL__/:id
pub fn show(_: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let item = __PASCAL__::find_or_fail(params.parse("id")?)?;
    Ok(item.json_response(Status::OK))
}

/// POST /__URL__
pub fn store(req: &Request, _: &Params) -> Result<Response, ThulaniError> {
__STORE__
    Ok(item.json_response(Status::CREATED))
}

/// PUT|PATCH /__URL__/:id
pub fn update(req: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let mut item = __PASCAL__::find_or_fail(params.parse("id")?)?;
    policies::authorize(req, Ability::Update, &item)?;
    let input: Update__PASCAL__ = req.validated()?;
    item.update(&changes(req, &input)?)?;
    Ok(item.json_response(Status::OK))
}

/// The columns to write: the fields that were sent, plus `null` for the
/// nullable fields the client explicitly cleared (`{"note": null}`).
fn changes(req: &Request, input: &Update__PASCAL__) -> Result<serde_json::Value, ThulaniError> {
    let mut out = serde_json::to_value(input).map_err(|e| ThulaniError::Internal(e.to_string()))?;
    if let (Some(sent), Some(out)) = (req.input()?.as_object(), out.as_object_mut()) {
        for (key, value) in sent {
            if value.is_null() && Update__PASCAL__::NULLABLE.contains(&key.as_str()) {
                out.insert(key.clone(), serde_json::Value::Null);
            }
        }
    }
    Ok(out)
}

/// DELETE /__URL__/:id
pub fn destroy(req: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let item = __PASCAL__::find_or_fail(params.parse("id")?)?;
    policies::authorize(req, Ability::Delete, &item)?;
    item.delete()?;
    Ok(Response::empty(Status::NO_CONTENT))
}
"##,
        &[
            ("STORE", store),
            ("SNAKE", snake),
            ("TABLE", table),
            ("PASCAL", pascal),
            ("SORTABLE", sortable.as_str()),
            ("REQ_MOD", req_mod),
            ("URL", url),
        ],
    )
}

/// Flat names: `routes("post", "post", "posts", "posts")`. In a folder
/// (`g resource admin/Post`): `routes("admin::post", "post", "posts",
/// "admin.posts")`; the folder's `router.group("/admin", ..)` adds the prefix.
pub fn routes(ctrl_mod: &str, leaf: &str, path: &str, name: &str) -> String {
    render(
        r##"use fornthulani::Router;

use crate::controllers::__CTRL_MOD__;
use crate::plugins::auth;

/// Reads are public. Writes need `Authorization: Bearer <token>` from
/// `POST /login`. Remove `.with(auth::required())` to open a route.
pub fn register(router: &mut Router) {
    router.get("/__PATH__", __LEAF__::index).name("__NAME__.index");
    router.get("/__PATH__/:id", __LEAF__::show).name("__NAME__.show");
    router
        .post("/__PATH__", __LEAF__::store)
        .with(auth::required())
        .name("__NAME__.store");
    router
        .put("/__PATH__/:id", __LEAF__::update)
        .with(auth::required())
        .name("__NAME__.update");
    router
        .patch("/__PATH__/:id", __LEAF__::update)
        .with(auth::required());
    router
        .delete("/__PATH__/:id", __LEAF__::destroy)
        .with(auth::required())
        .name("__NAME__.destroy");
}
"##,
        &[
            ("CTRL_MOD", ctrl_mod),
            ("LEAF", leaf),
            ("PATH", path),
            ("NAME", name),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::parse_fields;

    fn fields() -> Vec<Field> {
        parse_fields(&[
            "title:string".into(),
            "body:text?".into(),
            "published:bool".into(),
            "views:integer".into(),
        ])
        .unwrap()
    }

    fn balanced(s: &str) -> bool {
        let mut depth = 0i32;
        for c in s.chars() {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            if depth < 0 {
                return false;
            }
        }
        depth == 0
    }

    #[test]
    fn model_template() {
        let s = model("Post", "posts", &fields(), false);
        assert!(s.contains("pub struct Post {"));
        assert!(s.contains("pub title: String,"));
        assert!(s.contains("pub body: Option<String>,"));
        assert!(s.contains("pub published: bool,"));
        assert!(s.contains("&[\"title\", \"body\", \"published\", \"views\"]"));
        assert!(s.contains("BOOLS: &'static [&'static str] = &[\"published\"]"));
        assert!(!s.contains("__"));
        assert!(balanced(&s));
    }

    #[test]
    fn migration_template() {
        let s = migration("posts", &fields(), false);
        assert!(s.contains("t.string(\"title\", 255);"));
        assert!(s.contains("t.text(\"body\").nullable();"));
        assert!(s.contains("t.boolean(\"published\").default(false);"));
        assert!(s.contains("t.timestamps();"));
        assert!(!s.contains("__"));
        assert!(balanced(&s));
    }

    #[test]
    fn request_template() {
        let s = request("Post", "posts", &fields());
        assert!(s.contains("pub struct StorePost {"));
        assert!(s.contains("pub struct UpdatePost {"));
        assert!(s.contains(".field(\"title\", \"required|string|max:255\")"));
        assert!(s.contains(".field(\"body\", \"nullable|string\")"));
        assert!(s.contains(".field(\"published\", \"nullable|boolean\")"));
        assert!(s.contains(".field(\"title\", \"sometimes|required|string|max:255\")"));
        assert!(s.contains(".field(\"body\", \"sometimes|nullable|string\")"));
        assert!(!s.contains("__"));
        assert!(balanced(&s));
    }

    #[test]
    fn controller_and_routes_templates() {
        let s = controller("post", "Post", "posts", &fields(), false, "post", "posts");
        assert!(
            s.contains("&[\"id\", \"created_at\", \"title\", \"body\", \"published\", \"views\"]")
        );
        assert!(s.contains("use crate::models::post::Post;"));
        assert!(!s.contains("__"));
        assert!(balanced(&s));
        let r = routes("post", "post", "posts", "posts");
        assert!(r.contains("\"/posts\""));
        assert!(r.contains("post::destroy"));
        let o = controller("post", "Post", "posts", &fields(), true, "post", "posts");
        assert!(o.contains("force_create(&attrs)"));
        assert!(o.contains("policies::authorize(req, Ability::Delete, &item)?;"));
        assert!(!o.contains("__"));
        let m = model("Post", "posts", &fields(), true);
        assert!(m.contains("pub user_id: i64,"));
        assert!(
            !m.contains("\"user_id\", \"title\""),
            "user_id must not be fillable"
        );
        assert!(migration("posts", &fields(), true).contains("constrained(\"users\")"));
        assert!(balanced(&r));
    }

    #[test]
    fn rich_types() {
        let f = parse_fields(&[
            "price:decimal".into(),
            "born_on:date?".into(),
            "starts_at:datetime".into(),
            "meta:json?".into(),
            "token:uuid".into(),
            "author_id:foreign".into(),
            "big:bigint".into(),
        ])
        .unwrap();
        let m = model("Event", "events", &f, false);
        assert!(m.contains("use fornthulani_plugin_orm::{Cast, Model};"));
        assert!(m.contains("(\"price\", Cast::Float)"));
        assert!(m.contains("(\"born_on\", Cast::Date)"));
        assert!(m.contains("(\"starts_at\", Cast::DateTime)"));
        assert!(m.contains("(\"meta\", Cast::Json)"));
        assert!(m.contains("pub meta: Option<serde_json::Value>,"));
        assert!(m.contains("pub author_id: i64,"));
        let mig = migration("events", &f, false);
        assert!(mig.contains("t.decimal(\"price\", 12, 2);"));
        assert!(mig.contains("t.date(\"born_on\").nullable();"));
        assert!(mig.contains("t.timestamp(\"starts_at\");"));
        assert!(mig.contains("t.uuid(\"token\");"));
        assert!(mig.contains("t.big_integer(\"big\");"));
        assert!(mig.contains("t.foreign_id(\"author_id\").constrained(\"authors\");"));
        assert!(mig.contains("t.index(&[\"author_id\"]);"));
        let r = request("Event", "events", &f);
        assert!(r.contains(".field(\"author_id\", \"required|integer|exists:authors,id\")"));
        assert!(r.contains(".field(\"token\", \"required|uuid\")"));
        assert!(r.contains(".field(\"meta\", \"nullable|array\")"));
        assert!(
            r.contains("pub const NULLABLE: &'static [&'static str] = &[\"born_on\", \"meta\"];")
        );
        let c = controller("event", "Event", "events", &f, false, "event", "events");
        assert!(c.contains("item.update(&changes(req, &input)?)?;"));
        assert!(c.contains("UpdateEvent::NULLABLE.contains"));
        assert!(parse_fields(&["author:foreign".into()]).is_err());
        let plain = model("Post", "posts", &fields(), false);
        assert!(plain.starts_with("use fornthulani_plugin_orm::Model;"));
        assert!(!plain.contains("CASTS"));
    }
}

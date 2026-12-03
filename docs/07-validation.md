# 7. Validation

Never trust input. In fornthulani you describe the rules once, and
`req.validated()` either gives you a clean, typed struct or answers `422`
with a message per field.

## 7.1 A form request

```sh
$ fornthulani g request Order total:float note:text? paid:bool
```

creates `src/requests/order.rs` with two structs, `StoreOrder` for
`POST` and `UpdateOrder` for `PATCH`:

```rust
use fornthulani_plugin_validate::{FormRequest, Rules};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct StoreOrder {
    pub total: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paid: Option<bool>,     // bools are optional: the column has a default
}

impl FormRequest for StoreOrder {
    fn rules() -> Rules {
        Rules::new()
            .field("total", "required|numeric")
            .field("note", "nullable|string")
            .field("paid", "nullable|boolean")
    }
}
```

The generator writes a starting point. Make the rules stricter for your
business, for example `"required|numeric|min:0|max:100000"`.

Field types for the generator: `string` (adds `max:255`), `text`,
`integer` (or `int`), `float`, `bool` (or `boolean`) and `email` (adds
`email|max:255`). No type means `string`. A `?` at the end (`note:text?`)
makes the field nullable.

Use it in a controller:

```rust
use fornthulani_plugin_validate::ValidateExt;

let input: StoreOrder = req.validated()?;
```

## 7.2 What the client gets on failure

```http
HTTP/1.1 422 Unprocessable Entity
Content-Type: application/json

{
  "message": "The total field is required. (and 1 more error)",
  "errors": {
    "total": ["The total field is required."],
    "paid":  ["The paid field must be true or false."]
  }
}
```

A frontend can show `errors.<field>[0]` under each input (chapter 16).

## 7.3 Safe by default

- **Only declared fields pass.** If someone sends `"is_admin": true` and
  there is no rule for `is_admin`, it is dropped before your struct is
  built. This stops mass assignment.
- **Unknown or broken rules fail closed**: a typo like `requird` makes the
  field invalid instead of silently allowing everything.
- **Regex rules use a linear-time engine**: no catastrophic backtracking.
- The body size is limited by the server (`max_body_bytes`, default 1 MiB).

## 7.4 The rules

Presence: `required` `nullable` `sometimes` `present` `filled`
`prohibited` `accepted` `declined` `bail` `required_if:f,v` `required_unless:f,v`
`required_with:a,b` `required_with_all:a,b` `required_without:a,b`
`required_without_all:a,b`

Types: `string` `integer` `numeric` `boolean` `array` `json`

Formats: `email` `url` `uuid` `ip` `ipv4` `ipv6` `date` `alpha` `alpha_num`
`alpha_dash` `ascii` `lowercase` `uppercase` `regex:pattern`
`not_regex:pattern` `digits:n` `digits_between:a,b` `starts_with:a,b`
`ends_with:a,b`

Size (characters for strings, the value for numbers, items for arrays):
`min:n` `max:n` `size:n` `between:a,b` `gt:x` `gte:x` `lt:x` `lte:x`

Comparison: `in:a,b` `not_in:a,b` `same:field` `different:field`
`confirmed` (`password` must equal `password_confirmation`) `distinct`
`after:date` `after_or_equal:date` `before:date` `before_or_equal:date`

Database: `unique:table,column` `exists:table,column` (section 7.7)

Arrays: `items.*.qty` checks every element.

## 7.5 Create vs update

For `PATCH` you usually want "if the field is sent, check it". Use
`sometimes`:

```rust
impl FormRequest for UpdateOrder {
    fn rules() -> Rules {
        Rules::new()
            .field("total", "sometimes|required|numeric|min:0")
            .field("note", "sometimes|nullable|string")
    }
}
```

The struct fields are `Option<..>` with
`#[serde(skip_serializing_if = "Option::is_none")]`, so `order.update(&input)`
only writes the fields the client sent. `fornthulani g resource` makes both
`StoreX` and `UpdateX` for you.

## 7.6 Custom messages and names

```rust
Rules::new()
    .field("title", "required|string|max:200")
    .message("title.required", "Give your post a title.")
    .attribute("body", "post body")   // "The post body field ..."
```

## 7.7 Unique and exists

```rust
.field("email", "required|email|max:255|unique:users,email")
.field("category_id", "required|integer|exists:categories,id")
```

When editing, ignore the current row (and soft-deleted rows):

```rust
fn rules_for(id: i64) -> Rules {
    Rules::new().field("email", format!("required|email|unique:users,email,{id},id,deleted_at,NULL"))
}
```

These run on the app's database (SQLite, PostgreSQL or MySQL/MariaDB).
Table and column names are checked and quoted, values are bound
parameters, so a rule string can not be used for SQL injection.

Note: `unique` is a friendly early check. Keep a unique **index** in the
migration as well (`.unique()`); two requests at the same moment can both
pass the check, and only the index stops the second one (it answers `409`).

## 7.8 Your own rules

Once at startup (for example in `main.rs` after `db::connect`):

```rust
fornthulani_plugin_validate::extend(
    "even",
    |ctx| ctx.value.as_i64().is_some_and(|n| n % 2 == 0),
    "The :attribute must be even.",
);
```

then use it like any other rule: `"required|integer|even"`.

Inline, for one field:

```rust
use fornthulani_plugin_validate::Rule;

Rules::new().field("code", vec![
    Rule::required(),
    Rule::custom(|v| match v.as_str() {
        Some(s) if s.starts_with("ACME-") => Ok(()),
        _ => Err("The :attribute must start with ACME-.".into()),
    }),
])
```

## 7.9 Who may send this request?

`FormRequest::authorize` runs before validation and answers `403` when it
returns `false`. For real permission checks prefer policies (chapter 11);
they know about the user and the record.

## 7.10 Quick validation without a struct

```rust
let data = req.validate([
    ("q", "required|string|min:2|max:100"),
    ("limit", "nullable|integer|between:1,100"),
])?;
let q = data.str("q").unwrap_or_default();
let limit = data.i64("limit").unwrap_or(20);
```

Next: [Database and models](08-database-models.md).

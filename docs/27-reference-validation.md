# 27. Reference: validation

Every rule, every default message, and every way to validate. The
guided introduction is [chapter 7](07-validation.md).

## Three ways to validate

**1. A form request** (what the generator writes; best for create and
update):

```rust
use fornthulani_plugin_validate::{FormRequest, Rules, ValidateExt};

#[derive(Debug, Serialize, Deserialize)]
pub struct StorePost {
    pub title: String,
    pub body: String,
    pub tags: Option<Vec<String>>,
}

impl FormRequest for StorePost {
    fn rules() -> Rules {
        Rules::new()
            .field("title", "required|string|max:200")
            .field("body", "required|string")
            .field("tags", "nullable|array|max:10")
            .field("tags.*", "string|max:30")
    }

    // optional: return false to answer 403 before validating
    fn authorize(req: &fornthulani::Request) -> bool {
        req.bearer_token().is_some()
    }
}

// in the controller
let input: StorePost = req.validated()?;      // 403 / 415 / 400 / 422 handled for you
```

**2. Inline rules** (quick endpoints, rules built at runtime):

```rust
let data = req.validate([
    ("q", "required|string|min:2|max:100"),
    ("page", "nullable|integer|min:1"),
])?;
let q = data.str("q").unwrap_or_default();
let page = data.i64("page").unwrap_or(1);
```

**3. The validator on any JSON** (jobs, imports, tests):

```rust
use fornthulani_plugin_validate::Validator;

let v = Validator::make(json!({"email": "x"}), [("email", "required|email")]);
if v.fails() {
    println!("{}", v.errors().to_json());
}
let ok = v.validate();   // Result<Validated, ValidationErrors>
```

## What happens to the input

1. **Read**: query-string parameters, then the body, merged into one JSON
   object (the body wins on conflicts). The body may be JSON
   (`application/json` or any `application/*+json`) or a form
   (`application/x-www-form-urlencoded`, with `tags[]=a` and
   `user[name]=x`). Any other non-empty body is `415`; invalid JSON is
   `400 bad request: invalid json`; a JSON body that is not an object is
   `400`.
2. **Check**: every rule of every field, in order.
3. **Keep only what has rules.** Fields the client sent without a rule
   are dropped, so they can never reach your database.
4. **Coerce**: with `integer`, `"42"` becomes `42`; with `numeric`,
   `"1.5"` becomes `1.5`; with `boolean`, `"true"` / `"1"` / `1` become
   `true` and `"false"` / `"0"` / `0` become `false`. This makes HTML forms
   and query strings work with typed structs.
5. **Deserialize** into your struct (`validated::<T>()`) or give you a
   `Validated` value (`validate(..)`).

## The error response

```json
{
  "message": "The title field is required. (and 1 more error)",
  "errors": {
    "title": ["The title field is required."],
    "tags.2": ["The tags.2 field must not be greater than 30 characters."]
  }
}
```

Status `422 Unprocessable Entity`. `message` is the first error plus a
count; `errors` has every message per field, in rule order. In the
frontend: show `errors[field][0]` next to each input.

## Writing rules

- Rules are separated by `|`; arguments follow `:`, separated by `,`:
  `"required|string|between:2,50"`.
- Nested fields use dots: `"address.city"`. Every item of a list: `"tags.*"`,
  `"items.*.qty"`.
- Most rules only look at a value that is **present and not empty**. A
  missing field passes `string|max:10`; add `required` when it must be
  there.
- `nullable` lets `null` pass all other rules.
- `sometimes` skips the field entirely when it was not sent (used for
  `PATCH`).
- `bail` stops at the first failing rule of the field.
- An unknown rule name **fails** (closed by default) and logs a warning,
  so a typo never turns a check off silently.

Typed constructors, for patterns that contain `|` or `,`, or values
computed at runtime:

```rust
use fornthulani_plugin_validate::rules;

Rules::new()
    .field("code", [rules::required(), rules::regex("^(AB|CD)-[0-9]{4}$")])
    .field("role", [rules::required(), rules::one_of(["admin", "editor"])])
    .field("email", format!("required|email|unique:users,email,{id}"))
```

Constructors: `required`, `nullable`, `string`, `integer`, `numeric`,
`boolean`, `array`, `email`, `url`, `uuid`, `date`, `confirmed`,
`min(n)`, `max(n)`, `size(n)`, `between(a, b)`, `one_of(list)`,
`not_one_of(list)`, `regex(p)`, `same(field)`, `different(field)`,
`unique(table, col)`, `exists(table, col)`, and
`Rule::custom(|value| ..)` (below).

## All rules

### Presence

| Rule | Passes when |
|---|---|
| `required` | present and not empty (not `null`, `""`, whitespace, `[]`, `{}`) |
| `present` | the key exists (it may be empty) |
| `filled` | if present, it is not empty |
| `nullable` | `null` is accepted; other rules are skipped for `null` |
| `sometimes` | only validate when the key was sent |
| `prohibited` | the field is missing or empty |
| `bail` | (modifier) stop at the first failure for this field |

### Conditional presence

| Rule | Required when |
|---|---|
| `required_if:other,v1,v2` | `other` equals one of the values |
| `required_unless:other,v1,v2` | `other` equals none of the values |
| `required_with:a,b` | any of `a`, `b` is present |
| `required_with_all:a,b` | all of `a`, `b` are present |
| `required_without:a,b` | any of `a`, `b` is missing |
| `required_without_all:a,b` | all of `a`, `b` are missing |

### Types

| Rule | Passes when |
|---|---|
| `string` | a JSON string |
| `integer` | an integer, or a string of one (`"42"`) |
| `numeric` | a number, or a string of one (`"1.5"`) |
| `boolean` | `true`, `false`, `1`, `0`, `"1"`, `"0"`, `"true"`, `"false"` |
| `array` | a JSON array **or object** |
| `json` | a string that contains valid JSON |
| `accepted` | `yes`, `on`, `1`, `true` (terms of service checkboxes) |
| `declined` | `no`, `off`, `0`, `false` |

### Formats

| Rule | Passes when |
|---|---|
| `email` | a valid email address |
| `url` | an `http://` or `https://` URL with a valid host (max 2048 characters) |
| `uuid` | a UUID (`8-4-4-4-12` hex digits) |
| `ip`, `ipv4`, `ipv6` | an IP address |
| `date` | `YYYY-MM-DD`, optionally followed by a time and offset (`2026-01-15T10:30:00Z`); the day must exist (`2026-02-30` fails, `2024-02-29` passes) |

### Text

| Rule | Passes when |
|---|---|
| `alpha` | letters only (Unicode) |
| `alpha_num` | letters and digits |
| `alpha_dash` | letters, digits, `-` and `_` |
| `ascii` | ASCII characters only |
| `lowercase` / `uppercase` | the whole text is lower / upper case |
| `starts_with:a,b` / `ends_with:a,b` | starts / ends with one of the values |
| `regex:pattern` / `not_regex:pattern` | matches / does not match (linear-time engine, no ReDoS; patterns up to 2048 characters) |

### Size and comparison

`min`, `max`, `between`, `size`, `gt`, `gte`, `lt`, `lte` measure:

- **numbers** (with `integer` or `numeric` in the rules): the value,
- **strings**: the number of characters,
- **arrays**: the number of items.

| Rule | Passes when |
|---|---|
| `min:n` | at least `n` |
| `max:n` | at most `n` |
| `between:a,b` | from `a` to `b` |
| `size:n` | exactly `n` |
| `gt:n`, `gte:n`, `lt:n`, `lte:n` | greater than, at least, less than, at most `n` |
| `digits:n` | a string of exactly `n` digits |
| `digits_between:a,b` | a string of `a` to `b` digits |

### Lists and other fields

| Rule | Passes when |
|---|---|
| `in:a,b,c` | one of the values |
| `not_in:a,b,c` | none of the values |
| `same:other` | equal to the field `other` |
| `different:other` | different from the field `other` |
| `confirmed` | equal to `<field>_confirmation` (`password` and `password_confirmation`) |
| `distinct` | on `list.*`: no two items are equal |

### Dates

| Rule | Passes when |
|---|---|
| `after:2026-01-01` | a later date |
| `after:starts_on` | later than the field `starts_on` |
| `after_or_equal:x`, `before:x`, `before_or_equal:x` | the same comparisons |

The argument is a date or the name of another field. For "after today",
build the rule at runtime:
`format!("required|date|after:{}", &fornthulani_plugin_orm::now_iso()[..10])`.

### Database (ORM feature `validation`, enabled in generated apps)

| Rule | Passes when |
|---|---|
| `unique:users,email` | no row in `users` has this `email` |
| `unique:users,email,{id}` | the same, ignoring the row with this id (updates) |
| `unique:users,email,NULL,id,deleted_at,NULL` | ignore soft-deleted rows |
| `exists:projects,id` | a row in `projects` has this `id` |
| `exists:roles,id,active,true` | ... and `active = true` |
| `exists:tags,id` on a list | every item exists |

Full syntax:
`unique:[connection.]table[,column[,ignore[,id_column[,where_col,where_val]...]]]`
and `exists:[connection.]table[,column[,where_col,where_val]...]`.
`column` defaults to the field name. In the extra `where` pairs, `NULL`
means `IS NULL`, `NOT_NULL` means `IS NOT NULL` and `!x` means `!= x`.

Both rules go through the query builder (bound values, checked names) and
fail closed: a missing table or a database error reports the value as
invalid. The database unique index is still the final guarantee, because
two requests can pass `unique` at the same moment; the second insert then
answers `409`.

## Default messages

`:attribute` is the field name with `_` replaced by spaces (`due_on` →
`due on`), or the label you set with `.attribute(..)`.

| Rule | Message |
|---|---|
| `required` | The :attribute field is required. |
| `present` | The :attribute field must be present. |
| `filled` | The :attribute field must have a value. |
| `prohibited` | The :attribute field is prohibited. |
| `required_if` | The :attribute field is required when :other is :value. |
| `required_unless` | The :attribute field is required unless :other is in :values. |
| `required_with`, `required_with_all` | The :attribute field is required when :values is present. |
| `required_without`, `required_without_all` | The :attribute field is required when :values is not present. |
| `accepted` | The :attribute field must be accepted. |
| `declined` | The :attribute field must be declined. |
| `string` | The :attribute field must be a string. |
| `integer` | The :attribute field must be an integer. |
| `numeric` | The :attribute field must be a number. |
| `boolean` | The :attribute field must be true or false. |
| `array` | The :attribute field must be an array. |
| `json` | The :attribute field must be a valid JSON string. |
| `email` | The :attribute field must be a valid email address. |
| `url` | The :attribute field must be a valid URL. |
| `uuid` | The :attribute field must be a valid UUID. |
| `ip` / `ipv4` / `ipv6` | The :attribute field must be a valid IP / IPv4 / IPv6 address. |
| `date` | The :attribute field must be a valid date. |
| `alpha` | The :attribute field must only contain letters. |
| `alpha_num` | The :attribute field must only contain letters and numbers. |
| `alpha_dash` | The :attribute field must only contain letters, numbers, dashes, and underscores. |
| `ascii` | The :attribute field must only contain single-byte alphanumeric characters and symbols. |
| `lowercase` / `uppercase` | The :attribute field must be lowercase / uppercase. |
| `regex`, `not_regex` | The :attribute field format is invalid. |
| `in`, `not_in` | The selected :attribute is invalid. |
| `same` | The :attribute field must match :other. |
| `different` | The :attribute field and :other must be different. |
| `confirmed` | The :attribute field confirmation does not match. |
| `digits` | The :attribute field must be :digits digits. |
| `digits_between` | The :attribute field must be between :min and :max digits. |
| `starts_with` | The :attribute field must start with one of the following: :values. |
| `ends_with` | The :attribute field must end with one of the following: :values. |
| `distinct` | The :attribute field has a duplicate value. |
| `min` | ... must be at least :min. / at least :min characters. / have at least :min items. |
| `max` | ... must not be greater than :max. / :max characters. / must not have more than :max items. |
| `between` | ... must be between :min and :max. / :min and :max characters. / have between :min and :max items. |
| `size` | ... must be :size. / :size characters. / contain :size items. |
| `gt`, `gte`, `lt`, `lte` | ... must be greater than / greater than or equal to / less than / less than or equal to :value (characters, items). |
| `after`, `after_or_equal`, `before`, `before_or_equal` | The :attribute field must be a date after / after or equal to / before / before or equal to :date. |
| `unique` | The :attribute has already been taken. |
| `exists` | The selected :attribute is invalid. |
| unknown rule | The :attribute field uses an undefined rule (name). |

## Custom messages and labels

```rust
Rules::new()
    .field("email", "required|email")
    .field("dob", "required|date|before:2010-01-01")
    .message("required", "Please fill in :attribute.")          // every field
    .message("dob.before", "You must be at least 16.")          // one field, one rule
    .attribute("dob", "date of birth")                          // label in messages
```

Placeholders: `:attribute`, `:min`, `:max`, `:size`, `:value`, `:values`,
`:other`, `:date`, `:digits`.

To translate the API, set your own message for every rule you use (for
example in a shared `fn rules_de() -> Rules`).

## Custom rules

For one field:

```rust
use fornthulani_plugin_validate::Rule;

.field("sku", [
    rules::required(),
    Rule::custom(|v| match v.as_str() {
        Some(s) if s.starts_with("ACME-") => Ok(()),
        _ => Err("The :attribute must start with ACME-.".into()),
    }),
])
```

For the whole app, usable in rule strings (`"required|vat_id"`):

```rust
use fornthulani_plugin_validate::{ExtCtx, extend};

fn vat_id(ctx: &ExtCtx<'_>) -> bool {
    ctx.value.as_str().is_some_and(|s| s.len() >= 8 && s[..2].chars().all(|c| c.is_ascii_uppercase()))
}

// once at startup, e.g. in src/app.rs
extend("vat_id", vat_id, "The :attribute is not a valid VAT number.");
```

`ExtCtx` gives you `value`, `args` (the values after `:`), `attribute`
(the field path) and the whole `input`.

## The `Validated` value

What `req.validate(..)` returns:

| Method | Returns |
|---|---|
| `get("a.b")` | `Option<&Value>` |
| `str("email")` | `Option<&str>` |
| `i64("age")`, `f64("price")`, `bool("active")` | typed values |
| `deserialize::<T>()` | your struct |
| `as_value()`, `into_value()` | the JSON |

## `ValidationErrors`

What `Validator::validate()` returns on failure:

| Method | Returns |
|---|---|
| `get("email")` | `Option<&[String]>` |
| `has("email")` | `bool` |
| `first()` | the first message |
| `count()`, `is_empty()`, `fields()` | counts and field names |
| `to_json()` | the 422 body shown above |
| `into_response()` | the `422` response |

Using `?` on it in a controller sends the `422` response.

Next: [Reference: HTTP](28-reference-http.md)

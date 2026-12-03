use crate::controller::{Controller, StreamController};
use crate::error::ThulaniError;
use crate::middleware::Middleware;
use crate::request::Request;
use crate::response::{Body, Response};
use crate::route::Route;
use crate::status::Status;
use std::collections::HashMap;
use std::str::FromStr;
use std::sync::Arc;

/// Route parameters extracted from the URL.
pub struct Params(HashMap<String, String>);

impl Params {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }

    pub fn require(&self, name: &str) -> Result<&str, ThulaniError> {
        self.0
            .get(name)
            .map(String::as_str)
            .ok_or_else(|| ThulaniError::Internal(format!("missing route param `{name}`")))
    }

    /// Parse a parameter into any `FromStr` type. A value that does not
    /// parse is a client error (400), and the value is not echoed back.
    ///
    /// ```ignore
    /// let id: i64 = params.parse("id")?;
    /// ```
    pub fn parse<T: FromStr>(&self, name: &str) -> Result<T, ThulaniError> {
        self.require(name)?
            .parse::<T>()
            .map_err(|_| ThulaniError::BadRequest(format!("invalid `{name}`")))
    }
}

#[derive(Clone)]
pub(crate) enum Segment {
    Literal(String),
    Param(String),
}

#[derive(Clone, Copy)]
pub(crate) enum Handler {
    Buffered(Controller),
    Stream(StreamController),
}

pub(crate) struct RegisteredRoute {
    pub(crate) method: String,
    pub(crate) pattern: Vec<Segment>,
    pub(crate) handler: Handler,
    pub(crate) name: Option<String>,
    pub(crate) middleware: Vec<Arc<dyn Middleware>>,
}

/// The five conventional REST handlers for [`Router::resource`].
///
/// ```ignore
/// router.resource("/posts", Resource::new()
///     .index(posts::index)
///     .show(posts::show)
///     .store(posts::store)
///     .update(posts::update)
///     .destroy(posts::destroy));
/// ```
#[derive(Default, Clone, Copy)]
pub struct Resource {
    index: Option<Controller>,
    show: Option<Controller>,
    store: Option<Controller>,
    update: Option<Controller>,
    destroy: Option<Controller>,
}

impl Resource {
    pub fn new() -> Self {
        Self::default()
    }
    /// `GET /path`
    pub fn index(mut self, c: Controller) -> Self {
        self.index = Some(c);
        self
    }
    /// `GET /path/:id`
    pub fn show(mut self, c: Controller) -> Self {
        self.show = Some(c);
        self
    }
    /// `POST /path`
    pub fn store(mut self, c: Controller) -> Self {
        self.store = Some(c);
        self
    }
    /// `PUT /path/:id` and `PATCH /path/:id`
    pub fn update(mut self, c: Controller) -> Self {
        self.update = Some(c);
        self
    }
    /// `DELETE /path/:id`
    pub fn destroy(mut self, c: Controller) -> Self {
        self.destroy = Some(c);
        self
    }
}

#[derive(Default)]
pub struct Router {
    routes: Vec<RegisteredRoute>,
    prefix_stack: Vec<String>,
}

impl Router {
    pub fn new() -> Self {
        Self::default()
    }

    // ---------- route registration ----------

    pub fn get(&mut self, path: &str, handler: Controller) -> Route<'_> {
        self.register("GET", path, Handler::Buffered(handler))
    }

    pub fn post(&mut self, path: &str, handler: Controller) -> Route<'_> {
        self.register("POST", path, Handler::Buffered(handler))
    }

    pub fn put(&mut self, path: &str, handler: Controller) -> Route<'_> {
        self.register("PUT", path, Handler::Buffered(handler))
    }

    pub fn patch(&mut self, path: &str, handler: Controller) -> Route<'_> {
        self.register("PATCH", path, Handler::Buffered(handler))
    }

    pub fn delete(&mut self, path: &str, handler: Controller) -> Route<'_> {
        self.register("DELETE", path, Handler::Buffered(handler))
    }

    /// Register a `GET` handler that returns a streaming body
    /// (e.g. a [`crate::FileStream`] wrapped in [`Body::Stream`]).
    pub fn stream_get(&mut self, path: &str, handler: StreamController) -> Route<'_> {
        self.register("GET", path, Handler::Stream(handler))
    }

    /// Register the conventional REST routes for a resource.
    pub fn resource(&mut self, path: &str, r: Resource) -> &mut Self {
        let item = format!("{}/:id", path.trim_end_matches('/'));
        if let Some(c) = r.index {
            self.get(path, c);
        }
        if let Some(c) = r.store {
            self.post(path, c);
        }
        if let Some(c) = r.show {
            self.get(&item, c);
        }
        if let Some(c) = r.update {
            self.put(&item, c);
            self.patch(&item, c);
        }
        if let Some(c) = r.destroy {
            self.delete(&item, c);
        }
        self
    }

    /// Register a set of routes under a shared prefix.
    ///
    /// ```ignore
    /// router.group("/api/v1", |r| {
    ///     r.get("/users", list_users);
    ///     r.post("/users", create_user);
    /// });
    /// ```
    pub fn group<F>(&mut self, prefix: &str, f: F) -> &mut Self
    where
        F: FnOnce(&mut Router),
    {
        self.prefix_stack.push(normalize_prefix(prefix));
        f(self);
        self.prefix_stack.pop();
        self
    }

    // ---------- internal ----------

    fn register(&mut self, method: &str, path: &str, handler: Handler) -> Route<'_> {
        let full_path = self.compose_path(path);
        let pattern = parse_pattern(&full_path);
        let index = self.routes.len();
        self.routes.push(RegisteredRoute {
            method: method.to_ascii_uppercase(),
            pattern,
            handler,
            name: None,
            middleware: Vec::new(),
        });
        Route {
            router: self,
            index,
        }
    }

    fn compose_path(&self, path: &str) -> String {
        if self.prefix_stack.is_empty() {
            return path.to_string();
        }
        let mut out = String::new();
        for p in &self.prefix_stack {
            out.push_str(p);
        }
        out.push_str(path);
        out
    }

    pub(crate) fn set_route_name(&mut self, index: usize, name: &str) {
        if let Some(r) = self.routes.get_mut(index) {
            r.name = Some(name.to_string());
        }
    }

    pub(crate) fn add_route_middleware(&mut self, index: usize, mw: Arc<dyn Middleware>) {
        if let Some(r) = self.routes.get_mut(index) {
            r.middleware.push(mw);
        }
    }

    /// Returns the path pattern registered under `name`, if any.
    pub fn path_for(&self, name: &str) -> Option<String> {
        self.routes
            .iter()
            .find(|r| r.name.as_deref() == Some(name))
            .map(|r| pattern_to_path(&r.pattern))
    }

    // ---------- dispatch ----------

    /// Match `req` against the route table and run the handler.
    ///
    /// `req.path` is expected to be canonical (the server guarantees this):
    /// it is matched **as is**, case-sensitively, and is not decoded again,
    /// so what a middleware sees is exactly what the router routes on.
    pub fn dispatch(&self, req: &mut Request) -> Body {
        let parts: Vec<String> = req
            .path
            .split('/')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        let method = req.method.to_ascii_uppercase();
        let mut allowed: Vec<&str> = Vec::new();

        for route in &self.routes {
            if route.pattern.len() != parts.len() {
                continue;
            }

            let mut params = HashMap::new();
            let mut path_ok = true;
            for (seg, part) in route.pattern.iter().zip(&parts) {
                match seg {
                    Segment::Literal(lit) if lit != part => {
                        path_ok = false;
                        break;
                    }
                    Segment::Literal(_) => {}
                    Segment::Param(name) => {
                        params.insert(name.clone(), part.clone());
                    }
                }
            }
            if !path_ok {
                continue;
            }

            if route.method != method {
                if !allowed.contains(&route.method.as_str()) {
                    allowed.push(route.method.as_str());
                }
                continue;
            }

            return self.run_route(route, req, Params(params));
        }

        if !allowed.is_empty() {
            allowed.sort_unstable();
            return Response::text(
                Status::METHOD_NOT_ALLOWED,
                &format!("method {method} not allowed on {}", req.path),
            )
            .header("Allow", &allowed.join(", "))
            .into();
        }
        Response::text(Status::NOT_FOUND, "Not Found").into()
    }

    fn run_route(&self, route: &RegisteredRoute, req: &mut Request, params: Params) -> Body {
        // Route-level middleware: before (in order) ...
        for (i, mw) in route.middleware.iter().enumerate() {
            match mw.before(req) {
                Ok(None) => {}
                Ok(Some(mut resp)) => {
                    for m in route.middleware[..=i].iter().rev() {
                        m.after(req, &mut resp);
                    }
                    return resp.into();
                }
                Err(e) => {
                    let mut resp = e.into_response();
                    for m in route.middleware[..i].iter().rev() {
                        m.after(req, &mut resp);
                    }
                    return resp.into();
                }
            }
        }

        // ... the handler ...
        let outcome = match route.handler {
            Handler::Buffered(h) => h(&*req, &params).map(Body::Buffered),
            Handler::Stream(h) => h(&*req, &params),
        };
        let body = match outcome {
            Ok(b) => b,
            Err(e) => Body::Buffered(e.into_response()),
        };

        // ... then after (reverse order), buffered responses only.
        match body {
            Body::Buffered(mut resp) => {
                for mw in route.middleware.iter().rev() {
                    mw.after(req, &mut resp);
                }
                Body::Buffered(resp)
            }
            other => other,
        }
    }
}

fn normalize_prefix(prefix: &str) -> String {
    let trimmed = prefix.trim_matches('/');
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("/{trimmed}")
    }
}

fn parse_pattern(path: &str) -> Vec<Segment> {
    split_path(path)
        .into_iter()
        .map(|s| {
            if let Some(name) = s.strip_prefix(':') {
                Segment::Param(name.to_string())
            } else {
                Segment::Literal(s.to_string())
            }
        })
        .collect()
}

fn pattern_to_path(pattern: &[Segment]) -> String {
    let mut out = String::new();
    for seg in pattern {
        out.push('/');
        match seg {
            Segment::Literal(l) => out.push_str(l),
            Segment::Param(p) => {
                out.push(':');
                out.push_str(p);
            }
        }
    }
    if out.is_empty() {
        out.push('/');
    }
    out
}

fn split_path(path: &str) -> Vec<&str> {
    path.split('/').filter(|s| !s.is_empty()).collect()
}

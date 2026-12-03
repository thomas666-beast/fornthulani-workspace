//! # fornthulani
//!
//! A micro HTTP framework that responds with JSON, MessagePack, or
//! streamed file downloads. Built from scratch on `std::net::TcpListener`.
//!
//! Secure by default: bounded requests, strict parsing, deadlines,
//! sanitised responses, no internal error leakage. For production use
//! [`Server::api`] (JSON-only errors + API security headers) behind a
//! TLS-terminating reverse proxy.

pub mod config;
pub mod controller;
pub mod error;
pub mod middleware;
pub mod request;
pub mod response;
pub mod route;
pub mod router;
pub mod server;
pub mod status;

pub use config::ServerConfig;
pub use controller::{Controller, StreamController};
pub use error::ThulaniError;
pub use middleware::Middleware;
pub use request::{Extensions, ParseError, Request, parse_urlencoded, percent_decode};
pub use response::{Body, FileStream, Response};
pub use route::Route;
pub use router::{Params, Resource, Router};
pub use server::{Server, ServerHandle};
pub use status::Status;

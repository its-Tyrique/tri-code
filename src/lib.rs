pub mod actions;
mod app;
pub mod config;
mod console;
pub mod desktop;
pub mod events;
pub mod http;
pub mod listeners;
pub mod mcp;
pub mod models;
pub mod routes;
#[path = "../database/seeders/mod.rs"]
pub mod seeders;
pub mod services;
pub mod testing;

pub use app::{configure, create};

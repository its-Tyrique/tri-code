//! tri-code's MCP server, laid out as PHP Laravel's MCP package lays one out (ADR 0003): a server
//! in `servers/`, one file per tool in `tools/`, reached through `routes/ai.rs`.

pub mod bridge;
pub mod servers;
pub mod tools;

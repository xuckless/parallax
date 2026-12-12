//! The engine on GPUI's test platform, with kinds made of Rust that write down what they are told (fake.rs). Each
//! scenario is a table of steps: what the app changes, and what its views then heard, in order.

#![allow(clippy::unwrap_used)] // tests may unwrap (AGENTS.md, Errors)

mod engine;
mod fake;
mod pointer;
mod wire;

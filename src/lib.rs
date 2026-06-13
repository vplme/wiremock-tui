//! Library surface of wiremock-tui, exposed so integration tests can exercise
//! the API client and the pure application model without a terminal.

pub mod action;
pub mod api;
pub mod app;
pub mod cli;
pub mod config;
pub mod error;
pub mod json_view;
pub mod ui;

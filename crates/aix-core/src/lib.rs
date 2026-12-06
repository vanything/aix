#![forbid(unsafe_code)]
//! Core domain model, ports, and the agent loop for aix.

pub mod agent;
pub mod audit;
pub mod cancel;
pub mod context;
pub mod error;
pub mod event;
pub mod message;
pub mod policy;
pub mod primitive;
pub mod provider;
pub mod session;
pub mod tool;

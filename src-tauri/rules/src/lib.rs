//! What to do next, decided from the record of a chat alone. Nothing here touches a file, a process, the network or a
//! clock, so every decision can be tested without a model.

pub mod address;
pub mod context;
pub mod guard;
pub mod policy;
pub mod record;
pub mod repeat;
pub mod route;
pub mod share;
pub mod suggest;
pub mod title;
pub mod todo;

#[cfg(test)]
mod endless_tests;
#[cfg(test)]
mod hook_tests;
#[cfg(test)]
mod memory_tests;

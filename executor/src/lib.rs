//! Computer perception, application interaction and outcome verification.
//!
//! These modules form one architectural component: the executor. Concrete
//! operating-system integrations must remain behind adapters within this boundary.

pub mod interaction;
pub mod perception;
pub mod verification;

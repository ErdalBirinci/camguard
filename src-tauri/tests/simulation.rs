//! Simulation and integration tests for CamGuard (mock hardware and mock network).

#![allow(dead_code)]

mod unit {
    pub mod core;
}

mod simulation {
    pub mod common;
    pub mod scenarios;
}

use std::sync::atomic::{AtomicU32, Ordering};

static CALLS: AtomicU32 = AtomicU32::new(0);

pub fn add(a: u32, b: u32) -> u32 {
    CALLS.fetch_add(1, Ordering::SeqCst);
    a + b
}

pub fn calls() -> u32 {
    CALLS.load(Ordering::SeqCst)
}

uniffi::include_scaffolding!("api");

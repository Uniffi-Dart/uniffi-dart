// uniffi_macros names its own vtable parameters without hygiene, so a callback
// parameter named `uniffi_handle` duplicates one
// (https://github.com/mozilla/uniffi-rs/issues/3094). The name stays because
// the callback naming regression needs it.
// `unknown_lints`: `duplicate_parameter_names` does not exist before Rust 1.102.
#![allow(unknown_lints, duplicate_parameter_names)]

use std::collections::HashMap;
use std::sync::Arc;

mod call_status;
mod callback_interface;
pub use callback_interface::{OtherCallbackInterface, TestCallbackInterface};

#[derive(uniffi::Record)]
pub struct One {
    inner: i32,
}

#[derive(uniffi::Record)]
pub struct Two {
    a: String,
}

#[derive(uniffi::Record)]
pub struct RecordWithBytes {
    some_bytes: Vec<u8>,
}

#[derive(uniffi::Object)]
pub struct Object;

#[uniffi::export]
impl Object {
    #[uniffi::constructor]
    fn new() -> Arc<Self> {
        Arc::new(Self)
    }

    fn is_heavy(&self) -> MaybeBool {
        MaybeBool::Uncertain
    }

    fn get_trait(&self, inc: Option<Arc<dyn Trait>>) -> Arc<dyn Trait> {
        inc.unwrap_or_else(|| Arc::new(TraitImpl {}))
    }

    fn get_trait_with_foreign(
        &self,
        inc: Option<Arc<dyn TraitWithForeign>>,
    ) -> Arc<dyn TraitWithForeign> {
        inc.unwrap_or_else(|| Arc::new(RustTraitImpl {}))
    }
}

#[uniffi::export]
pub trait Trait: Send + Sync {
    fn concat_strings(&self, a: &str, b: &str) -> String;
}

struct TraitImpl {}

impl Trait for TraitImpl {
    fn concat_strings(&self, a: &str, b: &str) -> String {
        format!("{a}{b}")
    }
}

#[uniffi::export(with_foreign)]
pub trait TraitWithForeign: Send + Sync {
    fn name(&self) -> String;
}

struct RustTraitImpl {}

impl TraitWithForeign for RustTraitImpl {
    fn name(&self) -> String {
        "RustTraitImpl".to_string()
    }
}

#[uniffi::export]
pub fn make_one(inner: i32) -> One {
    One { inner }
}

#[uniffi::export]
pub fn take_two(two: Two) -> String {
    two.a
}

#[uniffi::export]
pub fn make_hashmap(k: i8, v: u64) -> HashMap<i8, u64> {
    HashMap::from([(k, v)])
}

#[derive(uniffi::Enum)]
pub enum MaybeBool {
    True,
    False,
    Uncertain,
}

#[derive(uniffi::Enum)]
pub enum MixedEnum {
    None,
    String(String),
    Int(i64),
    Both(String, i64),
}

#[derive(thiserror::Error, uniffi::Error, Debug, PartialEq, Eq)]
pub enum BasicError {
    #[error("InvalidInput")]
    InvalidInput,
    #[error("OsError")]
    OsError,
    #[error("UnexpectedError")]
    UnexpectedError { reason: String },
}

#[uniffi::export]
pub fn always_fails() -> Result<(), BasicError> {
    Err(BasicError::OsError)
}

// Type that's defined in the UDL and not wrapped with #[uniffi::export]
pub struct Zero {
    inner: String,
}

#[uniffi::export]
fn make_zero() -> Zero {
    Zero { inner: String::from("ZERO") }
}

// UDL functions that reference proc-macro types
fn get_one(one: Option<One>) -> One {
    one.unwrap_or(One { inner: 0 })
}

fn get_bool(b: Option<MaybeBool>) -> MaybeBool {
    b.unwrap_or(MaybeBool::Uncertain)
}

fn get_object(o: Option<Arc<Object>>) -> Arc<Object> {
    o.unwrap_or_else(Object::new)
}

fn get_trait(o: Option<Arc<dyn Trait>>) -> Arc<dyn Trait> {
    o.unwrap_or_else(|| Arc::new(TraitImpl {}))
}

fn get_trait_with_foreign(o: Option<Arc<dyn TraitWithForeign>>) -> Arc<dyn TraitWithForeign> {
    o.unwrap_or_else(|| Arc::new(RustTraitImpl {}))
}

#[derive(Default)]
struct Externals {
    one: Option<One>,
    bool: Option<MaybeBool>,
}

fn get_externals(e: Option<Externals>) -> Externals {
    e.unwrap_or_default()
}

#[uniffi::export]
pub fn callback_do_nothing(callback: Arc<dyn TestCallbackInterface>) {
    callback.do_nothing()
}

#[uniffi::export]
pub fn callback_add(callback: Arc<dyn TestCallbackInterface>, a: i32, b: i32) -> i32 {
    callback.add(a, b)
}

#[uniffi::export]
pub fn callback_optional(callback: Arc<dyn TestCallbackInterface>, value: Option<i32>) -> i32 {
    callback.optional(value)
}

#[uniffi::export]
pub fn callback_with_bytes(callback: Arc<dyn TestCallbackInterface>, bytes: Vec<u8>) -> Vec<u8> {
    callback.with_bytes(RecordWithBytes { some_bytes: bytes })
}

#[uniffi::export]
pub fn callback_try_parse_int(
    callback: Arc<dyn TestCallbackInterface>,
    value: String,
) -> Result<i32, BasicError> {
    callback.try_parse_int(value)
}

#[uniffi::export]
pub fn callback_handler(callback: Arc<dyn TestCallbackInterface>) -> i32 {
    callback.callback_handler(Object::new())
}

#[uniffi::export]
pub fn callback_get_other_multiply(
    callback: Arc<dyn TestCallbackInterface>,
    a: i32,
    b: i32,
) -> i32 {
    callback.get_other_callback_interface().multiply(a, b)
}

uniffi::include_scaffolding!("api");

#[uniffi::export(callback_interface)]
pub trait CollidingCallbackNames: Send + Sync {
    #[allow(clippy::too_many_arguments)]
    fn sum(
        &self,
        a: i32,
        arg0: i32,
        out_return: i32,
        uniffi_handle: i32,
        obj: i32,
        result: i32,
        state: i32,
        handle: i32,
        callback: i32,
    ) -> i32;
}

#[uniffi::export]
pub fn check_callback_names(callback: Box<dyn CollidingCallbackNames>) -> i32 {
    callback.sum(1, 2, 3, 4, 5, 6, 7, 8, 9)
}

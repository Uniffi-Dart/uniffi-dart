use anyhow::Result;

// The bindings come from a UDL that does not match the compiled library, so the
// generated library check has to reject every call.
#[test]
fn api_checks() -> Result<()> {
    uniffi_dart::testing::run_test("api_checks", "src/mismatched.udl", None)
}

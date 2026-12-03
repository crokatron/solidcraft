//! Independent NX and Parasolid conversion through the shared codec boundary.
/// Keep the public IO API and configured STEP input limit; the codec boundary guards panics.
pub fn native_cad_to_step(bytes: &[u8], file: &str) -> Result<(String, Vec<String>), String> {
    solidcraft_cadmpeg::restate_native_as_step(bytes, file, crate::limits::Kind::Step.limit())
}

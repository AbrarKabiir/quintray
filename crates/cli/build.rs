//! A finished program brings its part of Visual C++ along. A new PC does not have it (ADR 12).

fn main() {
    if std::env::var("PROFILE").as_deref() == Ok("release") {
        static_vcruntime::metabuild();
    }
}

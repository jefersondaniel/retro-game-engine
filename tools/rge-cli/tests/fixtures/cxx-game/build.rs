//! Compiles `cpp/greeting.cpp` with the target's C++ compiler. `cc` links
//! the C++ standard library it names by default: on Android,
//! `libc++_shared.so`.

fn main() {
    println!("cargo:rerun-if-changed=cpp/greeting.cpp");
    cc::Build::new()
        .cpp(true)
        .file("cpp/greeting.cpp")
        .compile("greeting");
}

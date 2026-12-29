//! The migrations are built into the program, so a new one must rebuild it.

fn main() {
    println!("cargo:rerun-if-changed=migrations");
}

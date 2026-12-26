// Cargo knows the files a build read and not the ones that came after: an
// asset put in the folder is seen by naming it.
fn main() {
    println!("cargo:rerun-if-changed=assets");
}

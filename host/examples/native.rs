// Test helper: answer one native messaging request using the given database.
fn main() {
    let p = std::env::args().nth(1).expect("db path");
    bobbin_host::native::serve(std::path::Path::new(&p));
}

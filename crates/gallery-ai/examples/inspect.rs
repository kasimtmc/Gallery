//! Prints a model's inputs and outputs: `cargo run -p gallery-ai --example inspect -- models/x.onnx`.

fn main() -> Result<(), gallery_ai::Error> {
    for path in std::env::args().skip(1) {
        let session = gallery_ai::ort::session::Session::builder(gallery_ai::environment()?)?.commit_from_file(&path)?;
        println!("== {path}");
        for i in session.inputs() {
            println!("  in  {} {:?}", i.name(), i.dtype());
        }
        for o in session.outputs() {
            println!("  out {} {:?}", o.name(), o.dtype());
        }
    }
    Ok(())
}

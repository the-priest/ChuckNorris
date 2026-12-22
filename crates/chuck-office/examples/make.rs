//! `cargo run -p chuck-office --example make -- in.md out.docx`: make a file and say what is in it.
fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [from, to] = &a[..] else { return Err("make IN OUT".into()) };
    let src = std::fs::read_to_string(from).map_err(|e| e.to_string())?;
    let to = std::path::Path::new(to);
    println!("{}", chuck_office::write(to, &src)?);
    Ok(())
}

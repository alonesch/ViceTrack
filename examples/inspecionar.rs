use vicetrack::pe::GameLayout;
fn main() -> std::io::Result<()> {
    let source = std::env::args_os()
        .nth(1)
        .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
    let layout = GameLayout::read(std::path::Path::new(&source))?;
    println!(
        "PE compatível. Entradas de importação: {:#x?}",
        layout.slots
    );
    Ok(())
}

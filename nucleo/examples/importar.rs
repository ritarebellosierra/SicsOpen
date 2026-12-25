fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t = std::time::Instant::now();
    let pastas: Vec<_> = a[2..].iter().map(Into::into).collect();
    match sicsopen_nucleo::importar::importar(&pastas, a[1].as_ref(), true, &mut |m| println!("[{:>6.1?}] {m}", t.elapsed())) {
        Ok(r) => println!("[{:.1?}] {r:#?}", t.elapsed()),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1)
        }
    }
}

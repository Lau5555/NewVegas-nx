//! `combinar <original.esm> <otro idioma.esm> <salida.esm>`: para comprobar en la PC, con los
//! archivos del juego, lo que la consola hace al elegir un idioma.
use std::fs::File;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [original, otro, sale] = &a[..] else { panic!("combinar <original> <otro> <salida>") };
    let abrir = |r: &str| File::open(r).unwrap_or_else(|e| panic!("{r}: {e}"));
    let t = std::time::Instant::now();
    let r = idiomas::textos::combinar(abrir(original), abrir(otro), File::create(sale).unwrap(), |_, _| true);
    println!("{r:?} en {:?}", t.elapsed());
}
